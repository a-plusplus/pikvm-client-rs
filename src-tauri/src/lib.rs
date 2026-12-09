use pikvm_core::client::{
    authenticate, build_http_client, ConnectionParams, HidSession, JanusSession, MjpegProxy,
    PiKvmEndpoint,
};
use pikvm_core::config::AppConfig;
use pikvm_core::keymap::{resolve_keymap, KeyboardLayout, ShiftAction};
use pikvm_core::protocol::hid::{HidEvent, MouseButton};
use serde::Serialize;
use std::collections::HashSet;
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, Size, State, WindowEvent};
use tokio::sync::Mutex;

#[derive(Debug, Serialize)]
struct AppInfo {
    name: &'static str,
    core_version: &'static str,
}

#[derive(Debug, Serialize)]
struct ConnectResult {
    mjpeg_url: String,
    host: String,
}

struct ActiveConnection {
    endpoint: PiKvmEndpoint,
    auth_token: String,
    accept_invalid_certs: bool,
    hid: HidSession,
    mjpeg_proxy: MjpegProxy,
    janus: Option<JanusSession>,
    pressed_keys: HashSet<String>,
}

struct AppState {
    conn: Mutex<Option<ActiveConnection>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            conn: Mutex::new(None),
        }
    }
}

#[tauri::command]
fn get_app_info() -> AppInfo {
    AppInfo {
        name: "pikvm-client-rs",
        core_version: pikvm_core::core_version(),
    }
}

#[tauri::command]
fn load_config() -> AppConfig {
    AppConfig::load_or_default()
}

