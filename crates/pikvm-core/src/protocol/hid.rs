use serde::{Deserialize, Serialize};

/// Mouse button identifiers accepted by PiKVM `/api/ws`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Up,
    Down,
}

/// Absolute mouse coordinate in PiKVM's signed 16-bit range (`-32768..=32767`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbsPoint {
    pub x: i16,
    pub y: i16,
}

/// Relative mouse delta in signed 8-bit range (`-127..=127`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelDelta {
    pub x: i8,
    pub y: i8,
}

/// Mouse wheel delta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WheelDelta {
    pub x: i32,
    pub y: i32,
}

/// Outbound HID event payload for PiKVM `/api/ws`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event_type", content = "event", rename_all = "snake_case")]
pub enum HidEvent {
    Key { key: String, state: bool },
    MouseMove { to: AbsPoint },
    MouseRelative { delta: RelDelta },
    MouseButton { button: MouseButton, state: bool },
    MouseWheel { delta: WheelDelta },
}

impl HidEvent {
    pub fn key(code: impl Into<String>, state: bool) -> Self {
        Self::Key {
            key: code.into(),
            state,
        }
    }

    /// Build an absolute mouse move event from normalized coordinates (`0.0..=1.0`).
    pub fn mouse_move_normalized(norm_x: f64, norm_y: f64) -> Self {
        Self::MouseMove {
            to: AbsPoint {
                x: normalize_abs_coord(norm_x),
                y: normalize_abs_coord(norm_y),
            },
        }
    }

    pub fn mouse_relative(dx: i8, dy: i8) -> Self {
        Self::MouseRelative {
            delta: RelDelta {
                x: dx.clamp(-127, 127),
                y: dy.clamp(-127, 127),
            },
        }
    }

    pub fn mouse_button(button: MouseButton, state: bool) -> Self {
        Self::MouseButton { button, state }
    }

    pub fn mouse_wheel(dx: i32, dy: i32) -> Self {
        Self::MouseWheel {
            delta: WheelDelta { x: dx, y: dy },
        }
    }

    pub fn to_json_string(&self) -> serde_json::Result<String> {
        serde_json::to_string(self)
    }
}

/// Map normalized `[0.0, 1.0]` coordinate into PiKVM signed 16-bit absolute HID space `[-32768, 32767]`.
pub fn normalize_abs_coord(norm: f64) -> i16 {
    if !norm.is_finite() {
        return 0;
    }
    let clamped = norm.clamp(0.0, 1.0);
    let scaled = (clamped * 65536.0 - 32768.0).round();
    scaled.clamp(i16::MIN as f64, i16::MAX as f64) as i16
}

/// PiKVM built-in mouse jiggler state reported via `/api/ws` (`hid` event).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JigglerState {
    /// Whether the jiggler feature is enabled in PiKVM's configuration.
    pub enabled: bool,
    /// Whether the jiggler is currently active.
    pub active: bool,
    /// Configured jiggler interval in seconds on PiKVM, if reported.
    pub interval: Option<u64>,
}

/// Extract `JigglerState` from a PiKVM `/api/ws` JSON text frame when `event_type`
/// is `"hid"` (or `"hid_state"`) and contains a `jiggler` object.
pub fn parse_jiggler_state_from_ws(raw: &str) -> Option<JigglerState> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let event_type = val.get("event_type")?.as_str()?;
    if event_type != "hid" && event_type != "hid_state" {
        return None;
    }
    let jiggler = val.get("event")?.get("jiggler")?;
    let enabled = jiggler.get("enabled")?.as_bool()?;
    let active = jiggler
        .get("active")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let interval = jiggler.get("interval").and_then(|v| v.as_u64());
    Some(JigglerState {
        enabled,
        active,
        interval,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialize_key_event() {
        let ev = HidEvent::key("KeyA", true);
        let json: serde_json::Value =
            serde_json::from_str(&ev.to_json_string().unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "event_type": "key",
                "event": { "key": "KeyA", "state": true }
            })
        );
    }

    #[test]
    fn serialize_mouse_events() {
        let mv = HidEvent::mouse_move_normalized(0.0, 1.0);
        let json: serde_json::Value =
            serde_json::from_str(&mv.to_json_string().unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "event_type": "mouse_move",
                "event": { "to": { "x": -32768, "y": 32767 } }
            })
        );

        let btn = HidEvent::mouse_button(MouseButton::Left, true);
        let json: serde_json::Value =
            serde_json::from_str(&btn.to_json_string().unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "event_type": "mouse_button",
                "event": { "button": "left", "state": true }
            })
        );

        let rel = HidEvent::mouse_relative(5, -3);
        let json: serde_json::Value =
            serde_json::from_str(&rel.to_json_string().unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "event_type": "mouse_relative",
                "event": { "delta": { "x": 5, "y": -3 } }
            })
        );
    }

    #[test]
    fn abs_coord_clamps_bounds_and_nan() {
        assert_eq!(normalize_abs_coord(0.0), -32768);
        assert_eq!(normalize_abs_coord(0.5), 0);
        assert_eq!(normalize_abs_coord(1.0), 32767);
        assert_eq!(normalize_abs_coord(-0.5), -32768);
        assert_eq!(normalize_abs_coord(1.5), 32767);
        assert_eq!(normalize_abs_coord(f64::NAN), 0);
    }

    #[test]
    fn parse_jiggler_state_from_ws_events() {
        let active_msg = r#"{
            "event_type": "hid",
            "event": {
                "enabled": true,
                "online": true,
                "jiggler": { "enabled": true, "active": true, "interval": 60 }
            }
        }"#;
        assert_eq!(
            parse_jiggler_state_from_ws(active_msg),
            Some(JigglerState {
                enabled: true,
                active: true,
                interval: Some(60),
            })
        );

        let disabled_msg = r#"{
            "event_type": "hid",
            "event": { "jiggler": { "enabled": false, "active": false } }
        }"#;
        assert_eq!(
            parse_jiggler_state_from_ws(disabled_msg),
            Some(JigglerState {
                enabled: false,
                active: false,
                interval: None,
            })
        );

        let unrelated = r#"{"event_type": "streamer", "event": {"online": true}}"#;
        assert_eq!(parse_jiggler_state_from_ws(unrelated), None);
    }
}
