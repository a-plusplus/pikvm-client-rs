use super::us::UsKeymap;
use super::{CharStroke, KeyMapping, Keymap, ShiftAction};

/// Reverse keymap translation for JIS host keyboard -> US target OS (W3C `KeyboardEvent.code`).
pub struct JisToUsKeymap;

impl Keymap for JisToUsKeymap {
    fn name(&self) -> &'static str {
        "US (JIS->US converted)"
    }

    fn map_key(&self, host_code: &str, host_shift: bool) -> KeyMapping {
        if host_shift {
            // JIS Shifted physical keys -> US target
            match host_code {
                // JIS Shift+2 = '"' -> US: Shift + Quote
                "Digit2" => KeyMapping::new("Quote", ShiftAction::ForceShift),
                // JIS Shift+6 = '&' -> US: Shift + Digit7
                "Digit6" => KeyMapping::new("Digit7", ShiftAction::ForceShift),
                // JIS Shift+7 = ''' -> US: Quote (Shift OFF)
                "Digit7" => KeyMapping::new("Quote", ShiftAction::SuppressShift),
                // JIS Shift+8 = '(' -> US: Shift + Digit9
                "Digit8" => KeyMapping::new("Digit9", ShiftAction::ForceShift),
                // JIS Shift+9 = ')' -> US: Shift + Digit0
                "Digit9" => KeyMapping::new("Digit0", ShiftAction::ForceShift),
                // JIS Shift+- = '=' -> US: Equal (Shift OFF)
                "Minus" => KeyMapping::new("Equal", ShiftAction::SuppressShift),
                // JIS Shift+^ (Equal) = '~' -> US: Shift + Backquote
                "Equal" => KeyMapping::new("Backquote", ShiftAction::ForceShift),
                // JIS Shift+@ (BracketLeft) = '`' -> US: Backquote (Shift OFF)
                "BracketLeft" => KeyMapping::new("Backquote", ShiftAction::SuppressShift),
                // JIS Shift+[ (BracketRight) = '{' -> US: Shift + BracketLeft
                "BracketRight" => KeyMapping::new("BracketLeft", ShiftAction::ForceShift),
                // JIS Shift+] (Backslash) = '}' -> US: Shift + BracketRight
                "Backslash" => KeyMapping::new("BracketRight", ShiftAction::ForceShift),
                // JIS Shift+; = '+' -> US: Shift + Equal
                "Semicolon" => KeyMapping::new("Equal", ShiftAction::ForceShift),
                // JIS Shift+: (Quote) = '*' -> US: Shift + Digit8
                "Quote" => KeyMapping::new("Digit8", ShiftAction::ForceShift),
                // JIS Shift+\ (IntlRo) = '_' -> US: Shift + Minus
                "IntlRo" => KeyMapping::new("Minus", ShiftAction::ForceShift),
                // JIS Shift+¥ (IntlYen) = '|' -> US: Shift + Backslash
                "IntlYen" => KeyMapping::new("Backslash", ShiftAction::ForceShift),
                _ => KeyMapping::passthrough(host_code),
            }
        } else {
            // JIS Unshifted physical keys -> US target
            match host_code {
                // JIS '^' (Equal) -> US: Shift + Digit6
                "Equal" => KeyMapping::new("Digit6", ShiftAction::ForceShift),
                // JIS '@' (BracketLeft) -> US: Shift + Digit2
                "BracketLeft" => KeyMapping::new("Digit2", ShiftAction::ForceShift),
                // JIS '[' (BracketRight) -> US: BracketLeft (Shift OFF)
                "BracketRight" => KeyMapping::new("BracketLeft", ShiftAction::SuppressShift),
                // JIS ']' (Backslash) -> US: BracketRight (Shift OFF)
                "Backslash" => KeyMapping::new("BracketRight", ShiftAction::SuppressShift),
                // JIS ':' (Quote) -> US: Shift + Semicolon
                "Quote" => KeyMapping::new("Semicolon", ShiftAction::ForceShift),
                // JIS '\' (IntlRo / IntlYen) -> US: Backslash (Shift OFF)
                "IntlRo" | "IntlYen" => KeyMapping::new("Backslash", ShiftAction::SuppressShift),
                _ => KeyMapping::passthrough(host_code),
            }
        }
    }

    fn char_to_stroke(&self, ch: char) -> Option<CharStroke> {
        UsKeymap.char_to_stroke(ch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jis_to_us_symbols() {
        // JIS '@' (BracketLeft, unshifted) -> US Shift+Digit2
        assert_eq!(
            JisToUsKeymap.map_key("BracketLeft", false),
            KeyMapping::new("Digit2", ShiftAction::ForceShift)
        );
        // JIS '_' (IntlRo, shifted) -> US Shift+Minus
        assert_eq!(
            JisToUsKeymap.map_key("IntlRo", true),
            KeyMapping::new("Minus", ShiftAction::ForceShift)
        );
        // JIS ':' (Quote, unshifted) -> US Shift+Semicolon
        assert_eq!(
            JisToUsKeymap.map_key("Quote", false),
            KeyMapping::new("Semicolon", ShiftAction::ForceShift)
        );
        // JIS '=' (Minus, shifted) -> US Equal (unshifted)
        assert_eq!(
            JisToUsKeymap.map_key("Minus", true),
            KeyMapping::new("Equal", ShiftAction::SuppressShift)
        );
    }
}
