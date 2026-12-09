pub mod jis;
pub mod jis_to_us;
pub mod us;

use serde::{Deserialize, Serialize};

/// Physical / OS keyboard layout selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardLayout {
    Us,
    Jis,
}

impl KeyboardLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            KeyboardLayout::Us => "us",
            KeyboardLayout::Jis => "jis",
        }
    }

    pub fn from_str_lossy(s: &str, default: Self) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "us" => KeyboardLayout::Us,
            "jis" => KeyboardLayout::Jis,
            _ => default,
        }
    }
}

/// How the Shift modifier should be handled on the target side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShiftAction {
    /// Keep the Shift state as provided by the host.
    Passthrough,
    /// Force Shift ON on the target side regardless of host state.
    ForceShift,
    /// Force Shift OFF on the target side regardless of host state.
    SuppressShift,
}

/// Result of translating a host W3C `KeyboardEvent.code` into a target W3C code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMapping {
    pub code: String,
    pub shift_action: ShiftAction,
}

impl KeyMapping {
    pub fn new(code: impl Into<String>, shift_action: ShiftAction) -> Self {
        Self {
            code: code.into(),
            shift_action,
        }
    }

    pub fn passthrough(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            shift_action: ShiftAction::Passthrough,
        }
    }
}

/// A single keystroke required to type a character (used for clipboard auto-paste).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharStroke {
    pub code: &'static str,
    pub shift: bool,
}

impl CharStroke {
    pub const fn new(code: &'static str, shift: bool) -> Self {
        Self { code, shift }
    }
}

pub trait Keymap: Send + Sync {
    /// Human-readable name of the active keymap translation.
    fn name(&self) -> &'static str;

    /// Translate a host W3C `KeyboardEvent.code` (with host Shift state) into a target mapping.
    fn map_key(&self, host_code: &str, host_shift: bool) -> KeyMapping;

    /// Translate an ASCII character (for clipboard auto-typing) into a target keystroke.
    fn char_to_stroke(&self, ch: char) -> Option<CharStroke>;
}

/// Passthrough keymap for JIS host -> JIS target (passes physical keys as-is,
/// while using JIS character mapping for clipboard auto-paste).
pub struct JisPassthroughKeymap;

impl Keymap for JisPassthroughKeymap {
    fn name(&self) -> &'static str {
        "JIS (Passthrough)"
    }

    fn map_key(&self, host_code: &str, _host_shift: bool) -> KeyMapping {
        KeyMapping::passthrough(host_code)
    }

    fn char_to_stroke(&self, ch: char) -> Option<CharStroke> {
        jis::JisKeymap.char_to_stroke(ch)
    }
}

/// Resolve the active `Keymap` implementation for a `(host, target)` layout pair.
pub fn resolve_keymap(host: KeyboardLayout, target: KeyboardLayout) -> Box<dyn Keymap> {
    match (host, target) {
        (KeyboardLayout::Us, KeyboardLayout::Us) => Box::new(us::UsKeymap),
        (KeyboardLayout::Jis, KeyboardLayout::Jis) => Box::new(JisPassthroughKeymap),
        (KeyboardLayout::Us, KeyboardLayout::Jis) => Box::new(jis::JisKeymap),
        (KeyboardLayout::Jis, KeyboardLayout::Us) => Box::new(jis_to_us::JisToUsKeymap),
    }
}

/// Map ASCII letter `'a'..='z'` / `'A'..='Z'` to W3C `"KeyA"..="KeyZ"`.
pub(crate) fn ascii_letter_code(ch: char) -> Option<CharStroke> {
    let shift = ch.is_ascii_uppercase();
    let code = match ch.to_ascii_lowercase() {
        'a' => "KeyA",
        'b' => "KeyB",
        'c' => "KeyC",
        'd' => "KeyD",
        'e' => "KeyE",
        'f' => "KeyF",
        'g' => "KeyG",
        'h' => "KeyH",
        'i' => "KeyI",
        'j' => "KeyJ",
        'k' => "KeyK",
        'l' => "KeyL",
        'm' => "KeyM",
        'n' => "KeyN",
        'o' => "KeyO",
        'p' => "KeyP",
        'q' => "KeyQ",
        'r' => "KeyR",
        's' => "KeyS",
        't' => "KeyT",
        'u' => "KeyU",
        'v' => "KeyV",
        'w' => "KeyW",
        'x' => "KeyX",
        'y' => "KeyY",
        'z' => "KeyZ",
        _ => return None,
    };
    Some(CharStroke::new(code, shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_all_layout_pairs() {
        assert_eq!(
            resolve_keymap(KeyboardLayout::Us, KeyboardLayout::Us).name(),
            "US (Passthrough)"
        );
        assert_eq!(
            resolve_keymap(KeyboardLayout::Jis, KeyboardLayout::Jis).name(),
            "JIS (Passthrough)"
        );
        assert_eq!(
            resolve_keymap(KeyboardLayout::Us, KeyboardLayout::Jis).name(),
            "JIS (US->JIS converted)"
        );
        assert_eq!(
            resolve_keymap(KeyboardLayout::Jis, KeyboardLayout::Us).name(),
            "US (JIS->US converted)"
        );
    }
}
