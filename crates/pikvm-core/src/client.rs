use crate::protocol::hid::{parse_jiggler_state_from_ws, HidEvent, JigglerState};
use anyhow::{anyhow, Context, Result};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async_tls_with_config, Connector};
use url::Url;

/// Re-exported HTTP client type configured with `rustls`.
pub type HttpClient = reqwest::Client;

/// Normalized PiKVM base endpoint capable of deriving HTTP and WebSocket URLs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PiKvmEndpoint {
    base: Url,
}

impl PiKvmEndpoint {
    /// Parse a user-supplied host string such as `"192.168.1.50"`, `"pikvm.local:8443"`,
    /// `"https://pikvm.local/"`, or `"http://10.0.0.5"`.
    pub fn parse(raw_host: &str) -> Result<Self> {
        let trimmed = raw_host.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Err(anyhow!("PiKVM host cannot be empty"));
        }
        let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("https://{trimmed}")
        };
        let base = Url::parse(&with_scheme)
            .with_context(|| format!("Invalid PiKVM host URL: {raw_host}"))?;
        if base.host_str().is_none() {
            return Err(anyhow!("PiKVM URL is missing a host: {raw_host}"));
        }
        Ok(Self { base })
    }

    pub fn login_url(&self) -> Result<Url> {
        self.base
            .join("/api/auth/login")
            .context("Failed to build login URL")
    }

    pub fn mjpeg_url(&self) -> Result<Url> {
        self.base
            .join("/streamer/stream")
            .context("Failed to build MJPEG stream URL")
    }

    pub fn hid_ws_url(&self) -> Result<Url> {
        self.ws_url("/api/ws")
    }

    pub fn janus_ws_url(&self) -> Result<Url> {
        self.ws_url("/janus/ws")
    }

    pub fn hid_set_params_url(&self, jiggler: bool) -> Result<Url> {
        let mut url = self
            .base
            .join("/api/hid/set_params")
            .context("Failed to build HID set_params URL")?;
        url.query_pairs_mut()
            .append_pair("jiggler", if jiggler { "true" } else { "false" });
        Ok(url)
    }

    fn ws_url(&self, path: &str) -> Result<Url> {
        let mut url = self
            .base
            .join(path)
            .with_context(|| format!("Failed to build WebSocket URL for {path}"))?;
        let ws_scheme = match url.scheme() {
            "https" => "wss",
            "http" => "ws",
            other => return Err(anyhow!("Unsupported URL scheme: {other}")),
        };
        url.set_scheme(ws_scheme)
            .map_err(|_| anyhow!("Failed to switch URL scheme to {ws_scheme}"))?;
        Ok(url)
    }
}

/// Credentials and TLS options for connecting to a PiKVM instance.
#[derive(Debug, Clone)]
pub struct ConnectionParams {
    pub endpoint: PiKvmEndpoint,
    pub username: String,
    pub password: String,
    pub accept_invalid_certs: bool,
}

/// Build a `reqwest::Client` configured with `rustls` and optional self-signed certificate support.
pub fn build_http_client(accept_invalid_certs: bool) -> Result<reqwest::Client> {
    ensure_rustls_provider();
    reqwest::Client::builder()
        .danger_accept_invalid_certs(accept_invalid_certs)
        .use_rustls_tls()
        .build()
        .context("Failed to build HTTP client")
}

/// Authenticate against PiKVM (`POST /api/auth/login`) and return the `auth_token` value.
pub async fn authenticate(
    http: &reqwest::Client,
    params: &ConnectionParams,
) -> Result<String> {
    let url = params.endpoint.login_url()?;
    let resp = http
        .post(url)
        .form(&[
            ("user", params.username.as_str()),
            ("passwd", params.password.as_str()),
        ])
        .send()
        .await
        .context("Failed to reach PiKVM login endpoint")?;

    let status = resp.status();
    if !status.is_success() {
        return Err(anyhow!(
            "PiKVM authentication failed with HTTP status {status}"
        ));
    }

    let token = resp
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(extract_auth_token)
        .ok_or_else(|| anyhow!("PiKVM login succeeded but no `auth_token` cookie was returned"))?;

    Ok(token)
}

