//! Core library for `pikvm-client-rs`.
//!
//! Houses PiKVM protocol helpers (WebSocket HID & Janus WebRTC signaling),
//! US<->JIS bidirectional keymap translation, and TOML configuration persistence.

pub mod client;
pub mod config;
pub mod keymap;
pub mod protocol;

/// Returns the crate version string for smoke-testing Tauri <-> Rust IPC.
pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_non_empty() {
        assert!(!core_version().is_empty());
    }
}
