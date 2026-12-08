#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    appimage_icon::register();

    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// An AppImage installs nothing, so a Wayland compositor cannot map the window's
/// `app_id` (`billiards`) to an icon and shows a generic gear instead. Whenever
/// the app runs from an AppImage, register a desktop entry and the icon for that
/// id — before the window exists, so even the first launch resolves.
#[cfg(target_os = "linux")]
mod appimage_icon {
    use std::fs;
    use std::path::{Path, PathBuf};

    const APP_ID: &str = "billiards";
    const ICON_PNG: &[u8] = include_bytes!("../icons/icon.png");

    pub fn register() {
        let Some(appimage) = std::env::var_os("APPIMAGE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
        else {
            return;
        };
        let Some(data_home) = data_home() else {
            return;
        };
        let entry = data_home
            .join("applications")
            .join(format!("{APP_ID}.desktop"));

        // Never shadow the entry a .deb, .rpm or snap install already provides.
        if entry_is_installed_elsewhere(&entry) {
            return;
        }

        let icon = data_home.join(format!("icons/hicolor/512x512/apps/{APP_ID}.png"));
        if let Some(dir) = icon.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Some(dir) = entry.parent() {
            let _ = fs::create_dir_all(dir);
        }
        // The icon is cosmetic: if any of this fails, the app still runs.
        let _ = write_if_changed(&icon, ICON_PNG);
        let _ = write_if_changed(&entry, desktop_entry(&appimage).as_bytes());
    }

    fn desktop_entry(appimage: &Path) -> String {
        format!(
            "[Desktop Entry]
Type=Application
Name=Billiards
Comment=Desktop wrapper for the billiards web game
Exec={}
Icon={APP_ID}
Terminal=false
Categories=Game;
StartupWMClass={APP_ID}
NoDisplay=true
",
            exec_arg(appimage)
        )
    }

    /// `Exec=` holds one argument, escaped, not a shell-command string.
    fn exec_arg(appimage: &Path) -> String {
        let path = appimage.to_string_lossy().replace('%', "%%");
        if path.contains([' ', '\t', '"']) {
            format!("\"{}\"", path.replace('"', "\\\""))
        } else {
            path
        }
    }

    fn data_home() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
            return Some(PathBuf::from(dir));
        }
        let home = std::env::var_os("HOME").filter(|value| !value.is_empty())?;
        Some(PathBuf::from(home).join(".local/share"))
    }

    fn xdg_data_dirs() -> Vec<PathBuf> {
        match std::env::var_os("XDG_DATA_DIRS").filter(|value| !value.is_empty()) {
            Some(dirs) => std::env::split_paths(&dirs).collect(),
            None => vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ],
        }
    }

    /// True when another entry already answers to this app id, i.e. the app was
    /// installed as a package. Our own entry does not count — it gets rewritten
    /// when the AppImage moves or is renamed.
    fn entry_is_installed_elsewhere(ours: &Path) -> bool {
        let appdir = std::env::var_os("APPDIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        entry_is_installed_in(&xdg_data_dirs(), ours, appdir.as_deref())
    }

    /// AppRun puts the bundle's own `usr/share` first on `XDG_DATA_DIRS`, so the
    /// desktop file shipped inside an AppImage would otherwise look like a
    /// package install and block registration on every launch.
    fn entry_is_installed_in(dirs: &[PathBuf], ours: &Path, appdir: Option<&Path>) -> bool {
        dirs.iter().any(|dir| {
            if appdir.is_some_and(|root| dir.starts_with(root)) {
                return false;
            }
            let candidate = dir.join("applications").join(format!("{APP_ID}.desktop"));
            candidate != ours && candidate.exists()
        })
    }

    fn write_if_changed(path: &Path, contents: &[u8]) -> std::io::Result<()> {
        if fs::read(path).is_ok_and(|current| current == contents) {
            return Ok(());
        }
        fs::write(path, contents)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn plain_path_is_used_as_is() {
            assert_eq!(
                exec_arg(Path::new("/home/me/Apps/billiards.AppImage")),
                "/home/me/Apps/billiards.AppImage"
            );
        }

        #[test]
        fn path_with_space_is_quoted_and_percent_escaped() {
            assert_eq!(
                exec_arg(Path::new("/home/me/My 100% Apps/billiards.AppImage")),
                "\"/home/me/My 100%% Apps/billiards.AppImage\""
            );
        }

        #[test]
        fn bundled_entry_inside_the_appdir_does_not_count_as_installed() {
            let root = std::env::temp_dir().join(format!("billiards-appdir-{}", std::process::id()));
            let share = root.join("usr/share");
            let apps = share.join("applications");
            std::fs::create_dir_all(&apps).unwrap();
            std::fs::write(apps.join("billiards.desktop"), "[Desktop Entry]\n").unwrap();

            let ours = std::env::temp_dir().join("ours/applications/billiards.desktop");
            let dirs = [share.clone()];

            // Inside the AppImage the bundled share dir must be ignored...
            assert!(!entry_is_installed_in(&dirs, &ours, Some(&root)));
            // ...but the same dir outside an AppImage is a real system install.
            assert!(entry_is_installed_in(&dirs, &ours, None));

            let _ = std::fs::remove_dir_all(&root);
        }

        #[test]
        fn entry_points_at_the_appimage_and_hides_from_the_menu() {
            let entry = desktop_entry(Path::new("/opt/billiards.AppImage"));
            assert!(entry.contains("\nExec=/opt/billiards.AppImage\n"));
            assert!(entry.contains("\nIcon=billiards\n"));
            assert!(entry.contains("\nStartupWMClass=billiards\n"));
            assert!(entry.contains("\nNoDisplay=true\n"));
            assert!(entry.starts_with("[Desktop Entry]\n"));
        }
    }
}
