use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const APP_DIR_NAME: &str = "pikvm-client-rs";
const CONFIG_FILE_NAME: &str = "config.toml";

/// Video transport mode for PiKVM streaming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VideoMode {
    /// MJPEG over HTTP(S) (`/streamer/stream`), supported by all PiKVM models (V2/V3/V4/DIY).
    #[default]
    Mjpeg,
    /// WebRTC (H.264 via Janus `/janus/ws`), supported on PiKVM V3+.
    WebRtc,
}

/// User-defined shortcut entry in `config.toml` (`[[shortcuts]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutConfig {
    pub label: String,
    #[serde(default)]
    pub modifiers: Vec<String>,
    #[serde(default)]
    pub key: String,
}

impl ShortcutConfig {
    /// Convert configured modifier names and key name into a list of W3C `KeyboardEvent.code`
    /// strings to hold simultaneously.
    ///
    /// Returns `None` if any modifier or key name is unrecognized or if both are empty.
    pub fn to_w3c_codes(&self) -> Option<Vec<&'static str>> {
        let mut codes = Vec::with_capacity(self.modifiers.len() + 1);
        for m in &self.modifiers {
            codes.push(parse_modifier_name(m)?);
        }
        let trimmed_key = self.key.trim();
        if !trimmed_key.is_empty() {
            codes.push(parse_key_name(trimmed_key)?);
        }
        if codes.is_empty() {
            return None;
        }
        Some(codes)
    }
}

/// Parse human-friendly modifier name (compatible with `nanokvm-usb-rs`) into W3C code.
pub fn parse_modifier_name(name: &str) -> Option<&'static str> {
    match name.trim().to_ascii_lowercase().as_str() {
        "ctrl" | "lctrl" | "leftctrl" | "control" | "controlleft" => Some("ControlLeft"),
        "rctrl" | "rightctrl" | "controlright" => Some("ControlRight"),
        "shift" | "lshift" | "leftshift" | "shiftleft" => Some("ShiftLeft"),
        "rshift" | "rightshift" | "shiftright" => Some("ShiftRight"),
        "alt" | "lalt" | "leftalt" | "altleft" => Some("AltLeft"),
        "ralt" | "rightalt" | "altright" => Some("AltRight"),
        "win" | "gui" | "meta" | "super" | "lwin" | "lgui" | "metaleft" => Some("MetaLeft"),
        "rwin" | "rgui" | "metaright" => Some("MetaRight"),
        _ => None,
    }
}

