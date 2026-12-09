use super::{ascii_letter_code, CharStroke, KeyMapping, Keymap, ShiftAction};

/// US host -> JIS target keymap translation (W3C `KeyboardEvent.code`).
pub struct JisKeymap;

impl Keymap for JisKeymap {
    fn name(&self) -> &'static str {
        "JIS (US->JIS converted)"
    }

    fn map_key(&self, host_code: &str, host_shift: bool) -> KeyMapping {
        if host_shift {
            // US Shifted keys -> JIS target
            match host_code {
                // US Shift+2 = '@' -> JIS: BracketLeft, Shift OFF
                "Digit2" => KeyMapping::new("BracketLeft", ShiftAction::SuppressShift),
                // US Shift+6 = '^' -> JIS: Equal, Shift OFF
                "Digit6" => KeyMapping::new("Equal", ShiftAction::SuppressShift),
                // US Shift+7 = '&' -> JIS: Digit6, Shift ON
                "Digit7" => KeyMapping::new("Digit6", ShiftAction::ForceShift),
                // US Shift+8 = '*' -> JIS: Quote, Shift ON
                "Digit8" => KeyMapping::new("Quote", ShiftAction::ForceShift),
                // US Shift+9 = '(' -> JIS: Digit8, Shift ON
                "Digit9" => KeyMapping::new("Digit8", ShiftAction::ForceShift),
                // US Shift+0 = ')' -> JIS: Digit9, Shift ON
                "Digit0" => KeyMapping::new("Digit9", ShiftAction::ForceShift),
                // US Shift+- = '_' -> JIS: IntlRo, Shift ON
                "Minus" => KeyMapping::new("IntlRo", ShiftAction::ForceShift),
                // US Shift+= = '+' -> JIS: Semicolon, Shift ON
                "Equal" => KeyMapping::new("Semicolon", ShiftAction::ForceShift),
                // US Shift+` = '~' -> JIS: Equal, Shift ON
                "Backquote" => KeyMapping::new("Equal", ShiftAction::ForceShift),
                // US Shift+; = ':' -> JIS: Quote, Shift OFF
                "Semicolon" => KeyMapping::new("Quote", ShiftAction::SuppressShift),
                // US Shift+' = '"' -> JIS: Digit2, Shift ON
                "Quote" => KeyMapping::new("Digit2", ShiftAction::ForceShift),
                // US Shift+[ = '{' -> JIS: BracketRight, Shift ON
                "BracketLeft" => KeyMapping::new("BracketRight", ShiftAction::ForceShift),
                // US Shift+] = '}' -> JIS: Backslash (JIS ']' / '}'), Shift ON
                "BracketRight" => KeyMapping::new("Backslash", ShiftAction::ForceShift),
                // US Shift+\ = '|' -> JIS: IntlYen, Shift ON
                "Backslash" => KeyMapping::new("IntlYen", ShiftAction::ForceShift),
                _ => KeyMapping::passthrough(host_code),
            }
        } else {
            // US Unshifted keys -> JIS target
            match host_code {
                // US '=' -> JIS: Minus, Shift ON
                "Equal" => KeyMapping::new("Minus", ShiftAction::ForceShift),
                // US '`' -> JIS: BracketLeft, Shift ON
                "Backquote" => KeyMapping::new("BracketLeft", ShiftAction::ForceShift),
                // US '[' -> JIS: BracketRight, Shift OFF
                "BracketLeft" => KeyMapping::new("BracketRight", ShiftAction::SuppressShift),
                // US ']' -> JIS: Backslash (JIS ']' / '}'), Shift OFF
                "BracketRight" => KeyMapping::new("Backslash", ShiftAction::SuppressShift),
                // US '\' -> JIS: IntlYen, Shift OFF
                "Backslash" => KeyMapping::new("IntlYen", ShiftAction::SuppressShift),
                // US ''' -> JIS: Digit7, Shift ON
                "Quote" => KeyMapping::new("Digit7", ShiftAction::ForceShift),
                _ => KeyMapping::passthrough(host_code),
            }
        }
    }

    fn char_to_stroke(&self, ch: char) -> Option<CharStroke> {
        if let Some(stroke) = ascii_letter_code(ch) {
            return Some(stroke);
        }
        match ch {
            '1' => Some(CharStroke::new("Digit1", false)),
            '2' => Some(CharStroke::new("Digit2", false)),
            '3' => Some(CharStroke::new("Digit3", false)),
            '4' => Some(CharStroke::new("Digit4", false)),
            '5' => Some(CharStroke::new("Digit5", false)),
            '6' => Some(CharStroke::new("Digit6", false)),
            '7' => Some(CharStroke::new("Digit7", false)),
            '8' => Some(CharStroke::new("Digit8", false)),
            '9' => Some(CharStroke::new("Digit9", false)),
            '0' => Some(CharStroke::new("Digit0", false)),
            '!' => Some(CharStroke::new("Digit1", true)),
            '"' => Some(CharStroke::new("Digit2", true)),
            '#' => Some(CharStroke::new("Digit3", true)),
            '$' => Some(CharStroke::new("Digit4", true)),
            '%' => Some(CharStroke::new("Digit5", true)),
            '&' => Some(CharStroke::new("Digit6", true)),
            '\'' => Some(CharStroke::new("Digit7", true)),
            '(' => Some(CharStroke::new("Digit8", true)),
            ')' => Some(CharStroke::new("Digit9", true)),
            '-' => Some(CharStroke::new("Minus", false)),
            '=' => Some(CharStroke::new("Minus", true)),
            '^' => Some(CharStroke::new("Equal", false)),
            '~' => Some(CharStroke::new("Equal", true)),
            '@' => Some(CharStroke::new("BracketLeft", false)),
            '`' => Some(CharStroke::new("BracketLeft", true)),
            '[' => Some(CharStroke::new("BracketRight", false)),
            '{' => Some(CharStroke::new("BracketRight", true)),
            ']' => Some(CharStroke::new("Backslash", false)),
            '}' => Some(CharStroke::new("Backslash", true)),
            ':' => Some(CharStroke::new("Quote", false)),
            '*' => Some(CharStroke::new("Quote", true)),
            ';' => Some(CharStroke::new("Semicolon", false)),
            '+' => Some(CharStroke::new("Semicolon", true)),
            ',' => Some(CharStroke::new("Comma", false)),
            '<' => Some(CharStroke::new("Comma", true)),
            '.' => Some(CharStroke::new("Period", false)),
            '>' => Some(CharStroke::new("Period", true)),
            '/' => Some(CharStroke::new("Slash", false)),
            '?' => Some(CharStroke::new("Slash", true)),
            '\\' => Some(CharStroke::new("IntlYen", false)),
            '|' => Some(CharStroke::new("IntlYen", true)),
            '_' => Some(CharStroke::new("IntlRo", true)),
            ' ' => Some(CharStroke::new("Space", false)),
            '\n' | '\r' => Some(CharStroke::new("Enter", false)),
            '\t' => Some(CharStroke::new("Tab", false)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_to_jis_symbols() {
        // US '@' (Shift+2) -> JIS BracketLeft (unshifted)
        assert_eq!(
            JisKeymap.map_key("Digit2", true),
            KeyMapping::new("BracketLeft", ShiftAction::SuppressShift)
        );
        // US '=' -> JIS Shift+Minus
        assert_eq!(
            JisKeymap.map_key("Equal", false),
            KeyMapping::new("Minus", ShiftAction::ForceShift)
        );
        // US '_' (Shift+Minus) -> JIS Shift+IntlRo
        assert_eq!(
            JisKeymap.map_key("Minus", true),
            KeyMapping::new("IntlRo", ShiftAction::ForceShift)
        );
        // US '|' (Shift+Backslash) -> JIS Shift+IntlYen
        assert_eq!(
            JisKeymap.map_key("Backslash", true),
            KeyMapping::new("IntlYen", ShiftAction::ForceShift)
        );
        // US ':' (Shift+Semicolon) -> JIS Quote (unshifted)
        assert_eq!(
            JisKeymap.map_key("Semicolon", true),
            KeyMapping::new("Quote", ShiftAction::SuppressShift)
        );
    }

    #[test]
    fn jis_char_to_stroke_samples() {
        assert_eq!(
            JisKeymap.char_to_stroke('@'),
            Some(CharStroke::new("BracketLeft", false))
        );
        assert_eq!(
            JisKeymap.char_to_stroke('_'),
            Some(CharStroke::new("IntlRo", true))
        );
        assert_eq!(
            JisKeymap.char_to_stroke('\\'),
            Some(CharStroke::new("IntlYen", false))
        );
    }
}
