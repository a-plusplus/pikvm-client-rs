import { useCallback, useEffect, useRef, useState } from "react";
import {
  sendKey,
  sendMouseButton,
  sendMouseMove,
  sendMouseWheel,
  type AppInfo,
  type MouseButton,
  type VideoMode,
} from "../lib/ipc";
import type { WebRtcStatus } from "../lib/webrtc";

interface VideoViewportProps {
  connected: boolean;
  connecting: boolean;
  videoMode: VideoMode;
  mjpegUrl: string | null;
  webrtcStream: MediaStream | null;
  webrtcStatus: WebRtcStatus;
  webrtcDetail: string | null;
  captureEnabled: boolean;
  hostKeymap: string;
  targetKeymap: string;
  appInfo: AppInfo | null;
  onUserActivity: () => void;
  onFallbackToMjpeg: () => void;
  onOpenSettings: () => void;
}

function mapDomMouseButton(button: number): MouseButton | null {
  switch (button) {
    case 0:
      return "left";
    case 1:
      return "middle";
    case 2:
      return "right";
    case 3:
      return "down";
    case 4:
      return "up";
    default:
      return null;
  }
}

function isEditableElement(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    target.isContentEditable
  );
}

/**
 * Compute normalized [0.0, 1.0] coordinates inside the actual rendered video frame,
 * excluding any `object-fit: contain` letterbox / pillarbox bars.
 */
function computeNormalizedCoords(
  clientX: number,
  clientY: number,
  mediaEl: HTMLImageElement | HTMLVideoElement,
): { x: number; y: number } | null {
  const rect = mediaEl.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return null;

  const naturalW =
    mediaEl instanceof HTMLVideoElement ? mediaEl.videoWidth : mediaEl.naturalWidth;
  const naturalH =
    mediaEl instanceof HTMLVideoElement ? mediaEl.videoHeight : mediaEl.naturalHeight;

  let renderW = rect.width;
  let renderH = rect.height;
  let offsetX = 0;
  let offsetY = 0;

  if (naturalW > 0 && naturalH > 0) {
    const mediaAspect = naturalW / naturalH;
    const boxAspect = rect.width / rect.height;
    if (boxAspect > mediaAspect) {
      // Pillarbox (bars on left/right)
      renderH = rect.height;
      renderW = rect.height * mediaAspect;
      offsetX = (rect.width - renderW) / 2;
    } else {
      // Letterbox (bars on top/bottom)
      renderW = rect.width;
      renderH = rect.width / mediaAspect;
      offsetY = (rect.height - renderH) / 2;
    }
  }

  const relX = (clientX - rect.left - offsetX) / renderW;
  const relY = (clientY - rect.top - offsetY) / renderH;

  return {
    x: Math.min(1, Math.max(0, relX)),
    y: Math.min(1, Math.max(0, relY)),
  };
}

