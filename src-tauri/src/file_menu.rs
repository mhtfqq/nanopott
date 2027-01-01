//! The right-click menu of `.npot` files in Windows Explorer.
//!
//! Everything is written for the current user only, so no administrator rights are needed.

#[cfg(windows)]
mod windows_menu {
    use crate::launch::EXTRACT_FLAG;
    use std::io;
    use std::path::Path;
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    pub const CLASSES: &str = r"Software\Classes";
    const EXTENSION: &str = ".npot";
    const FILE_TYPE: &str = "NanoPott.Archive";

    fn extract_command(exe: &Path) -> String {
        format!("\"{}\" {EXTRACT_FLAG} \"%1\"", exe.display())
    }

    /// True when the menu is there and starts this copy of the app.
    pub fn is_installed(classes: &str, exe: &Path) -> bool {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let owner: io::Result<String> = user
            .open_subkey(format!(r"{classes}\{EXTENSION}"))
            .and_then(|key| key.get_value(""));
        let command: io::Result<String> = user
            .open_subkey(format!(r"{classes}\{FILE_TYPE}\shell\extract\command"))
            .and_then(|key| key.get_value(""));
        owner.is_ok_and(|o| o == FILE_TYPE) && command.is_ok_and(|c| c == extract_command(exe))
    }

    pub fn install(classes: &str, exe: &Path, label: &str) -> io::Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let set = |path: String, name: &str, value: &str| -> io::Result<()> {
            user.create_subkey(path)?.0.set_value(name, &value)
        };
        let file_type = format!(r"{classes}\{FILE_TYPE}");
        let icon = format!("\"{}\",0", exe.display());
        set(file_type.clone(), "", "NanoPott")?;
        set(format!(r"{file_type}\DefaultIcon"), "", &icon)?;
        set(
            format!(r"{file_type}\shell\open\command"),
            "",
            &format!("\"{}\" \"%1\"", exe.display()),
        )?;
        set(format!(r"{file_type}\shell\extract"), "", label)?;
        set(format!(r"{file_type}\shell\extract"), "Icon", &icon)?;
        set(
            format!(r"{file_type}\shell\extract\command"),
            "",
            &extract_command(exe),
        )?;
        // Last, so files only point to a complete entry
        set(format!(r"{classes}\{EXTENSION}"), "", FILE_TYPE)?;
        refresh_explorer();
        Ok(())
    }

    pub fn remove(classes: &str) -> io::Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let ignore_missing = |result: io::Result<()>| match result {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
        let extension = format!(r"{classes}\{EXTENSION}");
        // Another program may have taken over the extension in the meantime
        let owner: io::Result<String> = user
            .open_subkey(&extension)
            .and_then(|key| key.get_value(""));
        if owner.is_ok_and(|o| o == FILE_TYPE) {
            ignore_missing(user.delete_subkey_all(&extension))?;
        }
        ignore_missing(user.delete_subkey_all(format!(r"{classes}\{FILE_TYPE}")))?;
        refresh_explorer();
        Ok(())
    }

    fn refresh_explorer() {
        // SAFETY: this event takes no item pointers, so both are allowed to be null.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn menu_can_be_added_and_removed_without_traces() {
            let root = format!(r"Software\NanoPottTest{}", std::process::id());
            let exe = Path::new(r"C:\My Apps\nanopott-app.exe");
            assert!(!is_installed(&root, exe));
            install(&root, exe, "Ekstrak").unwrap();
            assert!(is_installed(&root, exe));
            assert!(!is_installed(&root, Path::new(r"C:\Other\app.exe")));
            remove(&root).unwrap();
            remove(&root).unwrap();
            let user = RegKey::predef(HKEY_CURRENT_USER);
            let left = user.open_subkey(&root).unwrap().enum_keys().count();
            user.delete_subkey_all(&root).unwrap();
            assert_eq!(left, 0);
        }
    }
}

/// `None` on systems without this menu.
#[cfg(windows)]
pub fn status() -> Option<bool> {
    let exe = std::env::current_exe().ok()?;
    Some(windows_menu::is_installed(windows_menu::CLASSES, &exe))
}

#[cfg(windows)]
pub fn set(enabled: bool, label: &str) -> std::io::Result<()> {
    if enabled {
        windows_menu::install(windows_menu::CLASSES, &std::env::current_exe()?, label)
    } else {
        windows_menu::remove(windows_menu::CLASSES)
    }
}

#[cfg(not(windows))]
pub fn status() -> Option<bool> {
    None
}

#[cfg(not(windows))]
pub fn set(_enabled: bool, _label: &str) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}