/// Toggle PiKVM's built-in mouse jiggler via `POST /api/hid/set_params?jiggler=true|false`.
pub async fn set_jiggler(
    http: &reqwest::Client,
    endpoint: &PiKvmEndpoint,
    auth_token: &str,
    active: bool,
) -> Result<()> {
    let url = endpoint.hid_set_params_url(active)?;
    let resp = http
        .post(url)
        .header(reqwest::header::COOKIE, format!("auth_token={auth_token}"))
        .send()
        .await
        .context("Failed to call PiKVM /api/hid/set_params")?;

    let status = resp.status();
    if !status.is_success() {
        return Err(anyhow!(
            "PiKVM /api/hid/set_params failed with HTTP status {status}"
        ));
    }
    Ok(())
}

/// Extract `auth_token` value from a `Set-Cookie` header string.
pub fn extract_auth_token(set_cookie: &str) -> Option<String> {
    let first_pair = set_cookie.split(';').next()?.trim();
    let (name, value) = first_pair.split_once('=')?;
    if name.trim() == "auth_token" && !value.trim().is_empty() {
        Some(value.trim().to_string())
    } else {
        None
    }
}

/// Cheaply cloneable sender handle for dispatching HID events without locking session state.
#[derive(Clone)]
pub struct HidSender {
    tx: mpsc::UnboundedSender<HidEvent>,
}

impl HidSender {
    pub fn send(&self, event: HidEvent) -> Result<()> {
        self.tx
            .send(event)
            .map_err(|_| anyhow!("HID WebSocket session is closed"))
    }
}

/// Active non-blocking WebSocket HID session (`/api/ws`).
pub struct HidSession {
    tx: mpsc::UnboundedSender<HidEvent>,
    task: JoinHandle<()>,
}

impl HidSession {
    /// Connect to PiKVM `/api/ws` and spawn a background sender/reader task.
    /// Incoming `hid` events containing jiggler state are forwarded to `on_jiggler_state`.
    pub async fn connect<F>(
        endpoint: &PiKvmEndpoint,
        auth_token: &str,
        accept_invalid_certs: bool,
        mut on_jiggler_state: F,
    ) -> Result<Self>
    where
        F: FnMut(JigglerState) + Send + 'static,
    {
        let ws_url = endpoint.hid_ws_url()?;
        let mut request = ws_url
            .as_str()
            .into_client_request()
            .context("Failed to build HID WebSocket request")?;
        let cookie_val = HeaderValue::from_str(&format!("auth_token={auth_token}"))
            .context("Invalid auth_token header value")?;
        request.headers_mut().insert("Cookie", cookie_val);

        let connector = build_ws_connector(accept_invalid_certs)?;
        // Enable TCP_NODELAY (disable_nagle = true) so small keydown/keyup frames
        // are transmitted immediately without Nagle + Delayed ACK stalls.
        let (ws_stream, _) =
            connect_async_tls_with_config(request, None, true, Some(connector))
                .await
                .context("Failed to connect to PiKVM HID WebSocket (/api/ws)")?;

        let (mut write, mut read) = ws_stream.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<HidEvent>();

        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    maybe_ev = rx.recv() => {
                        match maybe_ev {
                            Some(first_ev) => {
                                let mut queued = 0usize;
                                let mut failed = false;
                                if let Ok(text) = first_ev.to_json_string() {
                                    if let Err(e) = write.feed(Message::Text(text.into())).await {
                                        tracing::warn!("HID WebSocket feed error: {e}");
                                        failed = true;
                                    } else {
                                        queued += 1;
                                    }
                                }
                                // Coalesce any immediately pending events into one flush
                                if !failed {
                                    while queued < 16 {
                                        match rx.try_recv() {
                                            Ok(next_ev) => {
                                                if let Ok(text) = next_ev.to_json_string() {
                                                    if let Err(e) = write.feed(Message::Text(text.into())).await {
                                                        tracing::warn!("HID WebSocket feed error: {e}");
                                                        failed = true;
                                                        break;
                                                    }
                                                    queued += 1;
                                                }
                                            }
                                            Err(_) => break,
                                        }
                                    }
                                }
                                if failed {
                                    break;
                                }
                                if queued > 0 {
                                    if let Err(e) = write.flush().await {
                                        tracing::warn!("HID WebSocket flush error: {e}");
                                        break;
                                    }
                                }
                            }
                            None => {
                                let _ = write.send(Message::Close(None)).await;
                                break;
                            }
                        }
                    }
                    maybe_msg = read.next() => {
                        match maybe_msg {
                            Some(Ok(Message::Text(text))) => {
                                if let Some(jiggler) = parse_jiggler_state_from_ws(&text) {
                                    on_jiggler_state(jiggler);
                                }
                            }
                            Some(Ok(Message::Ping(payload))) => {
                                if let Err(e) = write.send(Message::Pong(payload)).await {
                                    tracing::warn!("HID WebSocket pong error: {e}");
                                    break;
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => {
                                tracing::info!("HID WebSocket closed by remote");
                                break;
                            }
                            Some(Err(e)) => {
                                tracing::warn!("HID WebSocket read error: {e}");
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
        });

        Ok(Self { tx, task })
    }

    pub fn sender(&self) -> HidSender {
        HidSender {
            tx: self.tx.clone(),
        }
    }

    pub fn send(&self, event: HidEvent) -> Result<()> {
        self.tx
            .send(event)
            .map_err(|_| anyhow!("HID WebSocket session is closed"))
    }

    pub fn close(self) {
        self.task.abort();
    }
}

impl Drop for HidSession {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Loopback-only HTTP proxy that forwards PiKVM's authenticated HTTPS MJPEG stream
/// to `http://127.0.0.1:<port>/stream?token=<random>` for zero-overhead WebView `<img>` rendering.
pub struct MjpegProxy {
    stream_url: String,
    shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl MjpegProxy {
    pub async fn start(
        http: reqwest::Client,
        mjpeg_upstream_url: Url,
        auth_token: String,
    ) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .context("Failed to bind local MJPEG proxy on 127.0.0.1")?;
        let local_addr = listener.local_addr()?;
        let secret_token = generate_hex_token();
        let stream_url = format!("http://{local_addr}/stream?token={secret_token}");
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        tracing::debug!("MJPEG proxy listening on http://{local_addr}/stream");

        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    accept_res = listener.accept() => {
                        let Ok((socket, _)) = accept_res else {
                            break;
                        };
                        let _ = socket.set_nodelay(true);
                        let http_clone = http.clone();
                        let upstream = mjpeg_upstream_url.clone();
                        let cookie = auth_token.clone();
                        let expected_token = secret_token.clone();
                        tokio::spawn(async move {
                            if let Err(e) = handle_mjpeg_client(
                                socket,
                                http_clone,
                                upstream,
                                &cookie,
                                &expected_token,
                            ).await {
                                tracing::debug!("MJPEG proxy connection ended: {e:#}");
                            }
                        });
                    }
                }
            }
        });

        Ok(Self {
            stream_url,
            shutdown_tx,
            task,
        })
    }

