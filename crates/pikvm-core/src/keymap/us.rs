use super::{ascii_letter_code, CharStroke, KeyMapping, Keymap};

/// US passthrough keymap (US host -> US target).
pub struct UsKeymap;

impl Keymap for UsKeymap {
    fn name(&self) -> &'static str {
        "US (Passthrough)"
    }

    fn map_key(&self, host_code: &str, _host_shift: bool) -> KeyMapping {
        KeyMapping::passthrough(host_code)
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
            '@' => Some(CharStroke::new("Digit2", true)),
            '#' => Some(CharStroke::new("Digit3", true)),
            '$' => Some(CharStroke::new("Digit4", true)),
            '%' => Some(CharStroke::new("Digit5", true)),
            '^' => Some(CharStroke::new("Digit6", true)),
            '&' => Some(CharStroke::new("Digit7", true)),
            '*' => Some(CharStroke::new("Digit8", true)),
            '(' => Some(CharStroke::new("Digit9", true)),
            ')' => Some(CharStroke::new("Digit0", true)),
            '-' => Some(CharStroke::new("Minus", false)),
            '_' => Some(CharStroke::new("Minus", true)),
            '=' => Some(CharStroke::new("Equal", false)),
            '+' => Some(CharStroke::new("Equal", true)),
            '[' => Some(CharStroke::new("BracketLeft", false)),
            '{' => Some(CharStroke::new("BracketLeft", true)),
            ']' => Some(CharStroke::new("BracketRight", false)),
            '}' => Some(CharStroke::new("BracketRight", true)),
            '\\' => Some(CharStroke::new("Backslash", false)),
            '|' => Some(CharStroke::new("Backslash", true)),
            ';' => Some(CharStroke::new("Semicolon", false)),
            ':' => Some(CharStroke::new("Semicolon", true)),
            '\'' => Some(CharStroke::new("Quote", false)),
            '"' => Some(CharStroke::new("Quote", true)),
            '`' => Some(CharStroke::new("Backquote", false)),
            '~' => Some(CharStroke::new("Backquote", true)),
            ',' => Some(CharStroke::new("Comma", false)),
            '<' => Some(CharStroke::new("Comma", true)),
            '.' => Some(CharStroke::new("Period", false)),
            '>' => Some(CharStroke::new("Period", true)),
            '/' => Some(CharStroke::new("Slash", false)),
            '?' => Some(CharStroke::new("Slash", true)),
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
    fn us_char_to_stroke_samples() {
        assert_eq!(
            UsKeymap.char_to_stroke('@'),
            Some(CharStroke::new("Digit2", true))
        );
        assert_eq!(
            UsKeymap.char_to_stroke('A'),
            Some(CharStroke::new("KeyA", true))
        );
        assert_eq!(
            UsKeymap.char_to_stroke('a'),
            Some(CharStroke::new("KeyA", false))
        );
    }
}
