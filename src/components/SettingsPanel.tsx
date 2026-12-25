import { useEffect, useRef, useState } from "react";
import type { AppConfig, JigglerState, VideoMode } from "../lib/ipc";

interface SettingsPanelProps {
  config: AppConfig;
  password: string;
  connected: boolean;
  connecting: boolean;
  saving: boolean;
  jigglerState: JigglerState | null;
  jigglerBusy: boolean;
  autoFocusPassword?: boolean;
  onChangeConfig: (patch: Partial<AppConfig>) => void;
  onChangePassword: (value: string) => void;
  onConnectToggle: () => void;
  onToggleJiggler: (active: boolean) => void;
  onSaveConfig: () => void;
  onManualPaste: (text: string) => Promise<void>;
}

export function SettingsPanel({
  config,
  password,
  connected,
  connecting,
  saving,
  jigglerState,
  jigglerBusy,
  autoFocusPassword = false,
  onChangeConfig,
  onChangePassword,
  onConnectToggle,
  onToggleJiggler,
  onSaveConfig,
  onManualPaste,
}: SettingsPanelProps) {
  const [manualText, setManualText] = useState("");
  const [pasting, setPasting] = useState(false);
  const passwordInputRef = useRef<HTMLInputElement | null>(null);
  const hasAutoFocusedRef = useRef(false);

  useEffect(() => {
    if (autoFocusPassword && !hasAutoFocusedRef.current && !connected && !connecting) {
      hasAutoFocusedRef.current = true;
      passwordInputRef.current?.focus();
    }
  }, [autoFocusPassword, connected, connecting]);

  const handleSubmitConnect = (e: React.FormEvent) => {
    e.preventDefault();
    onConnectToggle();
  };

  const handleManualPasteClick = async () => {
    if (!manualText) return;
    setPasting(true);
    try {
      await onManualPaste(manualText);
      setManualText("");
    } finally {
      setPasting(false);
    }
  };

  return (
    <aside className="settings-panel">
      <div className="settings-header">
        <h2>Settings</h2>
        <button
          type="button"
          className="btn btn-primary"
          onClick={onSaveConfig}
          disabled={saving}
        >
          {saving ? "Saving..." : "Save"}
        </button>
      </div>

      <form className="settings-section" onSubmit={handleSubmitConnect}>
        <h3>Connection</h3>

        <label className="field">
          <span>Host / URL</span>
          <input
            type="text"
            placeholder="https://pikvm.local"
            value={config.host}
            onChange={(e) => onChangeConfig({ host: e.target.value })}
            disabled={connected || connecting}
          />
        </label>

        <label className="field">
          <span>Username</span>
          <input
            type="text"
            value={config.username}
            onChange={(e) => onChangeConfig({ username: e.target.value })}
            disabled={connected || connecting}
          />
        </label>

        <label className="field">
          <span>Password (session only)</span>
          <input
            ref={passwordInputRef}
            type="password"
            placeholder="Not saved to config.toml"
            value={password}
            onChange={(e) => onChangePassword(e.target.value)}
            disabled={connected || connecting}
          />
        </label>

        <label className="checkbox-field">
          <input
            type="checkbox"
            checked={config.accept_invalid_certs}
            onChange={(e) => onChangeConfig({ accept_invalid_certs: e.target.checked })}
            disabled={connected || connecting}
          />
          <span>Accept self-signed TLS certs</span>
        </label>

        <button
          type="submit"
          className={`btn btn-full ${connected ? "btn-danger" : "btn-primary"}`}
          disabled={connecting}
        >
          {connected ? "Disconnect" : connecting ? "Connecting..." : "Connect"}
        </button>
      </form>

      <section className="settings-section">
        <h3>Video &amp; Input</h3>

        <label className="field">
          <span>Video Mode</span>
          <select
            value={config.video_mode}
            onChange={(e) => onChangeConfig({ video_mode: e.target.value as VideoMode })}
          >
            <option value="mjpeg">MJPEG (All PiKVM models)</option>
            <option value="webrtc">WebRTC H.264 (PiKVM V3+)</option>
          </select>
        </label>

        <div className="field-row">
          <label className="field">
            <span>Host Keymap</span>
            <select
              value={config.host_keymap}
              onChange={(e) => onChangeConfig({ host_keymap: e.target.value })}
            >
              <option value="us">US</option>
              <option value="jis">JIS</option>
            </select>
          </label>

          <label className="field">
            <span>Target Keymap</span>
            <select
              value={config.target_keymap}
              onChange={(e) => onChangeConfig({ target_keymap: e.target.value })}
            >
              <option value="us">US</option>
              <option value="jis">JIS</option>
            </select>
          </label>
        </div>

        <label className="checkbox-field">
          <input
            type="checkbox"
            checked={config.auto_capture_on_connect}
            onChange={(e) =>
              onChangeConfig({ auto_capture_on_connect: e.target.checked })
            }
          />
          <span>Auto-capture input on connect</span>
        </label>
      </section>

      <section className="settings-section">
        <h3>Mouse Jiggler (PiKVM)</h3>

        {!connected ? (
          <p className="hint" style={{ margin: 0 }}>
            Connect to PiKVM to sync and toggle the built-in jiggler.
          </p>
        ) : jigglerState === null ? (
          <p className="hint" style={{ margin: 0 }}>
            Syncing jiggler state from PiKVM...
          </p>
        ) : !jigglerState.enabled ? (
          <p className="hint" style={{ margin: 0 }}>
            Disabled in PiKVM configuration.
          </p>
        ) : (
          <>
            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={jigglerState.active}
                disabled={jigglerBusy}
                onChange={(e) => onToggleJiggler(e.target.checked)}
              />
              <span>Active on PiKVM</span>
            </label>
            {jigglerState.interval !== null && (
              <p className="hint" style={{ margin: 0 }}>
                Interval: {jigglerState.interval}s (configured on PiKVM)
              </p>
            )}
          </>
        )}
      </section>

      <section className="settings-section">
        <h3>Paste</h3>
        <label className="checkbox-field">
          <input
            type="checkbox"
            checked={config.paste_ime_off}
            onChange={(e) => onChangeConfig({ paste_ime_off: e.target.checked })}
          />
          <span>Turn IME OFF before paste (NonConvert / Lang2)</span>
        </label>
        <p className="hint" style={{ margin: 0, fontSize: "11px" }}>
          Tip: On Windows MS-IME, bind &quot;無変換&quot; to &quot;IME-オフ&quot; in IME key settings.
        </p>
        <textarea
          className="paste-textarea"
          rows={3}
          placeholder="Type or paste ASCII text to auto-type..."
          value={manualText}
          onChange={(e) => setManualText(e.target.value)}
          disabled={!connected || pasting}
        />
        <button
          type="button"
          className="btn btn-full"
          onClick={handleManualPasteClick}
          disabled={!connected || !manualText || pasting}
        >
          {pasting ? "Typing..." : "Type Text to Target"}
        </button>
      </section>
    </aside>
  );
}
