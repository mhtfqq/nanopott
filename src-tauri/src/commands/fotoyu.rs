//! Handing small copies over to the photo marketplace FotoYu, in a window of its own that shows
//! their website. The photos stay out of it until the user has logged in there. The page cannot
//! call NanoPott: capabilities and the `npimg` protocol are limited to the main window.

use super::CommandResult;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindow};

pub const WINDOW: &str = "fotoyu";
const EVENT: &str = "nanopott://fotoyu";
const UPLOAD_PAGE: &str = "https://www.fotoyu.com/upload";

const LOOK_EVERY: Duration = Duration::from_millis(700);
/// The upload page is open, but its box for photos was not recognised for this long.
const GIVE_UP_AFTER: Duration = Duration::from_secs(25);

/// Finds the box for photos. The one for videos looks the same except for its icon.
const PHOTO_BOX: &str = r#"(location.origin === "https://www.fotoyu.com" && location.pathname === "/upload"
  ? document.querySelector('div:has(> .icon-multi-image) > input[type="file"][multiple]') : null)"#;

/// Where the user is. `/upload` sends visitors to the start page, which shows Google's login
/// button to them and only to them.
const WHERE: &str = r#"(() => {
  if (location.origin !== "https://www.fotoyu.com" || document.readyState !== "complete") return "elsewhere";
  if (location.pathname === "/upload") return PHOTO_BOX ? "box" : "no_box";
  const visitor = document.querySelector('iframe[src^="https://accounts.google.com/"]');
  return location.pathname === "/" && !visitor ? "member" : "elsewhere";
})()"#;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    /// Login pages, other websites, or a page that is still loading
    Elsewhere,
    /// The start page as somebody who is logged in sees it
    Member,
    UploadPage,
    PhotoBox,
}

impl Place {
    fn from_json(answer: &str) -> Self {
        match answer.trim_matches('"') {
            "member" => Self::Member,
            "no_box" => Self::UploadPage,
            "box" => Self::PhotoBox,
            _ => Self::Elsewhere,
        }
    }
}

#[derive(Debug, PartialEq)]
enum Step {
    Wait,
    OpenUploadPage,
    AddPhotos,
    GiveUp,
}

/// Decides what to do next from what the window shows.
struct Guide {
    member_looks: u32,
    looks_needed: u32,
    upload_page_since: Option<Instant>,
}

impl Guide {
    fn new() -> Self {
        Self {
            member_looks: 0,
            looks_needed: 4,
            upload_page_since: None,
        }
    }

    fn next(&mut self, place: Place, now: Instant) -> Step {
        if place != Place::Member {
            self.member_looks = 0;
        }
        if place != Place::UploadPage {
            self.upload_page_since = None;
        }
        match place {
            Place::Elsewhere => Step::Wait,
            Place::PhotoBox => Step::AddPhotos,
            Place::UploadPage => {
                let since = *self.upload_page_since.get_or_insert(now);
                if now.duration_since(since) >= GIVE_UP_AFTER {
                    Step::GiveUp
                } else {
                    Step::Wait
                }
            }
            Place::Member => {
                // Google's button appears late on a slow connection. Each wrong guess leads back
                // to the start page, so the next one waits longer.
                self.member_looks += 1;
                if self.member_looks < self.looks_needed {
                    return Step::Wait;
                }
                self.member_looks = 0;
                self.looks_needed = (self.looks_needed * 2).min(64);
                Step::OpenUploadPage
            }
        }
    }
}

/// The photos that the window is for. A newer request replaces an older one.
#[derive(Default)]
pub struct Handover(Mutex<Job>);

#[derive(Default)]
struct Job {
    number: u64,
    files: Vec<PathBuf>,
    added: bool,
}