#[tauri::command]
fn save_config(mut config: AppConfig) -> Result<(), String> {
    if config.window_width.is_none() || config.window_height.is_none() {
        let existing = AppConfig::load_or_default();
        if config.window_width.is_none() {
            config.window_width = existing.window_width;
        }
        if config.window_height.is_none() {
            config.window_height = existing.window_height;
        }
    }
    config.save().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn connect_pikvm(
    state: State<'_, AppState>,
    host: String,
    username: String,
    password: String,
    accept_invalid_certs: bool,
) -> Result<ConnectResult, String> {
    // Clean up any existing session before establishing a new one
    {
        let mut guard = state.conn.lock().await;
        if let Some(prev) = guard.take() {
            if let Some(j) = prev.janus {
                j.close();
            }
            prev.mjpeg_proxy.stop();
            prev.hid.close();
        }
    }

    let endpoint = PiKvmEndpoint::parse(&host).map_err(|e| format!("{e:#}"))?;
    let http = build_http_client(accept_invalid_certs).map_err(|e| format!("{e:#}"))?;
    let params = ConnectionParams {
        endpoint: endpoint.clone(),
        username,
        password,
        accept_invalid_certs,
    };

    tracing::info!("Connecting to PiKVM: host={host}, accept_invalid_certs={accept_invalid_certs}");
    let auth_token = authenticate(&http, &params)
        .await
        .map_err(|e| format!("{e:#}"))?;
    tracing::info!("PiKVM authentication succeeded");
    let hid = HidSession::connect(&endpoint, &auth_token, accept_invalid_certs)
        .await
        .map_err(|e| format!("{e:#}"))?;
    tracing::info!("PiKVM HID WebSocket connected");
    let mjpeg_upstream = endpoint.mjpeg_url().map_err(|e| format!("{e:#}"))?;
    let mjpeg_proxy = MjpegProxy::start(http, mjpeg_upstream, auth_token.clone())
        .await
        .map_err(|e| format!("{e:#}"))?;

    let mjpeg_url = mjpeg_proxy.stream_url().to_string();

    let mut guard = state.conn.lock().await;
    *guard = Some(ActiveConnection {
        endpoint,
        auth_token,
        accept_invalid_certs,
        hid,
        mjpeg_proxy,
        janus: None,
        pressed_keys: HashSet::new(),
    });

    Ok(ConnectResult { mjpeg_url, host })
}

#[tauri::command]
async fn disconnect_pikvm(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.conn.lock().await;
    if let Some(conn) = guard.take() {
        for key in &conn.pressed_keys {
            let _ = conn.hid.send(HidEvent::key(key.clone(), false));
        }
        if let Some(j) = conn.janus {
            j.close();
        }
        conn.mjpeg_proxy.stop();
        conn.hid.close();
    }
    Ok(())
}

#[tauri::command]
async fn send_key(
    state: State<'_, AppState>,
    host_code: String,
    pressed: bool,
    host_shift: bool,
    non_shift_mod: bool,
    host_layout: String,
    target_layout: String,
) -> Result<(), String> {
    let mut guard = state.conn.lock().await;
    let Some(conn) = guard.as_mut() else {
        return Ok(());
    };

    let host_l = KeyboardLayout::from_str_lossy(&host_layout, KeyboardLayout::Us);
    let target_l = KeyboardLayout::from_str_lossy(&target_layout, KeyboardLayout::Jis);

    if non_shift_mod || !pressed {
        let mapped_code = if non_shift_mod {
            host_code.clone()
        } else {
            let km = resolve_keymap(host_l, target_l);
            km.map_key(&host_code, host_shift).code
        };
        if pressed {
            conn.pressed_keys.insert(mapped_code.clone());
        } else {
            conn.pressed_keys.remove(&mapped_code);
            conn.pressed_keys.remove(&host_code);
        }
        conn.hid
            .send(HidEvent::key(mapped_code, pressed))
            .map_err(|e| format!("{e:#}"))?;
        return Ok(());
    }

    let km = resolve_keymap(host_l, target_l);
    let mapping = km.map_key(&host_code, host_shift);

    // Temporarily adjust Shift when US<->JIS translation requires ForceShift / SuppressShift
    match mapping.shift_action {
        ShiftAction::ForceShift if !host_shift => {
            conn.hid
                .send(HidEvent::key("ShiftLeft", true))
                .map_err(|e| format!("{e:#}"))?;
            conn.pressed_keys.insert(mapping.code.clone());
            conn.hid
                .send(HidEvent::key(mapping.code.clone(), true))
                .map_err(|e| format!("{e:#}"))?;
            conn.hid
                .send(HidEvent::key("ShiftLeft", false))
                .map_err(|e| format!("{e:#}"))?;
        }
        ShiftAction::SuppressShift if host_shift => {
            conn.hid
                .send(HidEvent::key("ShiftLeft", false))
                .map_err(|e| format!("{e:#}"))?;
            conn.hid
                .send(HidEvent::key("ShiftRight", false))
                .map_err(|e| format!("{e:#}"))?;
            conn.pressed_keys.insert(mapping.code.clone());
            conn.hid
                .send(HidEvent::key(mapping.code.clone(), true))
                .map_err(|e| format!("{e:#}"))?;
        }
        _ => {
            conn.pressed_keys.insert(mapping.code.clone());
            conn.hid
                .send(HidEvent::key(mapping.code, true))
                .map_err(|e| format!("{e:#}"))?;
        }
    }

    Ok(())
}

#[tauri::command]
async fn release_all_keys(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.conn.lock().await;
    let Some(conn) = guard.as_mut() else {
        return Ok(());
    };
    let keys: Vec<String> = conn.pressed_keys.drain().collect();
    for code in keys {
        let _ = conn.hid.send(HidEvent::key(code, false));
    }
    for m in [
        "ShiftLeft",
        "ShiftRight",
        "ControlLeft",
        "ControlRight",
        "AltLeft",
        "AltRight",
        "MetaLeft",
        "MetaRight",
    ] {
        let _ = conn.hid.send(HidEvent::key(m, false));
    }
    Ok(())
}

#[tauri::command]
async fn send_mouse_move(
    state: State<'_, AppState>,
    norm_x: f64,
    norm_y: f64,
) -> Result<(), String> {
    let guard = state.conn.lock().await;
    if let Some(conn) = guard.as_ref() {
        conn.hid
            .send(HidEvent::mouse_move_normalized(norm_x, norm_y))
            .map_err(|e| format!("{e:#}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn send_mouse_relative(
    state: State<'_, AppState>,
    dx: i8,
    dy: i8,
) -> Result<(), String> {
    let guard = state.conn.lock().await;
    if let Some(conn) = guard.as_ref() {
        conn.hid
            .send(HidEvent::mouse_relative(dx, dy))
            .map_err(|e| format!("{e:#}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn send_mouse_button(
    state: State<'_, AppState>,
    button: MouseButton,
    pressed: bool,
) -> Result<(), String> {
    let guard = state.conn.lock().await;
    if let Some(conn) = guard.as_ref() {
        conn.hid
            .send(HidEvent::mouse_button(button, pressed))
            .map_err(|e| format!("{e:#}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn send_mouse_wheel(
    state: State<'_, AppState>,
    dx: i32,
    dy: i32,
) -> Result<(), String> {
    let guard = state.conn.lock().await;
    if let Some(conn) = guard.as_ref() {
        conn.hid
            .send(HidEvent::mouse_wheel(dx, dy))
            .map_err(|e| format!("{e:#}"))?;
    }
    Ok(())
}

#[tauri::command]
async fn send_shortcut(state: State<'_, AppState>, codes: Vec<String>) -> Result<(), String> {
    if codes.is_empty() {
        return Ok(());
    }
    {
        let guard = state.conn.lock().await;
        let Some(conn) = guard.as_ref() else {
            return Err("Not connected to PiKVM".to_string());
        };
        for code in &codes {
            conn.hid
                .send(HidEvent::key(code.clone(), true))
                .map_err(|e| format!("{e:#}"))?;
        }
    }
    tokio::time::sleep(Duration::from_millis(60)).await;
    {
        let guard = state.conn.lock().await;
        if let Some(conn) = guard.as_ref() {
            for code in codes.iter().rev() {
                let _ = conn.hid.send(HidEvent::key(code.clone(), false));
            }
        }
    }
    Ok(())
}

#[tauri::command]
async fn paste_text(
    state: State<'_, AppState>,
    text: String,
    target_layout: String,
) -> Result<usize, String> {
    let target_l = KeyboardLayout::from_str_lossy(&target_layout, KeyboardLayout::Jis);
    let km = resolve_keymap(target_l, target_l);
    let strokes: Vec<_> = text.chars().filter_map(|c| km.char_to_stroke(c)).collect();
    let count = strokes.len();

    for stroke in strokes {
        {
            let guard = state.conn.lock().await;
            let Some(conn) = guard.as_ref() else {
                return Err("Disconnected during paste".to_string());
            };
            if stroke.shift {
                conn.hid
                    .send(HidEvent::key("ShiftLeft", true))
                    .map_err(|e| format!("{e:#}"))?;
            }
            conn.hid
                .send(HidEvent::key(stroke.code, true))
                .map_err(|e| format!("{e:#}"))?;
        }
        tokio::time::sleep(Duration::from_millis(12)).await;
        {
            let guard = state.conn.lock().await;
            if let Some(conn) = guard.as_ref() {
                let _ = conn.hid.send(HidEvent::key(stroke.code, false));
                if stroke.shift {
                    let _ = conn.hid.send(HidEvent::key("ShiftLeft", false));
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(12)).await;
    }

    Ok(count)
}

#[tauri::command]
async fn janus_connect(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let (endpoint, auth_token, accept_invalid_certs) = {
        let mut guard = state.conn.lock().await;
        let Some(conn) = guard.as_mut() else {
            return Err("Not connected to PiKVM".to_string());
        };
        if let Some(prev) = conn.janus.take() {
            prev.close();
        }
        (
            conn.endpoint.clone(),
            conn.auth_token.clone(),
            conn.accept_invalid_certs,
        )
    };

    let app_clone = app.clone();
    let session = JanusSession::connect(&endpoint, &auth_token, accept_invalid_certs, move |raw| {
        let _ = app_clone.emit("janus:incoming", raw);
    })
    .await
    .map_err(|e| format!("{e:#}"))?;

    let mut guard = state.conn.lock().await;
    if let Some(conn) = guard.as_mut() {
        conn.janus = Some(session);
        Ok(())
    } else {
        session.close();
        Err("Disconnected while connecting to Janus".to_string())
    }
}

#[tauri::command]
async fn janus_send(state: State<'_, AppState>, payload: String) -> Result<(), String> {
    let guard = state.conn.lock().await;
    let Some(conn) = guard.as_ref() else {
        return Err("Not connected to PiKVM".to_string());
    };
    let Some(janus) = conn.janus.as_ref() else {
        return Err("Janus signaling session is not active".to_string());
    };
    janus.send_raw(payload).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn janus_disconnect(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.conn.lock().await;
    if let Some(conn) = guard.as_mut() {
        if let Some(j) = conn.janus.take() {
            j.close();
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            let cfg = AppConfig::load_or_default();
            if let (Some(w), Some(h)) = (cfg.window_width, cfg.window_height) {
                if let Some(window) = app.get_webview_window("main") {
                    let clamped_w = w.clamp(640, 7680);
                    let clamped_h = h.clamp(420, 4320);
                    let _ = window.set_size(Size::Logical(LogicalSize::new(
                        f64::from(clamped_w),
                        f64::from(clamped_h),
                    )));
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                if window.is_minimized().unwrap_or(false) {
                    return;
                }
                if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
                    let logical: LogicalSize<u32> = size.to_logical(scale);
                    if logical.width >= 640 && logical.height >= 420 {
                        let mut cfg = AppConfig::load_or_default();
                        cfg.window_width = Some(logical.width);
                        cfg.window_height = Some(logical.height);
                        if let Err(e) = cfg.save() {
                            tracing::warn!("Failed to save window size to config.toml: {e:#}");
                        }
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            load_config,
            save_config,
            connect_pikvm,
            disconnect_pikvm,
            send_key,
            release_all_keys,
            send_mouse_move,
            send_mouse_relative,
            send_mouse_button,
            send_mouse_wheel,
            send_shortcut,
            paste_text,
            janus_connect,
            janus_send,
            janus_disconnect,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
