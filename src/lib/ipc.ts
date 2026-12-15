import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type VideoMode = "mjpeg" | "webrtc";
export type KeyboardLayout = "us" | "jis";
export type MouseButton = "left" | "right" | "middle" | "up" | "down";

export interface AppInfo {
  name: string;
  core_version: string;
}

export interface ShortcutConfig {
  label: string;
  modifiers: string[];
  key: string;
}

export interface AppConfig {
  host: string;
  username: string;
  accept_invalid_certs: boolean;
  video_mode: VideoMode;
  host_keymap: string;
  target_keymap: string;
  auto_capture_on_connect: boolean;
  paste_ime_off: boolean;
  jiggler_enabled: boolean;
  jiggler_interval_secs: number;
  window_width?: number | null;
  window_height?: number | null;
  shortcuts: ShortcutConfig[];
}

export interface ConnectResult {
  mjpeg_url: string;
  host: string;
}

export interface JigglerState {
  enabled: boolean;
  active: boolean;
  interval: number | null;
}

export const DEFAULT_CONFIG: AppConfig = {
  host: "",
  username: "admin",
  accept_invalid_certs: true,
  video_mode: "mjpeg",
  host_keymap: "us",
  target_keymap: "jis",
  auto_capture_on_connect: true,
  paste_ime_off: false,
  jiggler_enabled: false,
  jiggler_interval_secs: 60,
  shortcuts: [],
};

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauriRuntime()) {
    return { name: "pikvm-client-rs (browser preview)", core_version: "dev" };
  }
  return invoke<AppInfo>("get_app_info");
}

export async function loadConfig(): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return { ...DEFAULT_CONFIG };
  }
  return invoke<AppConfig>("load_config");
}

export async function saveConfig(config: AppConfig): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("save_config", { config });
}

export async function connectPiKvm(params: {
  host: string;
  username: string;
  password: string;
  acceptInvalidCerts: boolean;
}): Promise<ConnectResult> {
  return invoke<ConnectResult>("connect_pikvm", {
    host: params.host,
    username: params.username,
    password: params.password,
    acceptInvalidCerts: params.acceptInvalidCerts,
  });
}

export async function disconnectPiKvm(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("disconnect_pikvm");
}

export async function sendKey(params: {
  hostCode: string;
  pressed: boolean;
  hostShift: boolean;
  nonShiftMod: boolean;
  hostLayout: string;
  targetLayout: string;
}): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("send_key", {
    hostCode: params.hostCode,
    pressed: params.pressed,
    hostShift: params.hostShift,
    nonShiftMod: params.nonShiftMod,
    hostLayout: params.hostLayout,
    targetLayout: params.targetLayout,
  });
}

export async function releaseAllKeys(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("release_all_keys");
}

export async function sendMouseMove(normX: number, normY: number): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("send_mouse_move", { normX, normY });
}

export async function sendMouseRelative(dx: number, dy: number): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("send_mouse_relative", { dx, dy });
}

export async function sendMouseButton(button: MouseButton, pressed: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("send_mouse_button", { button, pressed });
}

export async function sendMouseWheel(dx: number, dy: number): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("send_mouse_wheel", { dx, dy });
}

export async function sendShortcut(codes: string[]): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("send_shortcut", { codes });
}

export async function pasteText(
  text: string,
  targetLayout: string,
  imeOff: boolean,
): Promise<number> {
  if (!isTauriRuntime()) return text.length;
  return invoke<number>("paste_text", { text, targetLayout, imeOff });
}

export async function setJiggler(active: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("set_jiggler", { active });
}

export async function listenJigglerState(
  handler: (state: JigglerState) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<JigglerState>("pikvm:jiggler_state", (event) => {
    handler(event.payload);
  });
}

export async function janusConnect(): Promise<void> {
  await invoke<void>("janus_connect");
}

export async function janusSend(payload: string): Promise<void> {
  await invoke<void>("janus_send", { payload });
}

export async function janusDisconnect(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("janus_disconnect");
}

export async function listenJanusIncoming(
  handler: (raw: string) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<string>("janus:incoming", (event) => {
    handler(event.payload);
  });
}