    pub fn stream_url(&self) -> &str {
        &self.stream_url
    }

    pub fn stop(self) {
        let _ = self.shutdown_tx.send(true);
        self.task.abort();
    }
}

impl Drop for MjpegProxy {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        self.task.abort();
    }
}

async fn handle_mjpeg_client(
    socket: tokio::net::TcpStream,
    http: reqwest::Client,
    upstream: Url,
    auth_token: &str,
    expected_token: &str,
) -> Result<()> {
    let mut reader = BufReader::new(socket);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).await? == 0 {
        return Ok(());
    }
    // Drain remaining request headers
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).await?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }

    let mut socket = reader.into_inner();
    if !validate_proxy_request_line(&request_line, expected_token) {
        socket
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    }

    // PiKVM starts ustreamer on-demand when `/api/ws` connects, so the first
    // `/streamer/stream` request may briefly receive 502/503/504. Retry transiently.
    const MAX_ATTEMPTS: usize = 10;
    const RETRY_DELAY_MS: u64 = 300;

    let mut upstream_resp = None;
    for attempt in 1..=MAX_ATTEMPTS {
        match http
            .get(upstream.clone())
            .header(reqwest::header::COOKIE, format!("auth_token={auth_token}"))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                if attempt > 1 {
                    tracing::info!("Upstream MJPEG became ready on attempt {attempt}/{MAX_ATTEMPTS}");
                }
                upstream_resp = Some(r);
                break;
            }
            Ok(r) if is_retryable_mjpeg_status(r.status()) && attempt < MAX_ATTEMPTS => {
                tracing::debug!(
                    "Upstream MJPEG returned {} (attempt {attempt}/{MAX_ATTEMPTS}), retrying...",
                    r.status()
                );
                tokio::time::sleep(std::time::Duration::from_millis(RETRY_DELAY_MS)).await;
            }
            Ok(r) => {
                tracing::warn!(
                    "Upstream MJPEG returned HTTP {} on attempt {attempt}/{MAX_ATTEMPTS}",
                    r.status()
                );
                break;
            }
            Err(e) if attempt < MAX_ATTEMPTS => {
                tracing::debug!(
                    "Upstream MJPEG request failed (attempt {attempt}/{MAX_ATTEMPTS}): {e}"
                );
                tokio::time::sleep(std::time::Duration::from_millis(RETRY_DELAY_MS)).await;
            }
            Err(e) => {
                tracing::warn!(
                    "Upstream MJPEG request failed on attempt {attempt}/{MAX_ATTEMPTS}: {e:#}"
                );
                break;
            }
        }
    }

    let Some(resp) = upstream_resp else {
        socket
            .write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await?;
        return Ok(());
    };

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("multipart/x-mixed-replace; boundary=frame");

    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
    );
    socket.write_all(header.as_bytes()).await?;
    socket.flush().await?;

    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        if socket.write_all(&bytes).await.is_err() {
            break;
        }
    }
    Ok(())
}

