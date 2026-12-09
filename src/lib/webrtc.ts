import type { UnlistenFn } from "@tauri-apps/api/event";
import { janusConnect, janusDisconnect, janusSend, listenJanusIncoming } from "./ipc";

export type WebRtcStatus = "idle" | "connecting" | "streaming" | "error";

export interface JanusWebRtcCallbacks {
  onStream: (stream: MediaStream) => void;
  onStatusChange: (status: WebRtcStatus, detail?: string) => void;
}

interface JanusRawMessage {
  janus?: string;
  transaction?: string;
  data?: { id?: number };
  jsep?: { type?: string; sdp?: string };
  error?: { code?: number; reason?: string };
}

/**
 * PiKVM V3+ Janus WebRTC client.
 *
 * Signaling is relayed through the Rust backend (`/janus/ws` with `janus-protocol`
 * and `auth_token` cookie), while media decoding runs inside the browser's native
 * `RTCPeerConnection`.
 */
export class JanusWebRtcClient {
  private pc: RTCPeerConnection | null = null;
  private unlisten: UnlistenFn | null = null;
  private keepaliveTimer: number | null = null;
  private sessionId: number | null = null;
  private handleId: number | null = null;
  private createTx = "";
  private attachTx = "";
  private closed = false;
  private readonly callbacks: JanusWebRtcCallbacks;

  constructor(callbacks: JanusWebRtcCallbacks) {
    this.callbacks = callbacks;
  }

  private nextTx(prefix: string): string {
    return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
  }

  async start(): Promise<void> {
    this.closed = false;
    this.callbacks.onStatusChange("connecting", "Connecting to Janus signaling...");

    try {
      this.unlisten = await listenJanusIncoming((raw) => {
        void this.handleIncoming(raw);
      });
      await janusConnect();

      if (this.closed) {
        await this.stop();
        return;
      }

      this.createTx = this.nextTx("create");
      await janusSend(
        JSON.stringify({
          janus: "create",
          transaction: this.createTx,
        }),
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.callbacks.onStatusChange("error", `WebRTC signaling failed: ${msg}`);
      await this.stop();
    }
  }

  async stop(): Promise<void> {
    this.closed = true;

    if (this.keepaliveTimer !== null) {
      window.clearInterval(this.keepaliveTimer);
      this.keepaliveTimer = null;
    }

    if (this.unlisten) {
      this.unlisten();
      this.unlisten = null;
    }

    if (this.pc) {
      this.pc.ontrack = null;
      this.pc.onicecandidate = null;
      this.pc.onconnectionstatechange = null;
      this.pc.close();
      this.pc = null;
    }

    this.sessionId = null;
    this.handleId = null;

    try {
      await janusDisconnect();
    } catch {
      // Ignore cleanup errors
    }
  }

  private startKeepalive(): void {
    if (this.keepaliveTimer !== null) {
      window.clearInterval(this.keepaliveTimer);
    }
    this.keepaliveTimer = window.setInterval(() => {
      if (this.closed || this.sessionId === null) return;
      void janusSend(
        JSON.stringify({
          janus: "keepalive",
          session_id: this.sessionId,
          transaction: this.nextTx("ka"),
        }),
      ).catch(() => {
        // Ignore transient keepalive errors
      });
    }, 25_000);
  }

  private async handleIncoming(raw: string): Promise<void> {
    if (this.closed) return;

    let msg: JanusRawMessage;
    try {
      msg = JSON.parse(raw) as JanusRawMessage;
    } catch {
      return;
    }

    if (msg.janus === "error") {
      const reason = msg.error?.reason ?? "Unknown Janus error";
      this.callbacks.onStatusChange("error", `Janus error: ${reason}`);
      return;
    }

    if (msg.janus === "hangup") {
      this.callbacks.onStatusChange("error", "Janus stream hung up");
      return;
    }

    if (msg.janus === "success" && msg.data?.id !== undefined) {
      if (msg.transaction === this.createTx && this.sessionId === null) {
        this.sessionId = msg.data.id;
        this.startKeepalive();
        this.attachTx = this.nextTx("attach");
        await janusSend(
          JSON.stringify({
            janus: "attach",
            plugin: "janus.plugin.ustreamer",
            session_id: this.sessionId,
            transaction: this.attachTx,
          }),
        );
        return;
      }

      if (msg.transaction === this.attachTx && this.sessionId !== null && this.handleId === null) {
        this.handleId = msg.data.id;
        await janusSend(
          JSON.stringify({
            janus: "message",
            session_id: this.sessionId,
            handle_id: this.handleId,
            transaction: this.nextTx("watch"),
            body: {
              request: "watch",
              params: {
                orientation: 0,
                video: true,
                audio: false,
              },
            },
          }),
        );
        return;
      }
    }

    if (msg.janus === "event" && msg.jsep?.type === "offer" && msg.jsep.sdp) {
      await this.handleOffer(msg.jsep.sdp);
    }
  }

  private async handleOffer(sdp: string): Promise<void> {
    if (this.closed || this.sessionId === null || this.handleId === null) return;

    try {
      const pc = new RTCPeerConnection({ iceServers: [] });
      this.pc = pc;

      pc.ontrack = (event) => {
        if (this.closed) return;
        const stream = event.streams[0] ?? new MediaStream([event.track]);
        this.callbacks.onStream(stream);
        this.callbacks.onStatusChange("streaming", "WebRTC streaming");
      };

      pc.onicecandidate = (event) => {
        if (this.closed || this.sessionId === null || this.handleId === null) return;
        const candidate = event.candidate
          ? {
              candidate: event.candidate.candidate,
              sdpMid: event.candidate.sdpMid,
              sdpMLineIndex: event.candidate.sdpMLineIndex,
            }
          : { completed: true };

        void janusSend(
          JSON.stringify({
            janus: "trickle",
            session_id: this.sessionId,
            handle_id: this.handleId,
            transaction: this.nextTx("trickle"),
            candidate,
          }),
        ).catch(() => {
          // Ignore trickle send errors during teardown
        });
      };

      pc.onconnectionstatechange = () => {
        if (this.closed) return;
        if (pc.connectionState === "failed" || pc.connectionState === "disconnected") {
          this.callbacks.onStatusChange("error", `WebRTC ${pc.connectionState}`);
        }
      };

      await pc.setRemoteDescription({ type: "offer", sdp });
      const answer = await pc.createAnswer();
      await pc.setLocalDescription(answer);

      if (!answer.sdp || this.closed) return;

      await janusSend(
        JSON.stringify({
          janus: "message",
          session_id: this.sessionId,
          handle_id: this.handleId,
          transaction: this.nextTx("start"),
          body: { request: "start" },
          jsep: {
            type: "answer",
            sdp: answer.sdp,
          },
        }),
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.callbacks.onStatusChange("error", `WebRTC negotiation failed: ${msg}`);
    }
  }
}
