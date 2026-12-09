import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { SettingsPanel } from "./components/SettingsPanel";
import { Toolbar } from "./components/Toolbar";
import { VideoViewport } from "./components/VideoViewport";
import {
  connectPiKvm,
  DEFAULT_CONFIG,
  disconnectPiKvm,
  getAppInfo,
  loadConfig,
  pasteText,
  releaseAllKeys,
  saveConfig,
  sendMouseRelative,
  sendShortcut,
  type AppConfig,
  type AppInfo,
  type VideoMode,
} from "./lib/ipc";
import {
  BUILTIN_SHORTCUTS,
  resolveCustomShortcuts,
  type ResolvedShortcut,
} from "./lib/shortcuts";
import { JanusWebRtcClient, type WebRtcStatus } from "./lib/webrtc";

interface ToastMessage {
  id: number;
  kind: "info" | "error";
  text: string;
}

export default function App() {
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [password, setPassword] = useState("");
  const [connected, setConnected] = useState(false);
  const [connecting, setConnecting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [mjpegUrl, setMjpegUrl] = useState<string | null>(null);
  const [captureEnabled, setCaptureEnabled] = useState(false);
  const [showSettings, setShowSettings] = useState(true);
  const [configLoaded, setConfigLoaded] = useState(false);
  const [toolbarCollapsed, setToolbarCollapsed] = useState(false);

  const [webrtcStream, setWebrtcStream] = useState<MediaStream | null>(null);
  const [webrtcStatus, setWebrtcStatus] = useState<WebRtcStatus>("idle");
  const [webrtcDetail, setWebrtcDetail] = useState<string | null>(null);

  const [toast, setToast] = useState<ToastMessage | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const lastActivityRef = useRef<number>(Date.now());
  const jigglerDirRef = useRef<1 | -1>(1);
  const webrtcClientRef = useRef<JanusWebRtcClient | null>(null);

  const showToast = useCallback((text: string, kind: "info" | "error" = "info") => {
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    setToast({ id: Date.now(), kind, text });
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
      toastTimerRef.current = null;
    }, 3800);
  }, []);

  const markUserActivity = useCallback(() => {
    lastActivityRef.current = Date.now();
  }, []);

  // Load app metadata and config.toml on startup
  useEffect(() => {
    void getAppInfo().then(setAppInfo).catch(() => {});
    void loadConfig()
      .then((loaded) => {
        setConfig(loaded);
        setConfigLoaded(true);
      })
      .catch(() => {
        setConfigLoaded(true);
      });
  }, []);

  // Manage Janus WebRTC lifecycle when connected & mode === "webrtc"
  useEffect(() => {
    if (!connected || config.video_mode !== "webrtc") {
      if (webrtcClientRef.current) {
        const prev = webrtcClientRef.current;
        webrtcClientRef.current = null;
        void prev.stop();
      }
      setWebrtcStream(null);
      setWebrtcStatus("idle");
      setWebrtcDetail(null);
      return;
    }

    const client = new JanusWebRtcClient({
      onStream: (stream) => setWebrtcStream(stream),
      onStatusChange: (status, detail) => {
        setWebrtcStatus(status);
        setWebrtcDetail(detail ?? null);
      },
    });
    webrtcClientRef.current = client;
    void client.start();

    return () => {
      if (webrtcClientRef.current === client) {
        webrtcClientRef.current = null;
      }
      void client.stop();
      setWebrtcStream(null);
    };
  }, [connected, config.video_mode]);

  // Release all held keys on window blur / tab hidden
  useEffect(() => {
    if (!connected) return;

    const release = () => {
      void releaseAllKeys().catch(() => {});
    };

    const onVisibilityChange = () => {
      if (document.hidden) release();
    };

    window.addEventListener("blur", release);
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      window.removeEventListener("blur", release);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [connected]);

  // Mouse jiggler idle timer
  useEffect(() => {
    if (!connected || !config.jiggler_enabled) return;

    const intervalMs = Math.max(10, config.jiggler_interval_secs) * 1000;
    const timer = window.setInterval(() => {
      const idleMs = Date.now() - lastActivityRef.current;
      if (idleMs < intervalMs) return;

      const dx = jigglerDirRef.current;
      jigglerDirRef.current = dx === 1 ? -1 : 1;
      lastActivityRef.current = Date.now();
      void sendMouseRelative(dx, 0).catch(() => {});
    }, 5000);

    return () => window.clearInterval(timer);
  }, [connected, config.jiggler_enabled, config.jiggler_interval_secs]);

  const customShortcuts = useMemo(
    () => resolveCustomShortcuts(config.shortcuts),
    [config.shortcuts],
  );

  const handleChangeConfig = useCallback((patch: Partial<AppConfig>) => {
    setConfig((prev) => ({ ...prev, ...patch }));
  }, []);

  const handleSaveConfig = useCallback(async () => {
    setSaving(true);
    try {
      await saveConfig(config);
      showToast("Configuration saved to config.toml");
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast(`Failed to save config: ${msg}`, "error");
    } finally {
      setSaving(false);
    }
  }, [config, showToast]);

  const handleConnectToggle = useCallback(async () => {
    if (connected) {
      try {
        if (webrtcClientRef.current) {
          const prev = webrtcClientRef.current;
          webrtcClientRef.current = null;
          await prev.stop();
        }
        await disconnectPiKvm();
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        showToast(`Disconnect error: ${msg}`, "error");
      } finally {
        setConnected(false);
        setCaptureEnabled(false);
        setMjpegUrl(null);
        setWebrtcStream(null);
        setWebrtcStatus("idle");
        setWebrtcDetail(null);
        showToast("Disconnected from PiKVM");
      }
      return;
    }

    const host = config.host.trim();
    if (!host) {
      setShowSettings(true);
      showToast("Please enter a PiKVM host URL in Settings", "error");
      return;
    }

    setConnecting(true);
    try {
      const res = await connectPiKvm({
        host,
        username: config.username.trim() || "admin",
        password,
        acceptInvalidCerts: config.accept_invalid_certs,
      });
      setMjpegUrl(res.mjpeg_url);
      setConnected(true);
      setCaptureEnabled(config.auto_capture_on_connect);
      setShowSettings(false);
      lastActivityRef.current = Date.now();
      showToast(`Connected to ${res.host}`);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast(`Connection failed: ${msg}`, "error");
    } finally {
      setConnecting(false);
    }
  }, [connected, config, password, showToast]);

  const handleToggleCapture = useCallback(() => {
    setCaptureEnabled((prev) => {
      const next = !prev;
      if (!next) {
        void releaseAllKeys().catch(() => {});
      }
      return next;
    });
  }, []);

  const handleVideoModeChange = useCallback((mode: VideoMode) => {
    setConfig((prev) => ({ ...prev, video_mode: mode }));
  }, []);

  const handleSendShortcut = useCallback(
    async (shortcut: ResolvedShortcut) => {
      try {
        markUserActivity();
        await sendShortcut(shortcut.codes);
        showToast(`Sent: ${shortcut.label}`);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        showToast(`Shortcut failed: ${msg}`, "error");
      }
    },
    [markUserActivity, showToast],
  );

  const handleManualPaste = useCallback(
    async (text: string) => {
      try {
        markUserActivity();
        const count = await pasteText(text, config.target_keymap);
        showToast(`Typed ${count} characters`);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        showToast(`Paste failed: ${msg}`, "error");
      }
    },
    [config.target_keymap, markUserActivity, showToast],
  );

  const handlePasteClipboard = useCallback(async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (!text) {
        showToast("Clipboard is empty", "error");
        return;
      }
      await handleManualPaste(text);
    } catch {
      setShowSettings(true);
      showToast("Clipboard access blocked — use Manual Paste in Settings", "error");
    }
  }, [handleManualPaste, showToast]);

  return (
    <div className="app-root">
      <Toolbar
        connected={connected}
        connecting={connecting}
        collapsed={toolbarCollapsed}
        videoMode={config.video_mode}
        captureEnabled={captureEnabled}
        jigglerEnabled={config.jiggler_enabled}
        showSettings={showSettings}
        builtinShortcuts={BUILTIN_SHORTCUTS}
        customShortcuts={customShortcuts}
        onToggleCollapse={() => setToolbarCollapsed((prev) => !prev)}
        onConnectToggle={() => void handleConnectToggle()}
        onVideoModeChange={handleVideoModeChange}
        onToggleCapture={handleToggleCapture}
        onPasteClipboard={() => void handlePasteClipboard()}
        onSendShortcut={(sc) => void handleSendShortcut(sc)}
        onToggleSettings={() => setShowSettings((prev) => !prev)}
      />

      <div className="workspace">
        <VideoViewport
          connected={connected}
          connecting={connecting}
          videoMode={config.video_mode}
          mjpegUrl={mjpegUrl}
          webrtcStream={webrtcStream}
          webrtcStatus={webrtcStatus}
          webrtcDetail={webrtcDetail}
          captureEnabled={captureEnabled}
          hostKeymap={config.host_keymap}
          targetKeymap={config.target_keymap}
          appInfo={appInfo}
          onUserActivity={markUserActivity}
          onFallbackToMjpeg={() => handleVideoModeChange("mjpeg")}
          onOpenSettings={() => setShowSettings(true)}
        />

        {showSettings && (
          <SettingsPanel
            config={config}
            password={password}
            connected={connected}
            connecting={connecting}
            saving={saving}
            autoFocusPassword={configLoaded && Boolean(config.host.trim())}
            onChangeConfig={handleChangeConfig}
            onChangePassword={setPassword}
            onConnectToggle={() => void handleConnectToggle()}
            onSaveConfig={() => void handleSaveConfig()}
            onManualPaste={handleManualPaste}
          />
        )}
      </div>

      {toast && (
        <div
          key={toast.id}
          className={`toast ${toast.kind === "error" ? "toast-error" : "toast-info"}`}
          role="status"
        >
          {toast.text}
        </div>
      )}
    </div>
  );
}
