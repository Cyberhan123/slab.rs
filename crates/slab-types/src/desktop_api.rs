pub const DESKTOP_API_HOST: &str = "127.0.0.1";
pub const DESKTOP_API_PORT: u16 = 3000;
pub const DESKTOP_API_BIND: &str = "127.0.0.1:3000";
pub const DESKTOP_API_ORIGIN: &str = "http://127.0.0.1:3000";

pub const DESKTOP_DEV_ALLOWED_ORIGINS: [&str; 4] = [
    "http://localhost:1420",
    "http://127.0.0.1:1420",
    "http://cn.cyberhan.slab.localhost",
    "cn.cyberhan.slab://localhost",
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

pub const fn desktop_dev_allowed_origins() -> &'static [&'static str; 4] {
    &DESKTOP_DEV_ALLOWED_ORIGINS
}

pub const fn web_dev_allowed_origins() -> &'static [&'static str; 2] {
    &WEB_DEV_ALLOWED_ORIGINS
}
