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
- **HID 低遅延送出**: WebSocket (`HidSession` / `JanusSession`) で `TCP_NODELAY`（`disable_nagle = true`）を有効化し、`MjpegProxy` ソケットにも `set_nodelay(true)` を適用しています。さらに `AppState` から HID 送信ハンドル（`HidSender`）を分離し、`feed` + バッチ `flush` で送信遅延とロック競合を最小化しています。
- **キーリピート抑止**: USB HID では `state: true` を 1 回送ればターゲット OS 側で押下状態が維持されるため、フロントエンドでは `keydown` の `e.repeat === true` を無視します（Shift 長押し時の Windows 固定キー誤発動防止）。
- **フォーカス喪失時の安全解放**: ウィンドウ `blur` / `visibilitychange`・キャプチャ解除・切断時に `release_all_keys` を送信し、修飾キーの押しっぱなしを防ぎます。
- **PiKVM 本体 Jiggler 同期**: `/api/ws` の `hid` イベントに含まれる `jiggler` 状態（`enabled` / `active` / `interval`）をリアルタイム受信して UI に反映し、`POST /api/hid/set_params?jiggler=true|false` で PiKVM 本体のジグラーを直接制御します。
- **ペースト時 IME OFF オプション**: `paste_ime_off = true`（オプトイン、デフォルト `false`）で打鍵前に `NonConvert` / `Lang2` を送出します。Windows 11 標準 MS-IME では `無変換` に既定で `IME-オフ` が割り当たっていないためオプトインとし、`Keys ▾` に `IME Toggle (半角/全角)` / `IME OFF (無変換)` / `IME OFF (英数)` を備えています。
- **ウィンドウサイズ永続化**: 高 DPI 環境でのズレを防ぐため、物理ピクセルではなく論理サイズ（`LogicalSize`）を `config.toml` の `window_width` / `window_height` に保存・復元します。

## 4. 今後の改修ロードマップ

1. **PiKVM V3+ 実機での WebRTC 検証**: Janus シグナリングと `RTCPeerConnection` の実機疎通確認。
