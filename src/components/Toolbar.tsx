import { useEffect, useRef, useState } from "react";
import type { JigglerState, VideoMode } from "../lib/ipc";
import type { ResolvedShortcut } from "../lib/shortcuts";

interface ToolbarProps {
  connected: boolean;
  connecting: boolean;
  collapsed: boolean;
  videoMode: VideoMode;
  captureEnabled: boolean;
  jigglerState: JigglerState | null;
  jigglerBusy: boolean;
  showSettings: boolean;
  builtinShortcuts: ResolvedShortcut[];
  customShortcuts: ResolvedShortcut[];
  onToggleCollapse: () => void;
  onConnectToggle: () => void;
  onVideoModeChange: (mode: VideoMode) => void;
  onToggleCapture: () => void;
  onToggleJiggler: () => void;
  onPasteClipboard: () => void;
  onSendShortcut: (shortcut: ResolvedShortcut) => void;
  onToggleSettings: () => void;
}

export function Toolbar({
  connected,
  connecting,
  collapsed,
  videoMode,
  captureEnabled,
  jigglerState,
  jigglerBusy,
  showSettings,
  builtinShortcuts,
  customShortcuts,
  onToggleCollapse,
  onConnectToggle,
  onVideoModeChange,
  onToggleCapture,
  onToggleJiggler,
  onPasteClipboard,
  onSendShortcut,
  onToggleSettings,
}: ToolbarProps) {
  const [keysOpen, setKeysOpen] = useState(false);
  const dropdownRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!keysOpen) return;
    const handleOutsideClick = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setKeysOpen(false);
      }
    };
    window.addEventListener("mousedown", handleOutsideClick);
    return () => window.removeEventListener("mousedown", handleOutsideClick);
  }, [keysOpen]);

  if (collapsed) {
    return (
      <button
        type="button"
        className="toolbar-restore-tab"
        onClick={onToggleCollapse}
        title="Show toolbar"
      >
        ▼ PiKVM {connected ? "• Connected" : ""}
      </button>
    );
  }

  const statusClass = connected
    ? "status-connected"
    : connecting
      ? "status-connecting"
      : "status-disconnected";

  const statusText = connected
    ? "Connected"
    : connecting
      ? "Connecting..."
      : "Disconnected";

  return (
    <header className="toolbar">
      <div className="toolbar-group">
        <span className="brand">PiKVM</span>
        <span className={`status-badge ${statusClass}`}>{statusText}</span>

        <button
          type="button"
          className={`btn ${connected ? "btn-danger" : "btn-primary"}`}
          onClick={onConnectToggle}
          disabled={connecting}
        >
          {connected ? "Disconnect" : connecting ? "..." : "Connect"}
        </button>

        <select
          className="toolbar-select"
          value={videoMode}
          onChange={(e) => onVideoModeChange(e.target.value as VideoMode)}
          title="Video transport mode"
        >
          <option value="mjpeg">MJPEG</option>
          <option value="webrtc">WebRTC (V3+)</option>
        </select>

        {connected && jigglerState?.enabled && (
          <button
            type="button"
            className={`btn ${jigglerState.active ? "btn-active" : ""}`}
            onClick={onToggleJiggler}
            disabled={jigglerBusy}
            title={
              jigglerState.interval
                ? `PiKVM Mouse Jiggler (${jigglerState.interval}s interval)`
                : "Toggle PiKVM Mouse Jiggler"
            }
          >
            {jigglerState.active ? "Jiggler: ON" : "Jiggler: OFF"}
          </button>
        )}
      </div>

      <div className="toolbar-group">
        <button
          type="button"
          className={`btn ${captureEnabled && connected ? "btn-active" : ""}`}
          onClick={onToggleCapture}
          disabled={!connected}
          title="Toggle keyboard & mouse capture"
        >
          {captureEnabled ? "Capture: ON" : "Capture: OFF"}
        </button>

        <button
          type="button"
          className="btn"
          onClick={onPasteClipboard}
          disabled={!connected}
          title="Auto-type host clipboard text to target"
        >
          Paste
        </button>

        <div className="dropdown" ref={dropdownRef}>
          <button
            type="button"
            className={`btn ${keysOpen ? "btn-active" : ""}`}
            onClick={() => setKeysOpen((prev) => !prev)}
            disabled={!connected}
            title="Send special key combination"
          >
            Keys ▾
          </button>

          {keysOpen && (
            <div className="dropdown-menu">
              {builtinShortcuts.map((sc) => (
                <button
                  key={sc.id}
                  type="button"
                  className="dropdown-item"
                  onClick={() => {
                    setKeysOpen(false);
                    onSendShortcut(sc);
                  }}
                >
                  {sc.label}
                </button>
              ))}

              {customShortcuts.length > 0 && (
                <>
                  <div className="dropdown-divider" />
                  {customShortcuts.map((sc) => (
                    <button
                      key={sc.id}
                      type="button"
                      className="dropdown-item"
                      onClick={() => {
                        setKeysOpen(false);
                        onSendShortcut(sc);
                      }}
                    >
                      {sc.label}
                    </button>
                  ))}
                </>
              )}
            </div>
          )}
        </div>

        <button
          type="button"
          className={`btn ${showSettings ? "btn-active" : ""}`}
          onClick={onToggleSettings}
          title="Toggle Settings panel"
        >
          ⚙ Settings
        </button>

        <button
          type="button"
          className="btn btn-icon"
          onClick={onToggleCollapse}
          title="Collapse toolbar"
        >
          ▲
        </button>
      </div>
    </header>
  );
}