/// Parse human-friendly key name (compatible with `nanokvm-usb-rs`) into W3C `KeyboardEvent.code`.
pub fn parse_key_name(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "a" | "keya" => Some("KeyA"),
        "b" | "keyb" => Some("KeyB"),
        "c" | "keyc" => Some("KeyC"),
        "d" | "keyd" => Some("KeyD"),
        "e" | "keye" => Some("KeyE"),
        "f" | "keyf" => Some("KeyF"),
        "g" | "keyg" => Some("KeyG"),
        "h" | "keyh" => Some("KeyH"),
        "i" | "keyi" => Some("KeyI"),
        "j" | "keyj" => Some("KeyJ"),
        "k" | "keyk" => Some("KeyK"),
        "l" | "keyl" => Some("KeyL"),
        "m" | "keym" => Some("KeyM"),
        "n" | "keyn" => Some("KeyN"),
        "o" | "keyo" => Some("KeyO"),
        "p" | "keyp" => Some("KeyP"),
        "q" | "keyq" => Some("KeyQ"),
        "r" | "keyr" => Some("KeyR"),
        "s" | "keys" => Some("KeyS"),
        "t" | "keyt" => Some("KeyT"),
        "u" | "keyu" => Some("KeyU"),
        "v" | "keyv" => Some("KeyV"),
        "w" | "keyw" => Some("KeyW"),
        "x" | "keyx" => Some("KeyX"),
        "y" | "keyy" => Some("KeyY"),
        "z" | "keyz" => Some("KeyZ"),
        "0" | "digit0" => Some("Digit0"),
        "1" | "digit1" => Some("Digit1"),
        "2" | "digit2" => Some("Digit2"),
        "3" | "digit3" => Some("Digit3"),
        "4" | "digit4" => Some("Digit4"),
        "5" | "digit5" => Some("Digit5"),
        "6" | "digit6" => Some("Digit6"),
        "7" | "digit7" => Some("Digit7"),
        "8" | "digit8" => Some("Digit8"),
        "9" | "digit9" => Some("Digit9"),
        "enter" | "return" => Some("Enter"),
        "esc" | "escape" => Some("Escape"),
        "backspace" | "bs" => Some("Backspace"),
        "tab" => Some("Tab"),
        "space" => Some("Space"),
        "del" | "delete" => Some("Delete"),
        "ins" | "insert" => Some("Insert"),
        "home" => Some("Home"),
        "end" => Some("End"),
        "pageup" | "pgup" => Some("PageUp"),
        "pagedown" | "pgdn" => Some("PageDown"),
        "up" | "arrowup" => Some("ArrowUp"),
        "down" | "arrowdown" => Some("ArrowDown"),
        "left" | "arrowleft" => Some("ArrowLeft"),
        "right" | "arrowright" => Some("ArrowRight"),
        "printscreen" | "prtsc" | "prtscr" => Some("PrintScreen"),
        "scrolllock" => Some("ScrollLock"),
        "pause" => Some("Pause"),
        "capslock" => Some("CapsLock"),
        "backquote" | "zenkaku" | "hankaku" => Some("Backquote"),
        "lang1" | "kana" => Some("Lang1"),
        "lang2" | "eisu" => Some("Lang2"),
        "nonconvert" | "muhenkan" => Some("NonConvert"),
        "convert" | "henkan" => Some("Convert"),
        "f1" => Some("F1"),
        "f2" => Some("F2"),
        "f3" => Some("F3"),
        "f4" => Some("F4"),
        "f5" => Some("F5"),
        "f6" => Some("F6"),
        "f7" => Some("F7"),
        "f8" => Some("F8"),
        "f9" => Some("F9"),
        "f10" => Some("F10"),
        "f11" => Some("F11"),
        "f12" => Some("F12"),
        _ => None,
    }
}

