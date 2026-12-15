# pikvm-client-rs

PiKVM 向けの軽量デスクトップクライアント（Tauri v2 + React + TypeScript + Rust）。
[nanokvm-usb-rs](https://github.com/a-plusplus/nanokvm-usb-rs) のシンプルで実用的な UI・ユーティリティ設計を踏襲し、ブラウザを開かずに PiKVM の映像表示とキーボード・マウス操作を行えます。

## 主な機能

- **映像ストリーム切替**
  - **MJPEG** (`/streamer/stream`, デフォルト): 全 PiKVM モデル（V2 / V3 / V4 / DIY）対応。Rust 側のローカルループバックプロキシ（ランダムトークン認証付き）経由で低オーバーヘッド描画。初回接続時の `ustreamer` 起動待ち（`502`/`503`/`504`）を自動リトライで吸収。
  - **WebRTC H.264** (`/janus/ws`, PiKVM V3+): Rust バックエンドが Janus シグナリングを中継し、WebView ネイティブの `RTCPeerConnection` でデコード。
- **HID 入力（キーボード・マウス）**
  - PiKVM `/api/ws` 経由の非同期キー・マウス送出。
  - 映像のアスペクト比余白（レターボックス／ピラーボックス）を除外した正確な絶対マウス座標マッピング。
  - ウィンドウのフォーカス喪失時・キャプチャ解除時に自動で全キーを解放（押しっぱなし防止）。
- **US ↔ JIS 双方向キーマップ変換**
  - `Host Keymap` × `Target Keymap` の組み合わせ（`us` / `jis`）に応じて記号・Shift 状態を自動変換。
- **実用ユーティリティ**
  - **1段収納可能ツールバー & 右側 `⚙ Settings` パネル**
  - **クリップボード自動打鍵ペースト (`Paste`)** ＋ Settings 内 **Manual Paste**
  - **マウスジグラー**: PiKVM 本体 API（`/api/hid/set_params`・`/api/ws`）とリアルタイム状態同期し、ツールバー／Settings から ON/OFF 切替可能
  - **ショートカット送信 (`Keys ▾`)**: `Ctrl+Alt+Del` / `Alt+Tab` / `Win` / `PrintScreen` / `IME Toggle (半角/全角)` / `IME OFF (無変換・英数)` に加え、`config.toml` の `[[shortcuts]]` で任意のキー組み合わせを追加可能
- **セキュリティ配慮**
  - PiKVM のパスワードはセッション中のメモリにのみ保持し、`config.toml` には保存しません。

## アーキテクチャ

```text
pikvm-client-rs/
├── crates/pikvm-core/   # 純 Rust コア（設定・US<->JIS キーマップ・HID/Janus プロトコル・HTTP/WS/MJPEG プロキシ）
├── src-tauri/           # Tauri v2 バックエンド & IPC コマンド
└── src/                 # React 19 + TypeScript + Vite 6 フロントエンド UI
```

## ビルド・実行手順

### 前提ツール
- Rust (`cargo` / `rustc`)
- Node.js + `pnpm`（フロントエンドビルド用）
- Linux の場合は Tauri v2 依存パッケージ（`libwebkit2gtk-4.1-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `pkg-config`）

### 1. フロントエンドビルド & コアテスト
```bash
pnpm install
pnpm build
cargo test -p pikvm-core
```

### 2. アプリ起動（動作確認）

**Linux / macOS:**
```bash
cargo run --release --manifest-path src-tauri/Cargo.toml
```

**Windows (PowerShell) — WSL2 で `pnpm build` 済みの `dist/` を利用する場合:**
```powershell
$env:CARGO_TARGET_DIR = "target-win"
cargo run --release --manifest-path src-tauri/Cargo.toml
```

### 3. 配布用リリースビルド（単体バイナリ生成）

`Cargo.toml` の `[profile.release]` でサイズ最適化（`opt-level = "s"`, `lto = "thin"`, `strip = true`, `panic = "abort"`）を有効にしているため、以下の手順で単体ポータブル実行ファイルを生成できます。

**Step 1: フロントエンドをビルド（WSL2 / Linux / macOS）**
```bash
pnpm install
pnpm build
```

**Step 2: リリースバイナリをビルド**

- **Windows (PowerShell):**
  ```powershell
  $env:CARGO_TARGET_DIR = "target-win"
  cargo build --release --manifest-path src-tauri/Cargo.toml
  ```
  - 出力先: `target-win\release\pikvm-client-rs.exe`（単体ファイル・外部 OpenSSL DLL 不要、約 6 MB）
  - 生成された `.exe` を任意のフォルダにコピーするだけでそのまま起動できます（Windows 標準の WebView2 を利用）。

- **Linux / macOS:**
  ```bash
  cargo build --release --manifest-path src-tauri/Cargo.toml
  ```
  - 出力先: `target/release/pikvm-client-rs`

### 4. ビルド中間ファイルの削除（ディスク容量節約）

必要な実行ファイルを別フォルダへ退避した後は、`cargo clean` でビルドキャッシュを安全に削除できます：

```powershell
# Windows 側のビルド成果物を削除
cargo clean --target-dir target-win
```
```bash
# Linux / WSL2 側のビルド成果物を削除
cargo clean
```

## 設定ファイル (`config.toml`)

設定は OS 標準パスに自動保存されます：

- **Windows**: `%APPDATA%\pikvm-client-rs\config.toml`
- **macOS**: `$HOME/Library/Application Support/pikvm-client-rs/config.toml`
- **Linux**: `$XDG_CONFIG_HOME/pikvm-client-rs/config.toml`（未設定時は `$HOME/.config/pikvm-client-rs/config.toml`）

### 設定例

```toml
host = "https://pikvm.local"
username = "admin"
accept_invalid_certs = true
video_mode = "mjpeg"          # "mjpeg" | "webrtc"
host_keymap = "us"            # "us" | "jis"
target_keymap = "jis"         # "us" | "jis"
auto_capture_on_connect = true
paste_ime_off = false         # true でペースト前に NonConvert/Lang2 を送出
jiggler_enabled = false
jiggler_interval_secs = 60    # 30 | 60 | 120 | 300
window_width = 1280           # 終了時に自動保存
window_height = 760           # 終了時に自動保存

[[shortcuts]]
label = "Win + L (Lock)"
modifiers = ["win"]
key = "L"

[[shortcuts]]
label = "Ctrl + Shift + Esc"
modifiers = ["ctrl", "shift"]
key = "Escape"
```

## Tips

### 日本語 IME が ON の Windows ターゲットへ URL 等をペーストする
USB HID 自動打鍵は半角 ASCII のみを送出するため、ターゲット側 Windows の IME が ON（`あ`）のままだとローマ字入力になってしまいます。

- **手動切替**: ツールバーの `Keys ▾` → **`IME Toggle (半角/全角)`** で IME を OFF にしてから `Paste` します。
- **自動化（おすすめ）**: ターゲット側 Windows の **「設定 → 時刻と言語 → 言語と地域 → 日本語 → Microsoft IME → キーとタッチのカスタマイズ → キーの割り当て」** で **`無変換` キー = `IME-オフ`** を設定し、本アプリの Settings で **`Turn IME OFF before paste (NonConvert / Lang2)`**（`paste_ime_off = true`）を ON にすると、IME 状態を問わず自動で半角英数に切り替えてからペーストできます（macOS の `英数 (Lang2)` 環境でもそのまま動作します）。

## 今後の課題 (Roadmap)

- PiKVM V3+ 実機での WebRTC (H.264 / Janus) 動作検証

## ライセンス

**MIT License**（詳細は [LICENSE](LICENSE) を参照）。
本プロジェクトは PiKVM の公開 HTTP / WebSocket / Janus API 仕様のみを参照したクリーンルーム実装であり、GPL コードは含みません。