/// Returns true for transient upstream gateway/service errors that happen while
/// PiKVM's `ustreamer` is starting up on demand.
pub fn is_retryable_mjpeg_status(status: reqwest::StatusCode) -> bool {
    matches!(
        status,
        reqwest::StatusCode::BAD_GATEWAY
            | reqwest::StatusCode::SERVICE_UNAVAILABLE
            | reqwest::StatusCode::GATEWAY_TIMEOUT
    )
}

/// Validate `GET /stream?token=<expected> HTTP/1.1` request line for loopback proxy.
pub fn validate_proxy_request_line(request_line: &str, expected_token: &str) -> bool {
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return false;
    };
    let Some(target) = parts.next() else {
        return false;
    };
    if method != "GET" {
        return false;
    }
    let Some((path, query)) = target.split_once('?') else {
        return false;
    };
    if path != "/stream" {
        return false;
    }
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .any(|(k, v)| k == "token" && v == expected_token)
}

/// Active Janus WebSocket signaling relay (`/janus/ws`) for WebRTC (PiKVM V3+).
pub struct JanusSession {
    tx: mpsc::UnboundedSender<String>,
    task: JoinHandle<()>,
}

impl JanusSession {
    /// Connect to PiKVM `/janus/ws` with `janus-protocol` subprotocol and forward incoming JSON
    /// messages via `on_message`.
    pub async fn connect<F>(
        endpoint: &PiKvmEndpoint,
        auth_token: &str,
        accept_invalid_certs: bool,
        mut on_message: F,
    ) -> Result<Self>
    where
        F: FnMut(String) + Send + 'static,
    {
        let ws_url = endpoint.janus_ws_url()?;
        let mut request = ws_url
            .as_str()
            .into_client_request()
            .context("Failed to build Janus WebSocket request")?;
        let cookie_val = HeaderValue::from_str(&format!("auth_token={auth_token}"))
            .context("Invalid auth_token header value")?;
        request.headers_mut().insert("Cookie", cookie_val);
        request.headers_mut().insert(
            "Sec-WebSocket-Protocol",
            HeaderValue::from_static("janus-protocol"),
        );

        let connector = build_ws_connector(accept_invalid_certs)?;
        let (ws_stream, _) =
            connect_async_tls_with_config(request, None, true, Some(connector))
                .await
                .context("Failed to connect to PiKVM Janus WebSocket (/janus/ws)")?;

        let (mut write, mut read) = ws_stream.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();

        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    maybe_out = rx.recv() => {
                        match maybe_out {
                            Some(text) => {
                                if let Err(e) = write.send(Message::Text(text.into())).await {
                                    tracing::warn!("Janus WebSocket send error: {e}");
                                    break;
                                }
                            }
                            None => {
                                let _ = write.send(Message::Close(None)).await;
                                break;
                            }
                        }
                    }
                    maybe_in = read.next() => {
                        match maybe_in {
                            Some(Ok(Message::Text(text))) => {
                                on_message(text.to_string());
                            }
                            Some(Ok(Message::Ping(payload))) => {
                                if let Err(e) = write.send(Message::Pong(payload)).await {
                                    tracing::warn!("Janus WebSocket pong error: {e}");
                                    break;
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => {
                                tracing::info!("Janus WebSocket closed by remote");
                                break;
                            }
                            Some(Err(e)) => {
                                tracing::warn!("Janus WebSocket read error: {e}");
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
        });

        Ok(Self { tx, task })
    }

    pub fn send_raw(&self, json_text: String) -> Result<()> {
        self.tx
            .send(json_text)
            .map_err(|_| anyhow!("Janus WebSocket session is closed"))
    }

    pub fn close(self) {
        self.task.abort();
    }
}

impl Drop for JanusSession {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn generate_hex_token() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill(&mut bytes);
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[allow(deprecated)]
fn ensure_rustls_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn build_ws_connector(accept_invalid_certs: bool) -> Result<Connector> {
    ensure_rustls_provider();
    let config = if accept_invalid_certs {
        ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoCertVerifier))
            .with_no_client_auth()
    } else {
        let roots = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth()
    };
    Ok(Connector::Rustls(Arc::new(config)))
}

/// Custom rustls verifier used ONLY when the user explicitly enables `accept_invalid_certs`
/// for self-signed PiKVM certificates on a local network.
#[derive(Debug)]
struct NoCertVerifier;

impl ServerCertVerifier for NoCertVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    #[allow(deprecated)]
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_normalization_and_urls() {
        let ep = PiKvmEndpoint::parse("192.168.1.50").unwrap();
        assert_eq!(ep.login_url().unwrap().as_str(), "https://192.168.1.50/api/auth/login");
        assert_eq!(ep.mjpeg_url().unwrap().as_str(), "https://192.168.1.50/streamer/stream");
        assert_eq!(ep.hid_ws_url().unwrap().as_str(), "wss://192.168.1.50/api/ws");
        assert_eq!(ep.janus_ws_url().unwrap().as_str(), "wss://192.168.1.50/janus/ws");

        let ep_http = PiKvmEndpoint::parse("http://pikvm.local:8080/").unwrap();
        assert_eq!(ep_http.hid_ws_url().unwrap().as_str(), "ws://pikvm.local:8080/api/ws");
        assert_eq!(ep_http.janus_ws_url().unwrap().as_str(), "ws://pikvm.local:8080/janus/ws");
        assert_eq!(
            ep_http.hid_set_params_url(true).unwrap().as_str(),
            "http://pikvm.local:8080/api/hid/set_params?jiggler=true"
        );
        assert_eq!(
            ep_http.hid_set_params_url(false).unwrap().as_str(),
            "http://pikvm.local:8080/api/hid/set_params?jiggler=false"
        );

        assert!(PiKvmEndpoint::parse("   ").is_err());
    }

    #[test]
    fn extract_auth_token_from_set_cookie() {
        let h = "auth_token=abc123def456; Path=/; HttpOnly; SameSite=Strict";
        assert_eq!(extract_auth_token(h).as_deref(), Some("abc123def456"));
        assert_eq!(extract_auth_token("other=xyz; Path=/"), None);
        assert_eq!(extract_auth_token("auth_token=; Path=/"), None);
    }

    #[test]
    fn proxy_request_line_validation() {
        assert!(validate_proxy_request_line(
            "GET /stream?token=deadbeef HTTP/1.1\r\n",
            "deadbeef"
        ));
        assert!(!validate_proxy_request_line(
            "GET /stream?token=wrong HTTP/1.1\r\n",
            "deadbeef"
        ));
        assert!(!validate_proxy_request_line(
            "POST /stream?token=deadbeef HTTP/1.1\r\n",
            "deadbeef"
        ));
        assert!(!validate_proxy_request_line(
            "GET /other?token=deadbeef HTTP/1.1\r\n",
            "deadbeef"
        ));
    }

    #[test]
    fn retryable_mjpeg_status_codes() {
        assert!(is_retryable_mjpeg_status(reqwest::StatusCode::BAD_GATEWAY));
        assert!(is_retryable_mjpeg_status(
            reqwest::StatusCode::SERVICE_UNAVAILABLE
        ));
        assert!(is_retryable_mjpeg_status(
            reqwest::StatusCode::GATEWAY_TIMEOUT
        ));
        assert!(!is_retryable_mjpeg_status(reqwest::StatusCode::UNAUTHORIZED));
        assert!(!is_retryable_mjpeg_status(reqwest::StatusCode::FORBIDDEN));
        assert!(!is_retryable_mjpeg_status(reqwest::StatusCode::NOT_FOUND));
    }
}