/// Persistent user configuration stored as TOML.
///
/// Note: passwords are intentionally excluded from `config.toml` to avoid plaintext storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub host: String,
    pub username: String,
    pub accept_invalid_certs: bool,
    pub video_mode: VideoMode,
    pub host_keymap: String,
    pub target_keymap: String,
    pub auto_capture_on_connect: bool,
    pub paste_ime_off: bool,
    pub jiggler_enabled: bool,
    pub jiggler_interval_secs: u64,
    pub window_width: Option<u32>,
    pub window_height: Option<u32>,
    pub shortcuts: Vec<ShortcutConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            username: "admin".to_string(),
            accept_invalid_certs: true,
            video_mode: VideoMode::Mjpeg,
            host_keymap: "us".to_string(),
            target_keymap: "jis".to_string(),
            auto_capture_on_connect: true,
            paste_ime_off: false,
            jiggler_enabled: false,
            jiggler_interval_secs: 60,
            window_width: None,
            window_height: None,
            shortcuts: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Resolve OS-standard configuration file path:
    /// - Windows: `%APPDATA%\pikvm-client-rs\config.toml`
    /// - macOS:   `$HOME/Library/Application Support/pikvm-client-rs/config.toml`
    /// - Linux:   `$XDG_CONFIG_HOME/pikvm-client-rs/config.toml` or `$HOME/.config/pikvm-client-rs/config.toml`
    pub fn default_path() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                return PathBuf::from(appdata)
                    .join(APP_DIR_NAME)
                    .join(CONFIG_FILE_NAME);
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join(APP_DIR_NAME)
                    .join(CONFIG_FILE_NAME);
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
                if !xdg.is_empty() {
                    return PathBuf::from(xdg).join(APP_DIR_NAME).join(CONFIG_FILE_NAME);
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home)
                    .join(".config")
                    .join(APP_DIR_NAME)
                    .join(CONFIG_FILE_NAME);
            }
        }
        PathBuf::from(CONFIG_FILE_NAME)
    }

    /// Load configuration from a specific path, returning defaults if missing.
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path.display()))?;
        let parsed: Self = toml::from_str(&content)
            .with_context(|| format!("Failed to parse TOML config: {}", path.display()))?;
        Ok(parsed)
    }

    /// Load configuration from the default OS path, falling back to defaults on error.
    pub fn load_or_default() -> Self {
        let path = Self::default_path();
        match Self::load_from(&path) {
            Ok(cfg) => cfg,
            Err(e) => {
                tracing::warn!("Could not load config from {}: {e}", path.display());
                Self::default()
            }
        }
    }

    /// Save configuration to a specific path (creating parent directories if needed).
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).with_context(|| {
                    format!("Failed to create config directory: {}", parent.display())
                })?;
            }
        }
        let toml_str =
            toml::to_string_pretty(self).context("Failed to serialize config to TOML")?;
        fs::write(path, toml_str)
            .with_context(|| format!("Failed to write config file: {}", path.display()))?;
        Ok(())
    }

    /// Save configuration to the default OS path.
    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::default_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_toml_roundtrip() {
        let cfg = AppConfig {
            host: "https://pikvm.local".to_string(),
            username: "admin".to_string(),
            accept_invalid_certs: true,
            video_mode: VideoMode::WebRtc,
            host_keymap: "jis".to_string(),
            target_keymap: "us".to_string(),
            auto_capture_on_connect: false,
            paste_ime_off: true,
            jiggler_enabled: true,
            jiggler_interval_secs: 120,
            window_width: Some(1440),
            window_height: Some(900),
            shortcuts: vec![ShortcutConfig {
                label: "Win + L (Lock)".to_string(),
                modifiers: vec!["win".to_string()],
                key: "L".to_string(),
            }],
        };

        let serialized = toml::to_string_pretty(&cfg).expect("serialize");
        let deserialized: AppConfig = toml::from_str(&serialized).expect("deserialize");
        assert_eq!(cfg, deserialized);
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let partial = r#"
host = "https://192.168.1.50"
jiggler_interval_secs = 30
"#;
        let parsed: AppConfig = toml::from_str(partial).expect("parse partial");
        assert_eq!(parsed.host, "https://192.168.1.50");
        assert_eq!(parsed.username, "admin");
        assert_eq!(parsed.video_mode, VideoMode::Mjpeg);
        assert_eq!(parsed.host_keymap, "us");
        assert_eq!(parsed.target_keymap, "jis");
        assert_eq!(parsed.jiggler_interval_secs, 30);
        assert!(parsed.auto_capture_on_connect);
    }

    #[test]
    fn shortcut_config_to_w3c_codes() {
        let s = ShortcutConfig {
            label: "Ctrl + Shift + Esc".to_string(),
            modifiers: vec!["ctrl".to_string(), "shift".to_string()],
            key: "Escape".to_string(),
        };
        assert_eq!(
            s.to_w3c_codes(),
            Some(vec!["ControlLeft", "ShiftLeft", "Escape"])
        );

        let win_only = ShortcutConfig {
            label: "Win".to_string(),
            modifiers: vec!["win".to_string()],
            key: String::new(),
        };
        assert_eq!(win_only.to_w3c_codes(), Some(vec!["MetaLeft"]));

        let invalid = ShortcutConfig {
            label: "Bad".to_string(),
            modifiers: vec!["ctrl".to_string()],
            key: "NoSuchKey".to_string(),
        };
        assert_eq!(invalid.to_w3c_codes(), None);
    }
}
