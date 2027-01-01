mod commands;
mod file_menu;
mod images;
mod launch;
mod state;

use commands::fotoyu;
use launch::{Launch, LaunchRequest};
use nanopott_core::{AppConfig, ProxyCache};
use state::SharedState;
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};
use tokio::sync::Semaphore;

/// A decoded 24 MP photo needs about 70 MB, so only a few are decoded at the same time.
const MAX_PARALLEL_IMAGES: usize = 6;

/// Size of the window that only shows the progress of one extraction.
const EXTRACT_WINDOW: (f64, f64) = (480.0, 230.0);

pub fn run() {
    let launch = Launch::new(LaunchRequest::from_args(std::env::args_os().skip(1)));
    let mut context = tauri::generate_context!();
    if launch.request.is_extract() {
        for window in &mut context.config_mut().app.windows {
            (window.width, window.height) = EXTRACT_WINDOW;
            (window.min_width, window.min_height) = (None, None);
            window.resizable = false;
            window.maximizable = false;
            window.center = true;
        }
    }

    let previews = ProxyCache::new(AppConfig::default_cache_dir().join("previews"))
        .or_else(|_| ProxyCache::new(std::env::temp_dir().join("nanopott-previews")))
        .expect("no writable folder for the preview cache");
    let state = SharedState::new(AppConfig::load_default(), previews);

    let image_state = state.clone();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let image_slots = Arc::new(Semaphore::new(threads.clamp(2, MAX_PARALLEL_IMAGES)));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state.clone())
        .manage(launch)
        .manage(fotoyu::Handover::default())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<Launch>().is_extracting()
            {
                // The page closes the window itself once the half-filled folder is gone
                window.state::<SharedState>().cancel_operations();
                api.prevent_close();
            }
            // The app ends with its main window
            if matches!(event, WindowEvent::Destroyed)
                && window.label() == "main"
                && let Some(other) = window.get_webview_window(fotoyu::WINDOW)
            {
                let _ = other.destroy();
            }
        })
        .register_asynchronous_uri_scheme_protocol("npimg", move |ctx, request, responder| {
            // The window with the FotoYu website must not see the photos
            if ctx.webview_label() != "main" {
                return responder.respond(images::not_allowed());
            }
            let state = image_state.clone();
            let slots = image_slots.clone();
            let path = request.uri().path().to_string();
            tauri::async_runtime::spawn(async move {
                let slot = slots.acquire_owned().await;
                tauri::async_runtime::spawn_blocking(move || {
                    let _slot = slot;
                    responder.respond(images::serve(&state, &path));
                });
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::cancel_active_operation,
            commands::folder::get_config,
            commands::folder::save_config,
            commands::folder::set_output_dir,
            commands::folder::probe_copy_capability,
            commands::folder::scan_source_folder,
            commands::folder::close_folder,
            commands::folder::start_folder_over,
            commands::search::run_dedup,
            commands::search::run_burst_detection,
            commands::marks::set_photo_culling,
            commands::marks::auto_cull_bursts,
            commands::marks::cull_single_burst,
            commands::marks::auto_reject_duplicates,
            commands::small_copies::export_proxies_batch,
            commands::small_copies::warm_thumbnails_cache,
            commands::marks::copy_photo_m,
            commands::marks::undo_last_copy,
            commands::archive::estimate_savings,
            commands::archive::pack_npot_archive,
            commands::archive::inspect_npot_archive,
            commands::archive::extract_npot_entry,
            commands::archive::verify_npot_archive,
            commands::archive::restore_npot_archive,
            commands::system::launch_request,
            commands::system::extract_launched_archive,
            commands::system::show_folder,
            commands::system::close_app,
            commands::fotoyu::upload_to_fotoyu,
            commands::fotoyu::forget_fotoyu_login,
            commands::system::open_download_page,
            commands::folder::forget_recent_dir,
            commands::folder::photo_details,
            commands::system::file_menu_status,
            commands::system::set_file_menu,
        ])
        .build(context)
        .expect("error while starting NanoPott");

    app.run(move |_app, event| {
        if matches!(event, RunEvent::Exit) {
            state.stop_operations();
            state.save_now();
        }
    });
}