impl Handover {
    fn job(&self) -> MutexGuard<'_, Job> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Opens FotoYu and adds `files` to its upload page once the user is logged in. The `EVENT`
/// tells how far it got: `login`, `added`, `drag` or `closed`.
#[tauri::command]
pub async fn upload_to_fotoyu(
    app: AppHandle,
    handover: State<'_, Handover>,
    files: Vec<PathBuf>,
) -> CommandResult<()> {
    let files: Vec<_> = files.into_iter().filter(|f| f.is_file()).collect();
    if files.is_empty() {
        return Err("The small copies are no longer there".into());
    }
    let page: Url = UPLOAD_PAGE.parse().expect("valid address");
    let window = app.get_webview_window(WINDOW);
    let number = {
        let mut job = handover.job();
        if let Some(window) = &window
            && job.added
            && job.files == files
        {
            // Loading the page again would throw away what the user typed there
            return window.set_focus().map_err(|e| e.to_string());
        }
        *job = Job {
            number: job.number + 1,
            files,
            added: false,
        };
        job.number
    };
    let window = match window {
        Some(window) => {
            window.navigate(page).map_err(|e| e.to_string())?;
            window
        }
        None => tauri::WebviewWindowBuilder::new(&app, WINDOW, WebviewUrl::External(page))
            .title("FotoYu")
            .inner_size(1180.0, 820.0)
            .center()
            // "Log in with Google" and "with Apple" open a small window
            .on_new_window(|url, _| match url.scheme() {
                "https" | "about" => NewWindowResponse::Allow,
                _ => NewWindowResponse::Deny,
            })
            .build()
            .map_err(|e| e.to_string())?,
    };
    let _ = window.set_focus();
    tell(&app, "login");
    std::thread::spawn(move || accompany(&app, number));
    Ok(())
}

/// Logs out of FotoYu and of the accounts that were used for it: closes the window and removes
/// the cookies and what the website stored. The app itself uses no cookies.
#[tauri::command]
pub async fn forget_fotoyu_login(app: AppHandle) -> CommandResult<()> {
    if let Some(window) = app.get_webview_window(WINDOW) {
        window.destroy().map_err(|e| e.to_string())?;
    }
    // All windows share one browser profile
    let main = app.get_webview_window("main").ok_or("No main window")?;
    tauri::async_runtime::spawn_blocking(move || clear_login(&main))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn clear_login(main: &WebviewWindow) -> CommandResult<()> {
    use serde_json::json;
    let website = json!({ "origin": "https://www.fotoyu.com", "storageTypes": "all" });
    devtools::call(main, "Storage.clearDataForOrigin", &website)?;
    devtools::call(main, "Network.clearBrowserCookies", &json!({})).map(drop)
}

/// There is no way to clear one website only, so this also removes the chosen language, which the
/// UI saves again.
#[cfg(not(windows))]
fn clear_login(main: &WebviewWindow) -> CommandResult<()> {
    main.clear_all_browsing_data().map_err(|e| e.to_string())?;
    // It works in the background and does not tell when it is done
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(250));
        if main.cookies().map_err(|e| e.to_string())?.is_empty() {
            return Ok(());
        }
    }
    Err("The cookies could not be removed".into())
}

fn tell(app: &AppHandle, news: &str) {
    let _ = app.emit_to("main", EVENT, news);
}

/// Watches the window until the photos are in, the window is closed, or a newer request came.
fn accompany(app: &AppHandle, number: u64) {
    let mut guide = Guide::new();
    loop {
        std::thread::sleep(LOOK_EVERY);
        let files = {
            let handover = app.state::<Handover>();
            let job = handover.job();
            if job.number != number {
                return;
            }
            job.files.clone()
        };
        let Some(window) = app.get_webview_window(WINDOW) else {
            return tell(app, "closed");
        };
        match guide.next(look(&window), Instant::now()) {
            Step::Wait => {}
            Step::OpenUploadPage => {
                let _ = window.navigate(UPLOAD_PAGE.parse().expect("valid address"));
            }
            Step::AddPhotos => {
                let added = add_photos(&window, &files).is_ok();
                app.state::<Handover>().job().added = true;
                if !added {
                    show_for_dragging(&files);
                }
                return tell(app, if added { "added" } else { "drag" });
            }
            Step::GiveUp => {
                app.state::<Handover>().job().added = true;
                show_for_dragging(&files);
                return tell(app, "drag");
            }
        }
    }
}

fn look(window: &WebviewWindow) -> Place {
    let (sender, answer) = mpsc::channel();
    let script = WHERE.replace("PHOTO_BOX", PHOTO_BOX);
    let asked = window.eval_with_callback(script, move |json| {
        let _ = sender.send(json);
    });
    match asked.map(|()| answer.recv_timeout(Duration::from_secs(5))) {
        Ok(Ok(json)) => Place::from_json(&json),
        _ => Place::Elsewhere,
    }
}