export function VideoViewport({
  connected,
  connecting,
  videoMode,
  mjpegUrl,
  webrtcStream,
  webrtcStatus,
  webrtcDetail,
  captureEnabled,
  hostKeymap,
  targetKeymap,
  appInfo,
  onUserActivity,
  onFallbackToMjpeg,
  onOpenSettings,
}: VideoViewportProps) {
  const imgRef = useRef<HTMLImageElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const lastMoveSentRef = useRef<number>(0);
  const [mjpegRetry, setMjpegRetry] = useState(0);
  const [mjpegState, setMjpegState] = useState<"loading" | "ready" | "error">("loading");
  const retryTimerRef = useRef<number | null>(null);

  // Reset MJPEG retry state whenever a new connection/URL starts
  useEffect(() => {
    if (retryTimerRef.current !== null) {
      window.clearTimeout(retryTimerRef.current);
      retryTimerRef.current = null;
    }
    setMjpegRetry(0);
    setMjpegState("loading");
  }, [mjpegUrl, connected, videoMode]);

  useEffect(() => {
    return () => {
      if (retryTimerRef.current !== null) {
        window.clearTimeout(retryTimerRef.current);
      }
    };
  }, []);

  const handleMjpegLoad = useCallback(() => {
    setMjpegState("ready");
  }, []);

  const handleMjpegError = useCallback(() => {
    if (!connected || videoMode !== "mjpeg") return;
    if (mjpegRetry < 5) {
      setMjpegState("loading");
      if (retryTimerRef.current !== null) {
        window.clearTimeout(retryTimerRef.current);
      }
      retryTimerRef.current = window.setTimeout(() => {
        retryTimerRef.current = null;
        setMjpegRetry((n) => n + 1);
      }, 800);
    } else {
      setMjpegState("error");
    }
  }, [connected, videoMode, mjpegRetry]);

  const handleManualReloadMjpeg = useCallback(() => {
    setMjpegState("loading");
    setMjpegRetry((n) => n + 1);
  }, []);

  const effectiveMjpegSrc =
    mjpegUrl && mjpegRetry > 0 ? `${mjpegUrl}&retry=${mjpegRetry}` : mjpegUrl;

  // Attach MediaStream to <video> when in WebRTC mode
  useEffect(() => {
    const video = videoRef.current;
    if (!video) return;
    if (videoMode === "webrtc" && webrtcStream) {
      video.srcObject = webrtcStream;
      void video.play().catch(() => {
        // Autoplay may be deferred until user interaction
      });
    } else {
      video.srcObject = null;
    }
  }, [videoMode, webrtcStream]);

  // Global keyboard capture while connected and capture is active
  useEffect(() => {
    if (!connected || !captureEnabled) return;

    const handleKey = (e: KeyboardEvent, pressed: boolean) => {
      if (isEditableElement(e.target)) return;
      if (!e.code) return;

      e.preventDefault();
      e.stopPropagation();
      // USB HID keeps key state on the target until keyup; ignore browser auto-repeat
      if (pressed && e.repeat) return;
      onUserActivity();

      const nonShiftMod = e.ctrlKey || e.altKey || e.metaKey;
      void sendKey({
        hostCode: e.code,
        pressed,
        hostShift: e.shiftKey,
        nonShiftMod,
        hostLayout: hostKeymap,
        targetLayout: targetKeymap,
      }).catch(() => {
        // Ignore transient HID send errors
      });
    };

    const onKeyDown = (e: KeyboardEvent) => handleKey(e, true);
    const onKeyUp = (e: KeyboardEvent) => handleKey(e, false);

    window.addEventListener("keydown", onKeyDown, { capture: true });
    window.addEventListener("keyup", onKeyUp, { capture: true });

    return () => {
      window.removeEventListener("keydown", onKeyDown, { capture: true });
      window.removeEventListener("keyup", onKeyUp, { capture: true });
    };
  }, [connected, captureEnabled, hostKeymap, targetKeymap, onUserActivity]);

  const getActiveMediaEl = useCallback((): HTMLImageElement | HTMLVideoElement | null => {
    return videoMode === "webrtc" ? videoRef.current : imgRef.current;
  }, [videoMode]);

  const handlePointerMove = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (!connected || !captureEnabled) return;
      const now = performance.now();
      if (now - lastMoveSentRef.current < 12) return;
      lastMoveSentRef.current = now;

      const mediaEl = getActiveMediaEl();
      if (!mediaEl) return;
      const coords = computeNormalizedCoords(e.clientX, e.clientY, mediaEl);
      if (!coords) return;

      onUserActivity();
      void sendMouseMove(coords.x, coords.y).catch(() => {});
    },
    [connected, captureEnabled, getActiveMediaEl, onUserActivity],
  );

  const handlePointerDown = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (!connected || !captureEnabled) return;
      const btn = mapDomMouseButton(e.button);
      if (!btn) return;
      e.preventDefault();

      // Blur any focused button/input so subsequent keystrokes go straight to the target
      if (document.activeElement instanceof HTMLElement) {
        document.activeElement.blur();
      }

      const mediaEl = getActiveMediaEl();
      if (mediaEl) {
        const coords = computeNormalizedCoords(e.clientX, e.clientY, mediaEl);
        if (coords) {
          void sendMouseMove(coords.x, coords.y).catch(() => {});
        }
      }

      onUserActivity();
      void sendMouseButton(btn, true).catch(() => {});
    },
    [connected, captureEnabled, getActiveMediaEl, onUserActivity],
  );

  const handlePointerUp = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (!connected || !captureEnabled) return;
      const btn = mapDomMouseButton(e.button);
      if (!btn) return;
      e.preventDefault();
      onUserActivity();
      void sendMouseButton(btn, false).catch(() => {});
    },
    [connected, captureEnabled, onUserActivity],
  );

  const handleWheel = useCallback(
    (e: React.WheelEvent<HTMLDivElement>) => {
      if (!connected || !captureEnabled) return;
      e.preventDefault();
      onUserActivity();

      // PiKVM wheel: positive y scrolls up, negative y scrolls down
      const dx = e.deltaX === 0 ? 0 : e.deltaX > 0 ? -1 : 1;
      const dy = e.deltaY === 0 ? 0 : e.deltaY > 0 ? -1 : 1;
      if (dx !== 0 || dy !== 0) {
        void sendMouseWheel(dx, dy).catch(() => {});
      }
    },
    [connected, captureEnabled, onUserActivity],
  );

  const handleContextMenu = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      if (connected && captureEnabled) {
        e.preventDefault();
      }
    },
    [connected, captureEnabled],
  );

  if (!connected) {
    return (
      <main className="viewport">
        <div className="placeholder">
          <h1>pikvm-client-rs</h1>
          <p className="placeholder-sub">
            {appInfo
              ? `${appInfo.name} — core v${appInfo.core_version}`
              : "Loading backend..."}
          </p>
          <p className="hint">
            {connecting
              ? "Connecting to PiKVM..."
              : "Configure your PiKVM host and credentials in Settings, then click Connect."}
          </p>
          {!connecting && (
            <button type="button" className="btn btn-primary" onClick={onOpenSettings}>
              Open Settings
            </button>
          )}
        </div>
      </main>
    );
  }

  return (
    <main
      className={`viewport ${captureEnabled ? "viewport-capturing" : ""}`}
      onPointerMove={handlePointerMove}
      onPointerDown={handlePointerDown}
      onPointerUp={handlePointerUp}
      onWheel={handleWheel}
      onContextMenu={handleContextMenu}
    >
      {videoMode === "mjpeg" && effectiveMjpegSrc && (
        <>
          <img
            ref={imgRef}
            className="video-media"
            style={mjpegState === "error" ? { visibility: "hidden" } : undefined}
            src={effectiveMjpegSrc}
            alt="PiKVM MJPEG Stream"
            draggable={false}
            onLoad={handleMjpegLoad}
            onError={handleMjpegError}
          />
          {mjpegState === "error" && (
            <div className="viewport-overlay">
              <p className="overlay-title">MJPEG Stream Unavailable</p>
              <p className="hint">
                The PiKVM video streamer did not respond in time.
              </p>
              <button
                type="button"
                className="btn btn-primary"
                onClick={handleManualReloadMjpeg}
              >
                Reload Stream
              </button>
            </div>
          )}
        </>
      )}

      {videoMode === "webrtc" && (
        <>
          <video
            ref={videoRef}
            className="video-media"
            autoPlay
            playsInline
            muted
          />
          {webrtcStatus !== "streaming" && (
            <div className="viewport-overlay">
              <p className="overlay-title">
                {webrtcStatus === "error" ? "WebRTC Unavailable" : "Starting WebRTC..."}
              </p>
              {webrtcDetail && <p className="hint">{webrtcDetail}</p>}
              <button
                type="button"
                className="btn btn-primary"
                onClick={onFallbackToMjpeg}
              >
                Switch to MJPEG
              </button>
            </div>
          )}
        </>
      )}
    </main>
  );
}
