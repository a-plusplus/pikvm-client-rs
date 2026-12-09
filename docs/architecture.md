# Architecture Overview

`pikvm-client-rs` のモジュール構成、通信設計、HID 入力仕様、および今後の改修ポイントをまとめた後続開発向けドキュメントです。

## 1. モジュール責務分担

```text
pikvm-client-rs/
├── crates/pikvm-core/    # UI 非依存の純 Rust コア（単体テスト対象）
│   └── src/
│       ├── config.rs     # AppConfig / config.toml 永続化（パスワード非保存）
│       ├── client.rs     # PiKVM 認証・HID WS・MJPEG プロキシ・Janus WS
│       ├── keymap/       # W3C KeyboardEvent.code ベースの US <-> JIS 双方向変換
│       └── protocol/     # PiKVM /api/ws HID JSON・Janus シグナリングビルダー/パーサ
├── src-tauri/            # Tauri v2 バックエンド
│   └── src/lib.rs        # AppState、IPC コマンド、ウィンドウサイズ復元/保存
└── src/                  # React 19 + TypeScript + Vite 6 フロントエンド
    ├── lib/              # IPC ラッパー、ショートカット解決、Janus WebRTC クライアント
    └── components/       # Toolbar / SettingsPanel / VideoViewport
```

## 2. 通信・映像アーキテクチャ

- **TLS (`rustls`)**: `reqwest` / `tokio-tungstenite` ともに `rustls`（`ring` プロバイダ）を採用し、Windows 単体 `.exe` 配布時に外部 OpenSSL DLL を不要としています。
- **認証**: `POST /api/auth/login` で取得した `auth_token` Cookie を Rust 側メモリのみで保持し、後続の `/api/ws`・`/streamer/stream`・`/janus/ws` に付与します。パスワードは `config.toml` に保存しません。
- **MJPEG ループバックプロキシ (`MjpegProxy`)**:
  - WebView の `<img>` が PiKVM の Cookie 認証・自己署名証明書でブロックされる問題を回避するため、Rust 側が `127.0.0.1:<random>/stream?token=<32hex>` を立てて上流 `/streamer/stream` をそのままストリーム中継します。
  - PiKVM は `/api/ws` 接続をトリガーに `ustreamer` をオンデマンド起動するため、初回リクエスト時に一時的な `502` / `503` / `504` が返ることがあります。`MjpegProxy` 側で最大 10 回（300ms 間隔）リトライし、さらにフロントエンド `<img>` の `onError` でも自動リロードを行います。
- **WebRTC H.264 (PiKVM V3+)**:
  - Rust の `JanusSession` が `/janus/ws`（`Sec-WebSocket-Protocol: janus-protocol`）を中継し、Tauri イベント `janus:incoming` / コマンド `janus_send` 経由でフロントエンドの `RTCPeerConnection`（`create` → `attach(janus.plugin.ustreamer)` → `watch` → `start` → `trickle` → `keepalive`）と連携します。

## 3. HID 入力・UX 設計の要点

- **絶対マウス座標マッピング**: `object-fit: contain` の余白（レターボックス／ピラーボックス）を除外した実映像矩形に対して `[0.0, 1.0]` を算出し、PiKVM 仕様の符号付き 16-bit 座標（`-32768..=32767`、`0.5 -> 0`）へ正規化して送信します。
- **キーリピート抑止**: USB HID では `state: true` を 1 回送ればターゲット OS 側で押下状態が維持されるため、フロントエンドでは `keydown` の `e.repeat === true` を無視します（Shift 長押し時の Windows 固定キー誤発動防止）。
- **フォーカス喪失時の安全解放**: ウィンドウ `blur` / `visibilitychange`・キャプチャ解除・切断時に `release_all_keys` を送信し、修飾キーの押しっぱなしを防ぎます。
- **ウィンドウサイズ永続化**: 高 DPI 環境でのズレを防ぐため、物理ピクセルではなく論理サイズ（`LogicalSize`）を `config.toml` の `window_width` / `window_height` に保存・復元します。

## 4. 今後の改修ロードマップ

1. **HTTPS 自己署名証明書の検証・改善**: `accept_invalid_certs = true` 環境での実機 `https://` 接続確認と必要に応じた補正。
2. **PiKVM 本体 Jiggler API 連携**: クライアント独自ジグラーから PiKVM 本体 API（`POST /api/hid/set_params?jiggler=...` ＋ `/api/ws` の `hid_state` 同期）への切替。
3. **ペースト時の IME ローマ字入力対策**: 自動打鍵前に冪等な IME OFF キー（`Lang2` 等）を送出するオプションの追加と、`Keys ▾` への IME 切替キー追加（PiKVM `/api/ws` の `Lang2` 受理可否を実機検証）。
4. **PiKVM V3+ 実機での WebRTC 検証**: Janus シグナリングと `RTCPeerConnection` の実機疎通確認。
