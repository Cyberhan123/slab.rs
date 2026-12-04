//! The admin token slab-server requires, as the desktop host sees it.
//!
//! The host talks to the server on its own behalf — plugin RPC and events over
//! WebSocket, the diagnostics export over HTTP — and those calls need the admin
//! token like any other client's. The server reads the token from the settings
//! files it was started with, so the host reads the same files.

use std::path::{Path, PathBuf};

use super::sidecar::ServerSidecarConfig;
use tauri::Manager;

/// The settings files slab-server was started with: the base file and, when a
/// workspace was open at launch, the overlay that takes precedence over it.
#[derive(Clone, Debug, Default)]
pub struct ServerSettings {
    path: Option<PathBuf>,
    overlay_path: Option<PathBuf>,
}

impl ServerSettings {
    pub fn new(config: &ServerSidecarConfig) -> Self {
        Self {
            path: config.settings_path.clone(),
            overlay_path: config.settings_overlay_path.clone(),
        }
    }

    /// The admin token slab-server requires right now, `None` when none is
    /// configured. Read on every call: the token can change while the app runs
    /// (the settings page), and the server picks the new one up at once.
    pub fn admin_token(&self) -> Option<String> {
        self.overlay_path
            .as_deref()
            .and_then(admin_token_in)
            .or_else(|| self.path.as_deref().and_then(admin_token_in))
    }
}

/// `server.admin.token` as written in one settings file; unreadable or invalid
/// files count as "no token here".
fn admin_token_in(path: &Path) -> Option<String> {
    let document: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    document
        .pointer("/server/admin/token")?
        .as_str()
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

/// [`ServerSettings::admin_token`] for the server this host is running.
pub fn server_admin_token<R: tauri::Runtime>(app_handle: &tauri::AppHandle<R>) -> Option<String> {
    app_handle.try_state::<ServerSettings>()?.admin_token()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::ServerSettings;

    fn settings_file(dir: &Path, name: &str, token: Option<&str>) -> PathBuf {
        let path = dir.join(name);
        let document = match token {
            Some(token) => {
                serde_json::json!({ "server": { "address": "127.0.0.1:3000", "admin": { "token": token } } })
            }
            None => serde_json::json!({ "server": { "address": "127.0.0.1:3000" } }),
        };
        fs::write(&path, document.to_string()).expect("write settings file");
        path
    }

    #[test]
    fn the_token_comes_from_the_base_settings_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings = ServerSettings {
            path: Some(settings_file(dir.path(), "settings.json", Some(" base-token "))),
            overlay_path: None,
        };

        assert_eq!(settings.admin_token().as_deref(), Some("base-token"));
    }

    #[test]
    fn the_workspace_overlay_wins_when_it_names_a_token() {
        let dir = tempfile::tempdir().expect("tempdir");
        let overlay = settings_file(dir.path(), "overlay.json", Some("overlay-token"));
        let settings = ServerSettings {
            path: Some(settings_file(dir.path(), "settings.json", Some("base-token"))),
            overlay_path: Some(overlay),
        };

        assert_eq!(settings.admin_token().as_deref(), Some("overlay-token"));

        // An overlay without the key leaves the base file in charge.
        let overlay_without_token = settings_file(dir.path(), "overlay-plain.json", None);
        let settings = ServerSettings { overlay_path: Some(overlay_without_token), ..settings };
        assert_eq!(settings.admin_token().as_deref(), Some("base-token"));
    }

    #[test]
    fn no_token_blank_tokens_and_unreadable_files_all_mean_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        let blank = settings_file(dir.path(), "blank.json", Some("   "));
        let not_json = dir.path().join("not-json.json");
        fs::write(&not_json, "{ not json").expect("write invalid settings file");

        for settings in [
            ServerSettings::default(),
            ServerSettings { path: Some(dir.path().join("missing.json")), overlay_path: None },
            ServerSettings { path: Some(not_json), overlay_path: None },
            ServerSettings { path: Some(blank), overlay_path: None },
        ] {
            assert_eq!(settings.admin_token(), None);
        }
    }
}