/// Opens the folder with the photos selected, so that the user only has to drag them.
fn show_for_dragging(files: &[PathBuf]) {
    let folder = files[0].parent().unwrap_or(Path::new(""));
    // Selecting works in one folder only, and would open a window for each of the others
    let together = files.iter().filter(|f| f.parent() == Some(folder));
    let _ = tauri_plugin_opener::reveal_items_in_dir(together);
}

/// Puts the files into the box, as if the user had chosen them in the "Open" dialog. Scripts in
/// a page cannot do that, for good reason, so this goes through the browser engine.
#[cfg(windows)]
fn add_photos(window: &WebviewWindow, files: &[PathBuf]) -> Result<(), String> {
    use serde_json::json;
    let found = devtools::call(
        window,
        "Runtime.evaluate",
        &json!({ "expression": PHOTO_BOX }),
    )?;
    let object = &found["result"]["objectId"];
    if !object.is_string() {
        return Err("The box for photos is gone".into());
    }
    let params = json!({ "objectId": object, "files": files });
    devtools::call(window, "DOM.setFileInputFiles", &params).map(drop)
}

#[cfg(not(windows))]
fn add_photos(_: &WebviewWindow, _: &[PathBuf]) -> Result<(), String> {
    Err("Not supported by the browser engine of this system".into())
}

#[cfg(windows)]
mod devtools {
    use std::sync::mpsc;
    use std::time::Duration;
    use tauri::WebviewWindow;
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;

    /// Calls a method of the Chrome DevTools Protocol. Must not run on the window thread, which
    /// delivers the answer.
    pub fn call(
        window: &WebviewWindow,
        method: &str,
        params: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let (sender, answer) = mpsc::channel();
        let (method, params) = (HSTRING::from(method), HSTRING::from(params.to_string()));
        window
            .with_webview(move |webview| {
                let failed = sender.clone();
                let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                    move |status, json| {
                        let _ = sender.send(status.map(|()| json).map_err(|e| e.to_string()));
                        Ok(())
                    },
                ));
                // SAFETY: runs on the window thread, and the arguments outlive the call
                let started = unsafe {
                    webview
                        .controller()
                        .CoreWebView2()
                        .and_then(|web| web.CallDevToolsProtocolMethod(&method, &params, &done))
                };
                if let Err(e) = started {
                    let _ = failed.send(Err(e.to_string()));
                }
            })
            .map_err(|e| e.to_string())?;
        let json = answer
            .recv_timeout(Duration::from_secs(30))
            .map_err(|e| e.to_string())??;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_wait_for_the_login() {
        let (mut guide, now) = (Guide::new(), Instant::now());
        for _ in 0..1000 {
            assert_eq!(guide.next(Place::Elsewhere, now), Step::Wait);
        }
        for _ in 0..3 {
            assert_eq!(guide.next(Place::Member, now), Step::Wait);
        }
        assert_eq!(guide.next(Place::Member, now), Step::OpenUploadPage);
        assert_eq!(guide.next(Place::PhotoBox, now), Step::AddPhotos);
    }

    #[test]
    fn a_late_login_button_resets_the_guess_and_wrong_guesses_get_rarer() {
        let (mut guide, now) = (Guide::new(), Instant::now());
        for place in [Place::Member, Place::Member, Place::Elsewhere] {
            guide.next(place, now);
        }
        let mut looks_until_opened =
            || (1..).find(|_| guide.next(Place::Member, now) == Step::OpenUploadPage);
        assert_eq!(looks_until_opened(), Some(4));
        assert_eq!(looks_until_opened(), Some(8));
    }

    #[test]
    fn an_unknown_upload_page_is_given_up() {
        let (mut guide, now) = (Guide::new(), Instant::now());
        assert_eq!(guide.next(Place::UploadPage, now), Step::Wait);
        assert_eq!(
            guide.next(Place::UploadPage, now + GIVE_UP_AFTER),
            Step::GiveUp
        );
    }

    #[test]
    fn answers_of_the_page_are_understood() {
        assert_eq!(Place::from_json("\"box\""), Place::PhotoBox);
        assert_eq!(Place::from_json("\"member\""), Place::Member);
        assert_eq!(Place::from_json("null"), Place::Elsewhere);
        assert_eq!(Place::from_json(""), Place::Elsewhere);
    }
}
