//! # Native settings store — the modern `Astro.cfg`
//!
//! JSON in the OS's per-user config folder: `%APPDATA%\AstroRock` on
//! Windows, `~/Library/Application Support/AstroRock` on macOS,
//! `$XDG_CONFIG_HOME/astrorock` (or `~/.config/astrorock`) elsewhere.
//! Falls back to the working directory when the variable is unset,
//! e.g. odd CI shells.

use std::ffi::OsString;
use std::path::PathBuf;

use astrorock_core::settings::SettingsStore;

pub struct FileSettings {
    path: PathBuf,
}

impl FileSettings {
    pub fn new() -> Self {
        Self {
            path: default_dir().join("settings.json"),
        }
    }
}

/// The folder the settings file (and crash reports) live in on this OS.
pub fn default_dir() -> PathBuf {
    settings_dir(std::env::consts::OS, |key| std::env::var_os(key))
}

/// The OS's per-user config folder for `os` (a `std::env::consts::OS`
/// value), reading environment variables through `env` so tests can
/// pin them. Falls back to the working directory when the variable it
/// needs is unset.
fn settings_dir(os: &str, env: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    let var = |key: &str| env(key).map(PathBuf::from);
    let dir = match os {
        "windows" => var("APPDATA").map(|base| base.join("AstroRock")),
        "macos" => var("HOME").map(|home| home.join("Library/Application Support/AstroRock")),
        // The XDG spec treats an empty XDG_CONFIG_HOME as unset.
        _ => env("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| var("HOME").map(|home| home.join(".config")))
            .map(|base| base.join("astrorock")),
    };
    dir.unwrap_or_else(|| PathBuf::from("."))
}

impl SettingsStore for FileSettings {
    fn load(&self) -> Option<String> {
        std::fs::read_to_string(&self.path).ok()
    }

    fn save(&self, json: &str) {
        if let Some(dir) = self.path.parent() {
            if let Err(err) = std::fs::create_dir_all(dir) {
                eprintln!("settings: create {} failed: {err}", dir.display());
            }
        }
        if let Err(err) = std::fs::write(&self.path, json) {
            eprintln!("settings: save failed ({}): {err}", self.path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_through_a_temp_file() {
        let dir = std::env::temp_dir().join(format!("astrorock-settings-{}", std::process::id()));
        let store = FileSettings {
            path: dir.join("settings.json"),
        };
        assert!(store.load().is_none());
        store.save("{\"start_level\": 5}");
        assert_eq!(store.load().as_deref(), Some("{\"start_level\": 5}"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn dir_for(os: &str, vars: &[(&str, &str)]) -> PathBuf {
        settings_dir(os, |key| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| OsString::from(v))
        })
    }

    #[test]
    fn windows_uses_appdata() {
        let appdata = r"C:\Users\a\AppData\Roaming";
        assert_eq!(
            dir_for("windows", &[("APPDATA", appdata), ("HOME", "/h")]),
            PathBuf::from(appdata).join("AstroRock")
        );
    }

    #[test]
    fn macos_uses_application_support() {
        assert_eq!(
            dir_for("macos", &[("HOME", "/Users/a")]),
            PathBuf::from("/Users/a/Library/Application Support/AstroRock")
        );
    }

    #[test]
    fn linux_uses_xdg_config_home_then_dot_config() {
        assert_eq!(
            dir_for("linux", &[("XDG_CONFIG_HOME", "/x"), ("HOME", "/home/a")]),
            PathBuf::from("/x/astrorock")
        );
        assert_eq!(
            dir_for("linux", &[("HOME", "/home/a")]),
            PathBuf::from("/home/a/.config/astrorock")
        );
    }

    #[test]
    fn save_creates_the_settings_folder() {
        let root = std::env::temp_dir().join(format!("astrorock-cfgdir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = FileSettings {
            path: root.join("nested/AstroRock/settings.json"),
        };
        store.save("{}");
        let saved = store.load();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(saved.as_deref(), Some("{}"));
    }
}
