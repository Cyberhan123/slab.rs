pub const DESKTOP_API_HOST: &str = "127.0.0.1";
pub const DESKTOP_API_PORT: u16 = 3000;
pub const DESKTOP_API_BIND: &str = "127.0.0.1:3000";
pub const DESKTOP_API_ORIGIN: &str = "http://127.0.0.1:3000";

/// Browser origins the desktop shell is served from. The first two are the Vite dev server of
/// `packages/slab-desktop` (`tauri dev`). The other three are where Tauri 2 serves the *packaged*
/// webview from — `http://tauri.localhost` on Windows and Android, `tauri://localhost` on macOS and
/// Linux, `https://tauri.localhost` with `useHttpsScheme` — none of which depends on the app
/// identifier.
pub const DESKTOP_DEV_ALLOWED_ORIGINS: [&str; 5] = [
    "http://localhost:1420",
    "http://127.0.0.1:1420",
    "http://tauri.localhost",
    "https://tauri.localhost",
    "tauri://localhost",
];

/// Browser origins of the web shell's Vite dev server (`packages/slab-web`,
/// strict port 1430). It reaches the gateway through its `/v1` proxy, which
/// forwards the page's `Origin` unchanged.
pub const WEB_DEV_ALLOWED_ORIGINS: [&str; 2] = ["http://localhost:1430", "http://127.0.0.1:1430"];

pub const fn desktop_api_host() -> &'static str {
    DESKTOP_API_HOST
}

pub const fn desktop_api_port() -> u16 {
    DESKTOP_API_PORT
}

pub const fn desktop_api_bind() -> &'static str {
    DESKTOP_API_BIND
}

pub const fn desktop_api_origin() -> &'static str {
    DESKTOP_API_ORIGIN
}

pub const fn desktop_dev_allowed_origins() -> &'static [&'static str; 5] {
    &DESKTOP_DEV_ALLOWED_ORIGINS
}

pub const fn web_dev_allowed_origins() -> &'static [&'static str; 2] {
    &WEB_DEV_ALLOWED_ORIGINS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list is also the default CORS allow list and the plugin CSP `frame-ancestors` source, so
    /// pin it: an origin added here is trusted by every one of them.
    #[test]
    fn desktop_origins_are_the_dev_server_and_the_packaged_webview() {
        assert_eq!(
            desktop_dev_allowed_origins(),
            &[
                "http://localhost:1420",
                "http://127.0.0.1:1420",
                "http://tauri.localhost",
                "https://tauri.localhost",
                "tauri://localhost",
            ]
        );
    }
}
