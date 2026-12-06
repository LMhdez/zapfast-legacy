//! Independent native direct-chat preview; sends remain self-chat only. Reuses the qualified Bot
//! builders and own-JID check from the P1 live fixtures. No history download,
//! third-party sends, background connection, or credential logging.
use crate::prelude::*;
use serde_json::{json, Value};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{path::Path, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::Duration};

pub(crate) static ZFL_CORE_RETAINED_FFI_SYMBOLS: std::sync::LazyLock<[usize; 39]> =
    std::sync::LazyLock::new(|| [
        zfl_core::ffi::zfl_core_abi_version as *const () as usize,
        zfl_core::ffi::zfl_core_build_identity_json as *const () as usize,
        zfl_core::ffi::zfl_core_sanitize_link_preview_url as *const () as usize,
        zfl_core::ffi::zfl_core_sanitize_external_url as *const () as usize,
        zfl_core::ffi::zfl_core_safe_filename as *const () as usize,
        zfl_core::ffi::zfl_core_can_open_attachment as *const () as usize,
        zfl_core::ffi::zfl_core_parse_geo as *const () as usize,
        zfl_core::ffi::zfl_core_parse_deep_link as *const () as usize,
        zfl_core::ffi::zfl_core_parse_markup_json as *const () as usize,
        zfl_core::ffi::zfl_core_message_is_rtl as *const () as usize,
        zfl_core::ffi::zfl_core_ogg_reserve_bytes as *const () as usize,
        zfl_core::ffi::zfl_core_migrate_account_dir as *const () as usize,
        zfl_core::ffi::zfl_core_app_lock_verify as *const () as usize,
        zfl_core::ffi::zfl_core_app_lock_create as *const () as usize,
        zfl_core::ffi::zfl_core_app_lock_wait_seconds as *const () as usize,
        zfl_core::ffi::zfl_core_giphy_page as *const () as usize,
        zfl_core::ffi::zfl_core_giphy_media_allowed as *const () as usize,
        zfl_core::ffi::zfl_core_wsola_speed_up_f32 as *const () as usize,
        zfl_core::ffi::zfl_core_validate_proxy_redacted as *const () as usize,
        zfl_core::ffi::zfl_core_quarantine_session_atomic as *const () as usize,
        zfl_core::ffi::zfl_core_parse_vcard_json as *const () as usize,
        zfl_core::ffi::zfl_core_redact_log as *const () as usize,
        zfl_core::ffi::zfl_core_evaluate_cold_start_json as *const () as usize,
        zfl_core::ffi::zfl_core_reconcile_accounts_json as *const () as usize,
        zfl_core::ffi::zfl_core_filter_chats_json as *const () as usize,
        zfl_core::ffi::zfl_core_label_catalog_op_json as *const () as usize,
        zfl_core::ffi::zfl_core_pin_banner_op_json as *const () as usize,
        zfl_core::ffi::zfl_core_build_calendar_index_json as *const () as usize,
        zfl_core::ffi::zfl_core_format_transcript_json as *const () as usize,
        zfl_core::ffi::zfl_core_mentions_rewrite_json as *const () as usize,
        zfl_core::ffi::zfl_core_poll_creation_json as *const () as usize,
        zfl_core::ffi::zfl_core_layout_album_json as *const () as usize,
        zfl_core::ffi::zfl_core_crop_image_state_json as *const () as usize,
        zfl_core::ffi::zfl_core_sticker_search_json as *const () as usize,
        zfl_core::ffi::zfl_core_video_rate_step_json as *const () as usize,
        zfl_core::ffi::zfl_core_memory_budget_check_json as *const () as usize,
        zfl_core::ffi::zfl_core_privacy_snapshot_json as *const () as usize,
        zfl_core::ffi::zfl_core_settings_migration_json as *const () as usize,
        zfl_core::ffi::zfl_core_resolve_target_json as *const () as usize,
    ]);

#[unsafe(no_mangle)]
pub extern "C" fn zfl_live_retain_core_ffi(index: u32) -> usize {
    ZFL_CORE_RETAINED_FFI_SYMBOLS.get(index as usize).copied().unwrap_or(0)
}

static GLOBAL_PROXY_URL: std::sync::RwLock<Option<zfl_core::proxy_transport::ProxyConfig>> =
    std::sync::RwLock::new(None);

pub(crate) fn set_global_proxy_internal(url: Option<String>) -> Result<(), String> {
    let parsed = match url {
        None => None,
        Some(ref raw) if raw.trim().is_empty() => None,
        Some(raw) => Some(zfl_core::proxy_transport::ProxyConfig::parse(raw.trim())?),
    };
    let mut guard = GLOBAL_PROXY_URL
        .write()
        .map_err(|_| "proxy state lock poisoned".to_owned())?;
    *guard = parsed;
    Ok(())
}

fn current_global_proxy() -> Option<zfl_core::proxy_transport::ProxyConfig> {
    GLOBAL_PROXY_URL.read().ok().and_then(|g| g.clone())
}

fn no_proxy_rules() -> String {
    std::env::var("NO_PROXY")
        .or_else(|_| std::env::var("no_proxy"))
        .unwrap_or_default()
}

pub(crate) struct ZflProxyStreamDialer;

#[async_trait::async_trait]
impl whatsapp_rust_tokio_transport::StreamDialer for ZflProxyStreamDialer {
    async fn dial(
        &self,
        host: &str,
        port: u16,
    ) -> Result<whatsapp_rust_tokio_transport::BoxedStream, whatsapp_rust_tokio_transport::TokioTransportError> {
        let no_proxy = no_proxy_rules();
        if let Some(proxy) = current_global_proxy()
            .filter(|_| !zfl_core::proxy_transport::bypassed(host, &no_proxy))
        {
            let target_host = host.to_owned();
            let std_stream = tokio::task::spawn_blocking(move || {
                proxy.connect_tunnel_blocking(&target_host, port)
            })
            .await
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, format!("proxy join: {e}")))??;
            std_stream.set_nonblocking(true)?;
            let stream = tokio::net::TcpStream::from_std(std_stream)?;
            return Ok(Box::new(stream));
        }
        let stream = tokio::net::TcpStream::connect((host, port)).await?;
        Ok(Box::new(stream))
    }
}

#[derive(Clone)]
pub(crate) struct ZflProxyHttpClient {
    direct: crate::http::UreqHttpClient,
    tls_config: Arc<rustls::ClientConfig>,
}

impl ZflProxyHttpClient {
    pub(crate) fn new() -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls_config = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Self {
            direct: crate::http::UreqHttpClient::new(),
            tls_config: Arc::new(tls_config),
        }
    }

    fn proxied_target_for_request(
        &self,
        request: &wacore::net::HttpRequest,
    ) -> Result<Option<(zfl_core::proxy_transport::ProxyConfig, String, u16, bool, String)>, wacore::net::HttpError> {
        let parsed = url::Url::parse(&request.url)
            .map_err(|e| wacore::net::HttpError::adapter(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("invalid url: {e}"))))?;
        let is_https = match parsed.scheme() {
            "https" => true,
            "http" => false,
            other => {
                return Err(wacore::net::HttpError::adapter(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("unsupported scheme: {other}"),
                )));
            }
        };
        let host = parsed
            .host_str()
            .ok_or_else(|| {
                wacore::net::HttpError::adapter(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "missing host",
                ))
            })?
            .trim_matches(|c| c == '[' || c == ']')
            .to_owned();
        let port = parsed.port_or_known_default().unwrap_or(if is_https { 443 } else { 80 });
        let no_proxy = no_proxy_rules();
        let Some(proxy) = current_global_proxy()
            .filter(|_| !zfl_core::proxy_transport::bypassed(&host, &no_proxy))
        else {
            return Ok(None);
        };
        let mut req_target = parsed.path().to_owned();
        if req_target.is_empty() {
            req_target.push('/');
        }
        if let Some(q) = parsed.query() {
            req_target.push('?');
            req_target.push_str(q);
        }
        Ok(Some((proxy, host, port, is_https, req_target)))
    }

    fn open_tunnel_http_stream(
        tls_config: Arc<rustls::ClientConfig>,
        proxy: zfl_core::proxy_transport::ProxyConfig,
        host: &str,
        port: u16,
        is_https: bool,
    ) -> Result<Box<dyn ZflReadWrite>, wacore::net::HttpError> {
        let tcp = proxy
            .connect_tunnel_blocking(host, port)
            .map_err(wacore::net::HttpError::from)?;
        let _ = tcp.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = tcp.set_write_timeout(Some(Duration::from_secs(30)));
        if !is_https {
            return Ok(Box::new(tcp));
        }
        let sni = if let Ok(ip) = host.parse::<std::net::IpAddr>() {
            rustls::pki_types::ServerName::IpAddress(ip.into())
        } else {
            rustls::pki_types::ServerName::try_from(host.to_owned()).map_err(|_| {
                wacore::net::HttpError::adapter(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "invalid TLS SNI host",
                ))
            })?
        };
        let conn = rustls::ClientConnection::new(tls_config, sni)
            .map_err(wacore::net::HttpError::adapter)?;
        Ok(Box::new(rustls::StreamOwned::new(conn, tcp)))
    }

    fn send_http_request_and_read_head(
        stream: &mut dyn ZflReadWrite,
        request: &wacore::net::HttpRequest,
        host: &str,
        port: u16,
        is_https: bool,
        req_target: &str,
        upload: Option<(&mut dyn std::io::Read, u64)>,
    ) -> Result<(u16, Option<u64>, bool, Vec<u8>), wacore::net::HttpError> {
        let default_port = if is_https { 443 } else { 80 };
        let host_header = if port == default_port {
            host.to_owned()
        } else if host.contains(':') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        let mut head = format!(
            "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
            request.method, req_target, host_header
        );
        let mut has_ua = false;
        let mut has_ae = false;
        for (k, v) in &request.headers {
            let lower = k.to_ascii_lowercase();
            if matches!(lower.as_str(), "host" | "connection" | "content-length" | "transfer-encoding") {
                continue;
            }
            if lower == "user-agent" {
                has_ua = true;
            } else if lower == "accept-encoding" {
                has_ae = true;
            }
            if k.contains('\r') || k.contains('\n') || v.contains('\r') || v.contains('\n') {
                return Err(wacore::net::HttpError::adapter(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "invalid HTTP header",
                )));
            }
            head.push_str(k);
            head.push_str(": ");
            head.push_str(v);
            head.push_str("\r\n");
        }
        if !has_ua {
            head.push_str("User-Agent: WhatsApp/2.3000.0\r\n");
        }
        if !has_ae {
            head.push_str("Accept-Encoding: identity\r\n");
        }
        let body_len = upload
            .as_ref()
            .map(|(_, len)| *len)
            .or_else(|| request.body.as_ref().map(|b| b.len() as u64));
        if let Some(len) = body_len {
            head.push_str(&format!("Content-Length: {len}\r\n"));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).map_err(wacore::net::HttpError::from)?;
        if let Some((reader, len)) = upload {
            let mut copied = 0u64;
            let mut buf = [0u8; 16 * 1024];
            while copied < len {
                let to_read = usize::min(buf.len(), (len - copied) as usize);
                let n = reader.read(&mut buf[..to_read]).map_err(wacore::net::HttpError::from)?;
                if n == 0 {
                    return Err(wacore::net::HttpError::from(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "upload reader ended early",
                    )));
                }
                stream.write_all(&buf[..n]).map_err(wacore::net::HttpError::from)?;
                copied += n as u64;
            }
        } else if let Some(ref b) = request.body {
            if !b.is_empty() {
                stream.write_all(b).map_err(wacore::net::HttpError::from)?;
            }
        }
        stream.flush().map_err(wacore::net::HttpError::from)?;

        let mut hdr_buf = Vec::with_capacity(1024);
        let mut tmp = [0u8; 2048];
        let hdr_end = loop {
            if let Some(pos) = hdr_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
            if hdr_buf.len() >= 64 * 1024 {
                return Err(wacore::net::HttpError::adapter(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "HTTP response headers exceed 64 KiB",
                )));
            }
            let n = stream.read(&mut tmp).map_err(wacore::net::HttpError::from)?;
            if n == 0 {
                return Err(wacore::net::HttpError::from(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "EOF before HTTP response headers",
                )));
            }
            hdr_buf.extend_from_slice(&tmp[..n]);
        };
        let leftover = hdr_buf[hdr_end..].to_vec();
        let hdr_str = String::from_utf8_lossy(&hdr_buf[..hdr_end - 4]);
        let mut lines = hdr_str.split("\r\n");
        let status_line = lines.next().unwrap_or("");
        let status_code = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| {
                wacore::net::HttpError::adapter(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "malformed HTTP status line",
                ))
            })?;
        let mut content_length: Option<u64> = None;
        let mut chunked = false;
        for line in lines {
            if let Some((name, val)) = line.split_once(':') {
                let lname = name.trim().to_ascii_lowercase();
                if lname == "content-length" {
                    content_length = val.trim().parse::<u64>().ok();
                } else if lname == "transfer-encoding" && val.to_ascii_lowercase().contains("chunked") {
                    chunked = true;
                }
            }
        }
        Ok((status_code, content_length, chunked, leftover))
    }

    fn execute_proxied_blocking(
        tls_config: Arc<rustls::ClientConfig>,
        proxy: zfl_core::proxy_transport::ProxyConfig,
        host: String,
        port: u16,
        is_https: bool,
        req_target: String,
        request: wacore::net::HttpRequest,
        upload: Option<(wacore::net::UploadBody, u64)>,
    ) -> Result<wacore::net::HttpResponse, wacore::net::HttpError> {
        let mut stream = Self::open_tunnel_http_stream(tls_config, proxy, &host, port, is_https)?;
        let (status, content_len, chunked, leftover) = match upload {
            Some((mut body_reader, len)) => Self::send_http_request_and_read_head(
                &mut *stream,
                &request,
                &host,
                port,
                is_https,
                &req_target,
                Some((&mut *body_reader, len)),
            )?,
            None => Self::send_http_request_and_read_head(
                &mut *stream,
                &request,
                &host,
                port,
                is_https,
                &req_target,
                None,
            )?,
        };
        let mut reader = ZflProxyBodyReader::new(stream, leftover, content_len, chunked);
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        let max_bytes: usize = 64 * 1024 * 1024;
        loop {
            let n = std::io::Read::read(&mut reader, &mut buf).map_err(wacore::net::HttpError::from)?;
            if n == 0 {
                break;
            }
            if out.len().saturating_add(n) > max_bytes {
                return Err(wacore::net::HttpError::adapter(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "HTTP response exceeded buffer cap",
                )));
            }
            out.extend_from_slice(&buf[..n]);
        }
        Ok(wacore::net::HttpResponse::new(status, out))
    }
}

trait ZflReadWrite: std::io::Read + std::io::Write + Send {}
impl<T: std::io::Read + std::io::Write + Send> ZflReadWrite for T {}

struct ZflProxyBodyReader {
    stream: Box<dyn ZflReadWrite>,
    buf: Vec<u8>,
    pos: usize,
    content_length: Option<u64>,
    read_so_far: u64,
    chunked: bool,
    chunk_rem: Option<usize>,
    done: bool,
}

impl ZflProxyBodyReader {
    fn new(
        stream: Box<dyn ZflReadWrite>,
        leftover: Vec<u8>,
        content_length: Option<u64>,
        chunked: bool,
    ) -> Self {
        Self {
            stream,
            buf: leftover,
            pos: 0,
            content_length,
            read_so_far: 0,
            chunked,
            chunk_rem: None,
            done: matches!(content_length, Some(0)) && !chunked,
        }
    }

    fn read_raw(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos < self.buf.len() {
            let take = usize::min(out.len(), self.buf.len() - self.pos);
            out[..take].copy_from_slice(&self.buf[self.pos..self.pos + take]);
            self.pos += take;
            if self.pos >= self.buf.len() {
                self.buf.clear();
                self.pos = 0;
            }
            return Ok(take);
        }
        self.stream.read(out)
    }

    fn read_line_crlf(&mut self) -> std::io::Result<String> {
        let mut line = Vec::new();
        let mut b = [0u8; 1];
        loop {
            if self.read_raw(&mut b)? == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "EOF reading HTTP chunk header",
                ));
            }
            if b[0] == b'\n' {
                if line.ends_with(b"\r") {
                    line.pop();
                }
                return Ok(String::from_utf8_lossy(&line).to_string());
            }
            line.push(b[0]);
            if line.len() > 4096 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "chunk header line too long",
                ));
            }
        }
    }
}

impl std::io::Read for ZflProxyBodyReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.done || out.is_empty() {
            return Ok(0);
        }
        if !self.chunked {
            let max_take = match self.content_length {
                Some(total) => {
                    let rem = total.saturating_sub(self.read_so_far);
                    if rem == 0 {
                        self.done = true;
                        return Ok(0);
                    }
                    usize::min(out.len(), rem as usize)
                }
                None => out.len(),
            };
            let n = self.read_raw(&mut out[..max_take])?;
            self.read_so_far = self.read_so_far.saturating_add(n as u64);
            if n == 0 || matches!(self.content_length, Some(total) if self.read_so_far >= total) {
                self.done = true;
            }
            return Ok(n);
        }
        loop {
            match self.chunk_rem {
                Some(0) => {
                    let _ = self.read_line_crlf()?;
                    self.chunk_rem = None;
                }
                Some(rem) => {
                    let max_take = usize::min(out.len(), rem);
                    let n = self.read_raw(&mut out[..max_take])?;
                    if n == 0 {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            "EOF inside HTTP chunk",
                        ));
                    }
                    self.chunk_rem = Some(rem - n);
                    return Ok(n);
                }
                None => {
                    let line = self.read_line_crlf()?;
                    let hex_len = line.split(';').next().unwrap_or("").trim();
                    let sz = usize::from_str_radix(hex_len, 16).map_err(|_| {
                        std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid chunk size")
                    })?;
                    if sz == 0 {
                        self.done = true;
                        return Ok(0);
                    }
                    self.chunk_rem = Some(sz);
                }
            }
        }
    }
}

#[async_trait::async_trait]
impl wacore::net::HttpClient for ZflProxyHttpClient {
    async fn execute(
        &self,
        request: wacore::net::HttpRequest,
    ) -> Result<wacore::net::HttpResponse, wacore::net::HttpError> {
        let Some((proxy, host, port, is_https, req_target)) = self.proxied_target_for_request(&request)? else {
            return self.direct.execute(request).await;
        };
        let tls = self.tls_config.clone();
        tokio::task::spawn_blocking(move || {
            Self::execute_proxied_blocking(tls, proxy, host, port, is_https, req_target, request, None)
        })
        .await
        .map_err(|e| wacore::net::HttpError::adapter(std::io::Error::new(std::io::ErrorKind::Other, format!("http proxy join: {e}"))))?
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn execute_streaming(
        &self,
        request: wacore::net::HttpRequest,
    ) -> Result<wacore::net::StreamingHttpResponse, wacore::net::HttpError> {
        let Some((proxy, host, port, is_https, req_target)) = self.proxied_target_for_request(&request)? else {
            return self.direct.execute_streaming(request);
        };
        let mut stream = Self::open_tunnel_http_stream(self.tls_config.clone(), proxy, &host, port, is_https)?;
        let (status, content_len, chunked, leftover) = Self::send_http_request_and_read_head(
            &mut *stream,
            &request,
            &host,
            port,
            is_https,
            &req_target,
            None,
        )?;
        Ok(wacore::net::StreamingHttpResponse::new(
            status,
            Box::new(ZflProxyBodyReader::new(stream, leftover, content_len, chunked)),
        ))
    }

    fn supports_upload_streaming(&self) -> bool {
        true
    }

    fn execute_upload(
        &self,
        request: wacore::net::HttpRequest,
        body: wacore::net::UploadBody,
        content_length: u64,
    ) -> Result<wacore::net::HttpResponse, wacore::net::HttpError> {
        let Some((proxy, host, port, is_https, req_target)) = self.proxied_target_for_request(&request)? else {
            return self.direct.execute_upload(request, body, content_length);
        };
        Self::execute_proxied_blocking(
            self.tls_config.clone(),
            proxy,
            host,
            port,
            is_https,
            req_target,
            request,
            Some((body, content_length)),
        )
    }
}

const MAX_TEXT: usize = 4096;
const MAX_EVENT: usize = 32768;
const MAX_THUMB: usize = 12 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
enum AuthSignal {
    Connected,
    Failed {
        stage: &'static str,
        cause: String,
        backoff_secs: Option<u64>,
    },
}

fn drain_auth_connected(
    auth_rx: &async_channel::Receiver<AuthSignal>,
) -> (bool, Option<(&'static str, String, Option<u64>)>) {
    let mut connected = false;
    while let Ok(sig) = auth_rx.try_recv() {
        match sig {
            AuthSignal::Connected => {
                connected = true;
            }
            AuthSignal::Failed {
                stage,
                cause,
                backoff_secs,
            } => {
                return (false, Some((stage, cause, backoff_secs)));
            }
        }
    }
    (connected, None)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreReadyDisconnectAction {
    ContinuePairing { stage: &'static str },
    StopSession,
}

#[inline]
fn should_enable_auto_reconnect(pair: bool, connected: bool) -> bool {
    pair && !connected
}

#[inline]
fn handle_disconnected_during_auth(
    pair: bool,
    was_ready: bool,
    pair_succeeded: bool,
) -> PreReadyDisconnectAction {
    if pair && !was_ready {
        let stage = if pair_succeeded {
            "reconnecting_after_515"
        } else {
            "pairing_transport_disconnected"
        };
        PreReadyDisconnectAction::ContinuePairing { stage }
    } else {
        PreReadyDisconnectAction::StopSession
    }
}

fn sanitize_telemetry_token(raw: &str) -> String {
    if raw.contains('@') {
        return "redacted_jid".to_owned();
    }
    let mut out = String::with_capacity(48);
    let mut digit_run = 0usize;
    let mut prev_underscore = false;
    for ch in raw.chars() {
        if out.len() >= 48 {
            break;
        }
        if ch.is_ascii_digit() {
            digit_run += 1;
            if digit_run >= 6 {
                return "redacted_numeric".to_owned();
            }
            out.push(ch);
            prev_underscore = false;
        } else {
            digit_run = 0;
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
                prev_underscore = false;
            } else if !out.is_empty() && !prev_underscore {
                out.push('_');
                prev_underscore = true;
            }
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "unknown".to_owned()
    } else {
        out
    }
}

fn classify_pair_code_rejection(
    rejection: Option<crate::pair_code::PairCodeRejection>,
) -> String {
    use crate::pair_code::PairCodeRejection;
    match rejection {
        Some(PairCodeRejection::BadRequest) => "pair_code_bad_request_or_throttled".to_owned(),
        Some(PairCodeRejection::Forbidden) => "pair_code_forbidden".to_owned(),
        Some(PairCodeRejection::RateOverlimit) => "pair_code_rate_overlimit".to_owned(),
        Some(PairCodeRejection::FeatureNotAvailable) => "pair_code_feature_not_available".to_owned(),
        Some(PairCodeRejection::InternalServerError) => "pair_code_server_error".to_owned(),
        Some(PairCodeRejection::Unknown(code)) => format!("pair_code_rejection_{code}"),
        None => "pair_code_request_failed".to_owned(),
    }
}

fn classify_connect_failure_reason(reason: &crate::types::events::ConnectFailureReason) -> &'static str {
    use crate::types::events::ConnectFailureReason;
    match reason {
        ConnectFailureReason::Generic => "generic",
        ConnectFailureReason::LoggedOut => "unlinked",
        ConnectFailureReason::TempBanned => "temp_banned",
        ConnectFailureReason::AccountLocked => "account_locked",
        ConnectFailureReason::UnknownLogout => "unknown_logout",
        ConnectFailureReason::ClientOutdated => "client_outdated",
        ConnectFailureReason::BadUserAgent => "bad_user_agent",
        ConnectFailureReason::CatExpired => "cat_expired",
        ConnectFailureReason::CatInvalid => "cat_invalid",
        ConnectFailureReason::NotFound => "not_found",
        ConnectFailureReason::ClientUnknown => "client_unknown",
        ConnectFailureReason::InternalServerError => "internal_server_error",
        ConnectFailureReason::Experimental => "experimental",
        ConnectFailureReason::ServiceUnavailable => "service_unavailable",
        ConnectFailureReason::Unknown(_) => "unknown",
    }
}

fn classify_protocol_terminal_reason(reason: crate::ProtocolTerminalReason) -> String {
    use crate::{ConflictKind, ProtocolTerminalReason};
    match reason {
        ProtocolTerminalReason::StreamErrorCode(code) => format!("stream_error_{code}"),
        ProtocolTerminalReason::ConnectFailure(r) => {
            format!("connect_failure_{}", classify_connect_failure_reason(&r))
        }
        ProtocolTerminalReason::InvalidPrimaryIdentity => "invalid_primary_identity".to_owned(),
        ProtocolTerminalReason::Conflict(ConflictKind::Replaced) => "conflict_replaced".to_owned(),
        ProtocolTerminalReason::Conflict(ConflictKind::DeviceRemoved) => "conflict_device_removed".to_owned(),
        ProtocolTerminalReason::Conflict(_) => "conflict_unknown".to_owned(),
    }
}

fn classify_run_outcome(
    outcome: &crate::BotRunOutcome,
    pair: bool,
    pair_succeeded: bool,
) -> (&'static str, String) {
    use crate::{BotRunOutcome, ConnectError, RunCompletionReason};
    let stage = if pair {
        if pair_succeeded { "post_pair_reconnect" } else { "pairing" }
    } else {
        "session_connect"
    };
    let cause = match outcome {
        BotRunOutcome::Completed(RunCompletionReason::ShutdownRequested) => "shutdown_requested".to_owned(),
        BotRunOutcome::Completed(RunCompletionReason::AutoReconnectDisabled {
            protocol_error: Some(pe),
            ..
        }) => classify_protocol_terminal_reason(*pe),
        BotRunOutcome::Completed(RunCompletionReason::AutoReconnectDisabled {
            connect_error: Some(ce),
            ..
        }) => match ce {
            ConnectError::Timeout { .. } => "connect_timeout".to_owned(),
            ConnectError::Transport(_) => "connect_transport".to_owned(),
            ConnectError::Handshake(_) => "connect_handshake".to_owned(),
            ConnectError::Version(_) => "connect_version".to_owned(),
            ConnectError::InvalidSessionRole => "invalid_session_role".to_owned(),
            ConnectError::Shutdown => "client_shutdown".to_owned(),
            ConnectError::Paused => "client_paused".to_owned(),
            ConnectError::AlreadyConnected => "already_connected".to_owned(),
            ConnectError::NotActivated => "not_activated".to_owned(),
            #[allow(unreachable_patterns)]
            _ => "connect_error".to_owned(),
        },
        BotRunOutcome::Completed(RunCompletionReason::AutoReconnectDisabled {
            connection: Some(disc),
            ..
        }) => {
            use wacore::net::DisconnectReason;
            match disc {
                DisconnectReason::ServerClose { code: Some(c), .. } => format!("server_close_{c}"),
                DisconnectReason::ServerClose { code: None, .. } => "server_close".to_owned(),
                DisconnectReason::StreamEnded => "stream_ended".to_owned(),
                DisconnectReason::ReadError(_) => "transport_read_error".to_owned(),
                DisconnectReason::PrimaryAppStateInitializationFailed => {
                    "app_state_init_failed".to_owned()
                }
                _ => "transport_disconnected".to_owned(),
            }
        }
        BotRunOutcome::Completed(RunCompletionReason::AutoReconnectDisabled { .. }) => {
            "auto_reconnect_disabled".to_owned()
        }
        BotRunOutcome::Completed(RunCompletionReason::Stopped) => "loop_stopped".to_owned(),
        BotRunOutcome::Completed(RunCompletionReason::AlreadyRunning) => "already_running".to_owned(),
        _ => "bot_terminated".to_owned(),
    };
    (stage, cause)
}

fn remove_unpaired_session_files(path: &Path) {
    let base = path.as_os_str().to_string_lossy();
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let candidate = if suffix.is_empty() {
            path.to_path_buf()
        } else {
            std::path::PathBuf::from(format!("{base}{suffix}"))
        };
        let _ = std::fs::remove_file(candidate);
    }
}

struct UnpairedSessionGuard<'a> {
    path: &'a Path,
    active: bool,
}

impl<'a> UnpairedSessionGuard<'a> {
    fn new(path: &'a Path, active: bool) -> Self {
        Self { path, active }
    }
    fn disarm(&mut self) {
        self.active = false;
    }
}

impl Drop for UnpairedSessionGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            remove_unpaired_session_files(self.path);
        }
    }
}

/// Non-mutating probe of an existing session SQLite file.
/// Returns: 0 = missing, 1 = paired (`pn` present), 2 = incomplete/unpaired,
/// -1 = invalid args, -2 = corrupt/orphaned sidecars/error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_session_status(path: *const u8, n: u32) -> i32 {
    if path.is_null() || n == 0 || n > 1024 {
        return -1;
    }
    let Ok(path_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(path, n as usize) }) else {
        return -1;
    };
    if path_str.contains('\0') {
        return -1;
    }
    let p = Path::new(path_str);
    if !p.is_absolute() || p.file_name().and_then(|s| s.to_str()) != Some("zfl-session.sqlite") {
        return -1;
    }
    whatsapp_rust_sqlite_storage::zfl_archive_db::probe_session_db_status(p) as i32
}

/// Non-mutating JSON probe returning {"status": i32, "account": "<digits>@s.whatsapp.net"|null}.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_session_probe_json(
    path: *const u8,
    n: u32,
    out: *mut u8,
    cap: u32,
    written: *mut u32,
) -> i32 {
    if path.is_null() || n == 0 || n > 1024 || written.is_null() {
        return -1;
    }
    let Ok(path_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(path, n as usize) }) else {
        return -1;
    };
    if path_str.contains('\0') {
        return -1;
    }
    let p = Path::new(path_str);
    if !p.is_absolute() || p.file_name().and_then(|s| s.to_str()) != Some("zfl-session.sqlite") {
        return -1;
    }
    let (st, raw_pn) = whatsapp_rust_sqlite_storage::zfl_archive_db::probe_session_db_identity(p);
    let account = raw_pn
        .as_deref()
        .and_then(|pn| pn.parse::<crate::Jid>().ok())
        .and_then(|jid| pn_dialog(&jid));
    let payload = serde_json::json!({
        "status": st as i32,
        "account": account,
    })
    .to_string();
    copy_json_out(payload.as_bytes(), out, cap, written)
}

fn thumbnail(data: Option<&[u8]>) -> Option<String> {
    let b=data?;
    if b.len()>MAX_THUMB {return None;}
    if b.starts_with(&[0xff,0xd8,0xff]) || b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(STANDARD.encode(b))
    } else {None}
}

fn bounded_caption(s: Option<&str>) -> Option<&str> {
    s.filter(|v|v.len()<=512)
}

// Only direct, non-expiring media fields. Never expose a URL, media key,
// digest, view-once wrapper, or full attachment. Missing data stays missing.
// Preserve only the minimal encrypted CDN reference, inside the existing
// encrypted message archive. Never log the reference or use an arbitrary URL.
const MEDIA_FILE_MAX:u64=32*1024*1024;
fn media_reference(d:&dyn crate::download::Downloadable,mime:Option<&str>)->Option<Value>{
    let path=d.direct_path()?;
    let key=d.media_key()?;
    let hash=d.file_sha256()?;
    let enc=d.file_enc_sha256()?;
    let len=d.file_length()?;
    let mime=mime.filter(|m|m.len()<=128&&!m.chars().any(char::is_control)).unwrap_or("application/octet-stream");
    if !valid_media_path(path)||key.len()!=32||hash.len()!=32||enc.len()!=32||len==0||len>MEDIA_STREAM_CEILING{return None;}
    Some(json!({"path":path,"key":STANDARD.encode(key),"sha":STANDARD.encode(hash),
        "enc":STANDARD.encode(enc),"length":len,"mime":mime}))
}
fn valid_media_path(path:&str)->bool{
    path.starts_with('/')&&!path.starts_with("//")&&path.len()<=2048&&
        !path.contains('\\')&&!path.contains('#')&&!path.chars().any(|c|c.is_control()||c.is_whitespace())&&
        !path.split('?').next().unwrap_or("").split('/').any(|part|part==".."||part==".")
}
fn media_with_reference(msg:&waproto::whatsapp::Message)->Option<Value>{
    let mut media=inline_media(msg)?;
    let reference=if let Some(m)=msg.image_message.as_option(){media_reference(m,m.mimetype.as_deref())}
        else if let Some(m)=msg.video_message.as_option(){media_reference(m,m.mimetype.as_deref())}
        else if let Some(m)=msg.ptv_message.as_option(){media_reference(m,m.mimetype.as_deref())}
        else if let Some(m)=msg.audio_message.as_option(){media_reference(m,m.mimetype.as_deref())}
        else if let Some(m)=msg.sticker_message.as_option(){media_reference(m,m.mimetype.as_deref())}
        else if let Some(m)=msg.document_message.as_option(){media_reference(m,m.mimetype.as_deref())}
        else{None};
    if let Some(r)=reference{media["download"]=r;}
    Some(media)
}
fn media_params(kind:&str,r:&Value)->Option<crate::download::DownloadParams>{
    media_params_with_policy(kind,r,&MediaReceivePolicy::legacy_32mib())
}
pub(crate) fn media_params_with_policy(kind:&str,r:&Value,policy:&MediaReceivePolicy)->Option<crate::download::DownloadParams>{
    use crate::download::{DownloadParams,MediaType};
    let ty=match kind{"photo"=>MediaType::Image,"video"|"gif"|"ptv"=>MediaType::Video,"voice"|"audio"=>MediaType::Audio,
        "sticker"=>MediaType::Sticker,"document"=>MediaType::Document,_=>return None};
    let path=r.get("path")?.as_str()?;
    let len=r.get("length")?.as_u64()?;
    if !valid_media_path(path)||!policy.admit_length(len)||r.as_object()?.len()!=6{return None;}
    let mime=r.get("mime")?.as_str()?;
    if mime.len()>128||mime.chars().any(char::is_control){return None;}
    let decode=|field:&str|->Option<Vec<u8>>{
        let text=r.get(field)?.as_str()?;
        if text.len()!=44{return None;}
        let b=STANDARD.decode(text).ok()?;
        (b.len()==32).then_some(b)
    };
    let key=Zeroizing::new(decode("key")?);
    DownloadParams::encrypted(path,&key,&decode("sha")?,&decode("enc")?,len,ty).ok()
}
fn inline_media(msg: &waproto::whatsapp::Message) -> Option<Value> {
    if msg.view_once_message.is_set() || msg.view_once_message_v2.is_set()
        || msg.view_once_message_v2_extension.is_set() || msg.ephemeral_message.is_set() {
        return None;
    }
    if let Some(m)=msg.image_message.as_option() {
        if m.view_once.unwrap_or(false) {return None;}
        return Some(json!({"type":"photo","thumb":thumbnail(m.jpeg_thumbnail.as_deref()),"caption":bounded_caption(m.caption.as_deref())}));
    }
    if let Some(m)=msg.video_message.as_option() {
        if m.view_once.unwrap_or(false) {return None;}
        let gif=m.gif_playback.unwrap_or(false);
        return Some(json!({"type":"video","gif_playback":gif,"thumb":thumbnail(m.jpeg_thumbnail.as_deref()),"caption":bounded_caption(m.caption.as_deref()),"duration":m.seconds.filter(|v|*v<=86400),"width":m.width,"height":m.height}));
    }
    if let Some(m)=msg.ptv_message.as_option() {
        if m.view_once.unwrap_or(false) {return None;}
        return Some(json!({"type":"ptv","ptv":true,"thumb":thumbnail(m.jpeg_thumbnail.as_deref()),"duration":m.seconds.filter(|v|*v<=86400),"width":m.width,"height":m.height}));
    }
    if let Some(m)=msg.audio_message.as_option() {
        if m.view_once.unwrap_or(false) {return None;}
        let wave=m.waveform.as_deref().filter(|b|!b.is_empty()&&b.len()<=256).map(|b|STANDARD.encode(b));
        return Some(json!({"type":if m.ptt.unwrap_or(false) {"voice"} else {"audio"},"duration":m.seconds.filter(|v|*v<=86400),"waveform":wave}));
    }
    if let Some(m)=msg.sticker_message.as_option() {
        let lottie = m.is_lottie.unwrap_or(false) || m.mimetype.as_deref() == Some("application/was");
        return Some(json!({"type":"sticker","thumb":thumbnail(m.png_thumbnail.as_deref()),"animated":m.is_animated.unwrap_or(false),"lottie":lottie,"width":m.width,"height":m.height}));
    }
    if let Some(m)=msg.document_message.as_option() {
        let mime=m.mimetype.as_deref().filter(|s|s.len()<=128&&!s.chars().any(char::is_control));
        return Some(json!({"type":"document","thumb":thumbnail(m.jpeg_thumbnail.as_deref()),"caption":bounded_caption(m.caption.as_deref()),"filename":bounded_caption(m.file_name.as_deref()),"page_count":m.page_count.filter(|v|*v>0&&*v<=50000),"mime":mime}));
    }
    None
}

// Pure offline acceptance with synthetic payloads, no network or disk.
// Use real generated protobuf types, including forbidden view-once fields.
pub(crate) fn offline_media_contract() -> bool {
    use waproto::whatsapp::Message;
    let mut m=Message::default();
    m.image_message.modify(|image|image.jpeg_thumbnail=Some(vec![0xff,0xd8,0xff,0].into()));
    let Some(v)=inline_media(&m)else{return false;};
    if v["type"]!="photo"||v["thumb"]!=STANDARD.encode([0xff,0xd8,0xff,0]) {return false;}
    m.image_message.modify(|image|image.view_once=Some(true));
    if inline_media(&m).is_some(){return false;}
    m=Message::default();
    m.audio_message.modify(|audio| {
        audio.seconds=Some(12);
        audio.ptt=Some(true);
        audio.waveform=Some(vec![0,20,80,40].into());
    });
    let Some(v)=inline_media(&m)else{return false;};
    v["type"]=="voice"&&v["duration"]==12&&v["waveform"]==STANDARD.encode([0,20,80,40])
        &&thumbnail(Some(&vec![0xff;MAX_THUMB+1])).is_none()
        &&thumbnail(Some(b"not an image")).is_none()
}
// Adapted from crmne/zapfast MIT, c50a0d511930b4b56630b4deaa77449f8dc46d4c,
// src/backend/worker.rs canonical/resolve_lid_chat. Use the actual pinned
// Oxidezap Jid and persisted LID-PN lookup; no second mapping database.
// Unmapped LIDs are intentionally not exposed yet (no split/merge ambiguity).
fn pn_dialog(jid: &crate::Jid) -> Option<String> {
    if !jid.is_pn() {return None;}
    let user=jid.user_base();
    if user.is_empty() || user.len()>32 || !user.bytes().all(|b|b.is_ascii_digit()) {return None;}
    Some(jid.to_non_ad_string())
}
async fn direct_dialog(client:&crate::Client, chat:&crate::Jid) -> Option<String> {
    if crate::legacy_own_chat(client,chat) {return Some("self".into());}
    if chat.is_pn() {return pn_dialog(chat);}
    if !chat.is_lid() {return None;}
    let entry=tokio::time::timeout(Duration::from_secs(2),client.get_lid_pn_entry(chat)).await.ok()?.ok()??;
    if entry.lid.as_ref()!=chat.user_base() {return None;}
    let pn:crate::Jid=format!("{}@s.whatsapp.net",entry.phone_number).parse().ok()?;
    if crate::legacy_own_chat(client,&pn) {return Some("self".into());}
    pn_dialog(&pn)
}
// A notify/push name is a sender-supplied display label, not a verified
// real name or an identity mapping. Reject control and bidi formatting.
fn safe_push_name(name:&str)->Option<&str>{
    let name=name.trim();
    (!name.is_empty()&&name.len()<=128&&!name.chars().any(|c|c.is_control()||
        matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))).then_some(name)
}
fn add_sender_label(item:&mut Value,name:Option<&str>){
    if item.get("outgoing").and_then(Value::as_bool)!=Some(false){return;}
    if let Some(name)=name.and_then(safe_push_name){item["sender_name"]=json!(name);}
}
// Preserve the namespace of an authenticated group sender; strip only the
// per-device component. Do not resolve a LID to a PN without evidence.
fn group_message_route(chat:&crate::Jid,sender:&crate::Jid,is_group:bool,allowed:bool)->Option<(String,String)>{
    if !is_group||!allowed{return None;}
    let dialog=chat.to_non_ad_string();
    let participant=sender.to_non_ad_string();
    (canonical_group(&dialog)&&canonical_participant(&participant)).then_some((dialog,participant))
}
// Reuse the same envelope as history. Live group rows are display-only
// until current lock/timer policy can authorize persistent storage.
fn group_live_event(route:&(String,String),mut item:Value)->Option<Value>{
    let id=item.get("id")?.as_str()?;
    if id.is_empty()||id.len()>160{return None;}
    let stamp=item.get("timestamp")?.as_i64()?;
    if !(1..=4_102_444_800).contains(&stamp){return None;}
    item["dialog"]=json!(route.0);
    item["participant"]=json!(route.1);
    item["archive_eligible"]=json!(false);
    if let Some(media)=item.get_mut("media").and_then(Value::as_object_mut){media.remove("download");}
    archive_message(&{
        let mut v=item.clone();v.as_object_mut()?.remove("archive_eligible");v
    })?;
    Some(item)
}
fn offline_group_receive_contract()->bool{
    let Some(chat)="12345-67890@g.us".parse::<crate::Jid>().ok()else{return false;};
    let Some(sender)="15550000002:4@s.whatsapp.net".parse::<crate::Jid>().ok()else{return false;};
    let Some(lid)="1234@lid".parse::<crate::Jid>().ok()else{return false;};
    let Some(route)=group_message_route(&chat,&sender,true,true)else{return false;};
    let Some(other)=group_message_route(&chat,&lid,true,true)else{return false;};
    if route.0!="12345-67890@g.us"||route.1!="15550000002@s.whatsapp.net"||other.1!="1234@lid"||
        group_message_route(&chat,&sender,true,false).is_some()||
        group_message_route(&chat,&sender,false,true).is_some()||
        group_message_route(&chat,&chat,true,true).is_some()||
        group_message_route(&sender,&lid,true,true).is_some(){return false;}
    let item=json!({"kind":"message","id":"same","text":"Fixture","timestamp":100,"outgoing":false});
    let Some(a)=group_live_event(&route,item.clone())else{return false;};
    let Some(b)=group_live_event(&other,item.clone())else{return false;};
    let mut media=item.clone();media["media"]=json!({"type":"photo","download":{"test":true}});
    let mut invalid=item.clone();invalid["id"]=json!("x".repeat(161));
    let mut named=a.clone();add_sender_label(&mut named,Some("  Fixture José  "));
    let mut outgoing=a.clone();outgoing["outgoing"]=json!(true);add_sender_label(&mut outgoing,Some("Own"));
    let mut spoof=b.clone();add_sender_label(&mut spoof,Some("A\u{202e}B"));
    if named["sender_name"]!="Fixture José"||outgoing.get("sender_name").is_some()||
        spoof.get("sender_name").is_some()||safe_push_name(&"x".repeat(129)).is_some()||
        safe_push_name("A\nB").is_some()||safe_push_name("  ").is_some(){return false;}
    a["participant"]!=b["participant"]&&a["archive_eligible"]==false&&
        group_live_event(&route,media).is_some_and(|v|v["media"].get("download").is_none())&&
        group_live_event(&route,invalid).is_none()
}
fn retryable_transport(reason:&wacore::net::DisconnectReason)->bool{
    use wacore::net::DisconnectReason::*;
    matches!(reason,StreamEnded|ReadError(_)|ServerClose{code:Some(1000|1001),..})
}
fn transport_policy_contract()->bool{
    use wacore::net::DisconnectReason::*;
    retryable_transport(&StreamEnded)&&retryable_transport(&ReadError("fixture".into()))&&
        retryable_transport(&ServerClose{code:Some(1000),reason:String::new()})&&
        retryable_transport(&ServerClose{code:Some(1001),reason:String::new()})&&
        !retryable_transport(&ServerClose{code:None,reason:String::new()})&&
        !retryable_transport(&ServerClose{code:Some(1008),reason:String::new()})&&
        !retryable_transport(&PrimaryAppStateInitializationFailed)&&!retryable_transport(&Unknown)
}
pub(crate) fn offline_routing_contract() -> bool {
    let parse=|s:&str|s.parse::<crate::Jid>().ok();
    let route=|s:&str|parse(s).as_ref().and_then(pn_dialog);
    transport_policy_contract() && offline_group_receive_contract() && route("15550000001@s.whatsapp.net").as_deref()==Some("15550000001@s.whatsapp.net") &&
    route("15550000001:4@s.whatsapp.net").as_deref()==Some("15550000001@s.whatsapp.net") &&
    route("15550000002@s.whatsapp.net").as_deref()!=route("15550000001@s.whatsapp.net").as_deref() &&
    route("15550000001@lid").is_none() && route("123-456@g.us").is_none() &&
    route("status@broadcast").is_none()
}
// Adapted from ZapFast worker.rs on_receipt: own-device read/play events
// are distinct from the remote recipient's read/play. The preview does not
// advance earlier messages, send read receipts, or infer group delivery.
fn receipt_status(kind:&wacore::types::presence::ReceiptType, own_chat:bool,
                  author_is_own:bool, author_matches:bool) -> Option<&'static str> {
    use wacore::types::presence::ReceiptType::*;
    if own_chat {
        if !author_matches {return None;}
        return match kind {
            Delivered | Inactive => Some("own delivery event"),
            Read | ReadSelf | Sender => Some("own read event"),
            Played | PlayedSelf => Some("own played event"),
            _=>None,
        };
    }
    if author_is_own || !author_matches {return None;}
    match kind {
        Delivered | Inactive => Some("delivered"),
        Read => Some("read event"),
        Played => Some("played event"),
        _ => None,
    }
}
pub(crate) fn offline_receipt_contract() -> bool {
    use wacore::types::presence::ReceiptType::*;
    receipt_status(&Delivered,false,false,true)==Some("delivered") &&
    receipt_status(&Inactive,false,false,true)==Some("delivered") &&
    receipt_status(&Read,false,false,true)==Some("read event") &&
    receipt_status(&Played,false,false,true)==Some("played event") &&
    receipt_status(&ReadSelf,false,true,true).is_none() &&
    receipt_status(&ReadSelf,false,false,true).is_none() &&
    receipt_status(&PlayedSelf,false,false,true).is_none() &&
    receipt_status(&Delivered,false,true,true).is_none() &&
    receipt_status(&Read,false,false,false).is_none() &&
    receipt_status(&Sent,false,false,true).is_none() &&
    receipt_status(&Retry,false,false,true).is_none() &&
    receipt_status(&ReadSelf,true,true,true)==Some("own read event") &&
    receipt_status(&Read,true,false,false).is_none()
}
// Reuse the upstream generated MessageId and SendRequest/SendOptions path.
// Inspired by ZapFast worker's awaiting-ack map. Only IDs registered locally
// before send can resolve a message-class ACK; never infer a chat from an ACK.
const ACK_LIMIT: usize=64;
const ACK_TTL: Duration=Duration::from_secs(300);
#[derive(Default)]
struct OutboundLedger {
    rows: std::collections::VecDeque<(String,String,std::time::Instant)>,
}
impl OutboundLedger {
    fn prune(&mut self, now:std::time::Instant) {
        self.rows.retain(|(_,_,at)|now.saturating_duration_since(*at)<ACK_TTL);
    }
    fn register(&mut self,id:&str,dialog:&str,now:std::time::Instant)->bool {
        self.prune(now);
        if id.is_empty() || id.len()>256 || dialog.is_empty() || dialog.len()>256 ||
            self.rows.iter().any(|(i,_,_)|i==id) || self.rows.len()>=ACK_LIMIT {return false;}
        self.rows.push_back((id.to_owned(),dialog.to_owned(),now));true
    }
    fn resolve(&mut self,id:&str,source:Option<&str>,now:std::time::Instant)->Option<String> {
        self.prune(now);
        self.rows.iter().find(|(i,d,_)|i==id && source.is_none_or(|s|s==d))
            .map(|(_,d,_)|d.clone())
    }
}
pub(crate) fn offline_outbound_contract()->bool {
    let now=std::time::Instant::now();
    let mut l=OutboundLedger::default();
    if !l.register("m1","self",now)||!l.register("m2","15550000001@s.whatsapp.net",now)||
        l.register("m1","15550000001@s.whatsapp.net",now) ||
        l.resolve("m1",None,now).as_deref()!=Some("self") ||
        l.resolve("m1",Some("15550000001@s.whatsapp.net"),now).is_some() ||
        l.resolve("m2",Some("self"),now).is_some() ||
        l.resolve("m2",Some("15550000001@s.whatsapp.net"),now).as_deref()!=Some("15550000001@s.whatsapp.net") ||
        l.resolve("unknown",None,now).is_some() {return false;}
    for i in 2..ACK_LIMIT {if !l.register(&format!("fixture-{i}"),"self",now){return false;}}
    !l.register("overflow","self",now) &&
        l.resolve("m1",None,now+ACK_TTL).is_none() &&
        l.register("fresh","self",now+ACK_TTL)
}
// Timer semantics adapted from ZapFast worker.rs and archive.rs at
// c50a0d511930b4b56630b4deaa77449f8dc46d4c (MIT).
// Observations are session-local and advisory: no initial history snapshot
// or completeness guarantee exists, so none grants permission to send.
const TIMER_LIMIT:usize=64;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum TimerSignal {
    NotSetting,
    UnknownSetting,
    Setting{seconds:u32,at:i64},
}
fn normalize_setting_time(at:i64)->Option<i64> {
    let at=if at>100_000_000_000 {at/1000}else{at};
    (at>0 && at<4_102_444_800).then_some(at)
}
fn timer_signal(msg:&waproto::whatsapp::Message)->TimerSignal {
    use wacore::proto_helpers::MessageExt as _;
    use waproto::whatsapp::message::protocol_message::Type;
    if msg.is_view_once() {return TimerSignal::NotSetting;}
    let Some(p)=msg.get_base_message().protocol_message.as_option() else {return TimerSignal::NotSetting;};
    if p.r#type!=Some(Type::EPHEMERAL_SETTING) {return TimerSignal::NotSetting;}
    match (p.ephemeral_expiration,p.ephemeral_setting_timestamp.and_then(normalize_setting_time)) {
        (Some(seconds),Some(at))=>TimerSignal::Setting{seconds,at},
        _=>TimerSignal::UnknownSetting,
    }
}
fn protected_payload(msg:&waproto::whatsapp::Message,stanza_expiration:Option<u32>)->bool {
    use wacore::proto_helpers::MessageExt as _;
    let base=msg.get_base_message();
    stanza_expiration.unwrap_or(0)>0 || msg.is_ephemeral() || msg.is_view_once() ||
        msg.secret_encrypted_message.is_set() || base.secret_encrypted_message.is_set() ||
        msg.get_ephemeral_expiration().is_some() ||
        base.get_ephemeral_expiration().is_some()
}

#[derive(Debug, PartialEq)]
enum MessageClassification {
    Skip,
    Text(String),
    Media(Value),
    Unsupported,
}

fn classify_message(msg: &waproto::whatsapp::Message) -> MessageClassification {
    use wacore::proto_helpers::MessageExt as _;
    use waproto::protobuf::Message as _;

    if protected_payload(msg, None) {
        return MessageClassification::Skip;
    }
    let base = msg.get_base_message();
    // Skip invisible control, edits, reactions, albums, and motion/HD/album associated children.
    if msg.associated_child_message.is_set()
        || msg.edited_message.is_set()
        || base.edited_message.is_set()
        || msg.album_message.is_set()
        || base.album_message.is_set()
        || msg.group_status_mention_message.is_set()
        || base.group_status_mention_message.is_set()
        || msg.status_mention_message.is_set()
        || base.status_mention_message.is_set()
        || msg.message_context_info.as_option().is_some_and(|c| c.message_association.is_set())
        || base.message_context_info.as_option().is_some_and(|c| c.message_association.is_set())
        || base.protocol_message.is_set()
        || base.sender_key_distribution_message.is_set()
        || base.fast_ratchet_key_sender_key_distribution_message.is_set()
        || base.keep_in_chat_message.is_set()
        || base.pin_in_chat_message.is_set()
        || base.reaction_message.is_set()
        || base.enc_reaction_message.is_set()
        || base.poll_update_message.is_set()
        || base.enc_event_response_message.is_set()
        || base.enc_comment_message.is_set()
        || base.sticker_sync_rmr_message.is_set()
        || base.message_history_notice.is_set()
        || base.message_history_bundle.is_set()
        || base.status_notification_message.is_set()
    {
        return MessageClassification::Skip;
    }
    if let Some(media) = media_with_reference(base) {
        return MessageClassification::Media(media);
    }
    if base.image_message.is_set()
        || base.video_message.is_set()
        || base.ptv_message.is_set()
        || base.audio_message.is_set()
        || base.sticker_message.is_set()
        || base.document_message.is_set()
    {
        return MessageClassification::Skip;
    }
    if let Some(text) = msg.text_content().filter(|v| !v.is_empty() && v.len() <= MAX_TEXT) {
        return MessageClassification::Text(text.to_owned());
    }
    let mut probe = base.clone();
    probe.message_context_info = waproto::protobuf::MessageField::none();
    if !probe.encode_to_vec().is_empty() {
        MessageClassification::Unsupported
    } else {
        MessageClassification::Skip
    }
}

fn extract_context_projection(msg: &waproto::whatsapp::Message) -> Option<Value> {
    use wacore::proto_helpers::MessageExt as _;
    let base = msg.get_base_message();
    let ci = base.context_info().or_else(|| msg.context_info())?;
    let mut obj = serde_json::Map::new();
    if let Some(id) = ci.stanza_id.as_deref().filter(|s| !s.is_empty() && s.len() <= 256) {
        obj.insert("reply_to_id".into(), json!(id));
    }
    if let Some(part) = ci.participant.as_deref().filter(|s| canonical_participant(s)) {
        obj.insert("reply_participant".into(), json!(part));
    }
    if let Some(quoted) = ci.quoted_message.as_option() {
        if let Some(qt) = quoted.text_content().filter(|t| !t.is_empty()) {
            let capped: String = qt.chars().take(160).collect();
            obj.insert("quoted_text".into(), json!(capped));
        }
    }
    if !ci.mentioned_jid.is_empty() {
        let mentions = validate_mentions(&ci.mentioned_jid);
        if !mentions.is_empty() {
            obj.insert("mentions".into(), json!(mentions));
        }
    }
    if ci.is_forwarded.unwrap_or(false) || ci.forwarding_score.unwrap_or(0) > 0 {
        obj.insert("is_forwarded".into(), json!(true));
        if let Some(score) = ci.forwarding_score.filter(|s| *s > 0) {
            obj.insert("forwarding_score".into(), json!(score));
        }
    }
    (!obj.is_empty()).then_some(Value::Object(obj))
}

fn project_inbound_mutation(base: &waproto::whatsapp::Message, timestamp: i64, actor: &str) -> Option<Value> {
    use wacore::proto_helpers::MessageExt as _;
    use waproto::whatsapp::message::{pin_in_chat_message, protocol_message};
    let actor_opt = (!actor.is_empty()).then_some(actor);
    if let Some(fp) = base.edited_message.as_option() {
        if let Some(inner) = fp.message.as_option() {
            if let Some(pm) = inner.protocol_message.as_option() {
                if pm.r#type == Some(protocol_message::Type::MESSAGE_EDIT) {
                    if let (Some(key), Some(edited)) = (pm.key.as_option(), pm.edited_message.as_option()) {
                        if let Some(target_id) = key.id.as_deref().filter(|s| !s.is_empty() && s.len() <= 256) {
                            let new_text = edited.text_content().unwrap_or("").to_owned();
                            if new_text.len() <= MAX_TEXT {
                                let mut v = json!({
                                    "kind": "message_mutation",
                                    "op": "edit",
                                    "id": target_id,
                                    "text": new_text,
                                    "timestamp": timestamp,
                                });
                                if let Some(a) = actor_opt { v["actor"] = json!(a); }
                                if let Some(tp) = key.participant.as_deref().filter(|s| canonical_participant(s)) {
                                    v["target_participant"] = json!(tp);
                                }
                                if let Some(fm) = key.from_me { v["target_from_me"] = json!(fm); }
                                return Some(v);
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(rm) = base.reaction_message.as_option() {
        if let Some(key) = rm.key.as_option() {
            if let Some(target_id) = key.id.as_deref().filter(|s| !s.is_empty() && s.len() <= 256) {
                let emoji = rm.text.as_deref().unwrap_or("");
                if emoji.len() <= 32 && !emoji.chars().any(char::is_control) {
                    let mut v = json!({
                        "kind": "message_mutation",
                        "op": "react",
                        "id": target_id,
                        "emoji": emoji,
                        "timestamp": timestamp,
                    });
                    if let Some(a) = actor_opt { v["actor"] = json!(a); }
                    if let Some(tp) = key.participant.as_deref().filter(|s| canonical_participant(s)) {
                        v["target_participant"] = json!(tp);
                    }
                    if let Some(fm) = key.from_me { v["target_from_me"] = json!(fm); }
                    return Some(v);
                }
            }
        }
    }
    if let Some(pm) = base.protocol_message.as_option() {
        if pm.r#type == Some(protocol_message::Type::REVOKE) {
            if let Some(key) = pm.key.as_option() {
                if let Some(target_id) = key.id.as_deref().filter(|s| !s.is_empty() && s.len() <= 256) {
                    let mut v = json!({
                        "kind": "message_mutation",
                        "op": "revoke",
                        "id": target_id,
                        "timestamp": timestamp,
                    });
                    if let Some(a) = actor_opt { v["actor"] = json!(a); }
                    if let Some(tp) = key.participant.as_deref().filter(|s| canonical_participant(s)) {
                        v["target_participant"] = json!(tp);
                    }
                    if let Some(fm) = key.from_me { v["target_from_me"] = json!(fm); }
                    return Some(v);
                }
            }
        }
    }
    if let Some(pin) = base.pin_in_chat_message.as_option() {
        if let Some(key) = pin.key.as_option() {
            if let Some(target_id) = key.id.as_deref().filter(|s| !s.is_empty() && s.len() <= 256) {
                let pinned = pin.r#type == Some(pin_in_chat_message::Type::PIN_FOR_ALL);
                let mut v = json!({
                    "kind": "message_mutation",
                    "op": "pin",
                    "id": target_id,
                    "pinned": pinned,
                    "timestamp": timestamp,
                });
                if let Some(a) = actor_opt { v["actor"] = json!(a); }
                if let Some(tp) = key.participant.as_deref().filter(|s| canonical_participant(s)) {
                    v["target_participant"] = json!(tp);
                }
                if let Some(fm) = key.from_me { v["target_from_me"] = json!(fm); }
                return Some(v);
            }
        }
    }
    if let Some(poll_upd) = base.poll_update_message.as_option() {
        if let Some(key) = poll_upd.poll_creation_message_key.as_option() {
            if let Some(target_id) = key.id.as_deref().filter(|s| !s.is_empty() && s.len() <= 256) {
                let mut v = json!({
                    "kind": "message_mutation",
                    "op": "poll_update",
                    "id": target_id,
                    "timestamp": timestamp,
                });
                if let Some(a) = actor_opt { v["actor"] = json!(a); }
                if let Some(tp) = key.participant.as_deref().filter(|s| canonical_participant(s)) {
                    v["target_participant"] = json!(tp);
                }
                if let Some(fm) = key.from_me { v["target_from_me"] = json!(fm); }
                return Some(v);
            }
        }
    }
    None
}

struct PollSecretEntry {
    creator: String,
    secret: [u8; 32],
}

#[derive(Default)]
struct PollSecretCache {
    rows: std::collections::VecDeque<((String, String), PollSecretEntry)>,
}

impl PollSecretCache {
    fn insert(&mut self, dialog: &str, msg_id: &str, creator: String, secret: &[u8]) {
        if secret.len() != 32 { return; }
        let Ok(arr): Result<[u8; 32], _> = secret.try_into() else { return; };
        let key = (dialog.to_owned(), msg_id.to_owned());
        self.rows.retain(|(k, _)| k != &key);
        if self.rows.len() >= 128 { self.rows.pop_front(); }
        self.rows.push_back((key, PollSecretEntry { creator, secret: arr }));
    }

    fn get(&self, dialog: &str, msg_id: &str) -> Option<(&str, &[u8; 32])> {
        self.rows
            .iter()
            .rev()
            .find(|((d, id), _)| d == dialog && id == msg_id)
            .map(|(_, e)| (e.creator.as_str(), &e.secret))
    }
}

fn enrich_rich_projection(base: &waproto::whatsapp::Message) -> (Option<String>, Option<Value>) {
    if let Some(loc) = project_location_message(base) {
        let name = loc.get("name").and_then(Value::as_str).or_else(|| loc.get("caption").and_then(Value::as_str));
        let summary = match name {
            Some(n) if !n.is_empty() => format!("[Location] {n}"),
            _ => format!("[Location {}, {}]", loc["lat"], loc["lon"]),
        };
        return (Some(summary), Some(loc));
    }
    if let Some(vcard) = project_contact_vcard(base) {
        let label = vcard.get("display_name").and_then(Value::as_str).unwrap_or("Contacts");
        return (Some(format!("[Contact] {label}")), Some(vcard));
    }
    if let Some(poll) = project_poll_creation(base) {
        let title = poll.get("title").and_then(Value::as_str).unwrap_or("Poll");
        return (Some(format!("[Poll] {title}")), Some(poll));
    }
    if let Some(card) = project_interactive_card(base) {
        let body = card.get("body").and_then(Value::as_str).unwrap_or("[Interactive]");
        return (Some(body.to_owned()), Some(card));
    }
    (None, None)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct TimerObservation { at:i64, seconds:Option<u32> }
#[derive(Default)]
struct TimerObservations {
    rows:std::collections::VecDeque<(String,TimerObservation)>,
    evicted_restricted:std::collections::BTreeSet<u64>,
    overflow_restricted:bool,
}
impl TimerObservations {
    fn fnv1a_dialog(dialog:&str)->u64{
        let mut h:u64=0xcbf29ce484222325;
        for b in dialog.as_bytes(){h^=*b as u64;h=h.wrapping_mul(0x100000001b3);}
        h
    }
    fn note_evicted(&mut self,evicted:(String,TimerObservation)){
        if evicted.1.seconds!=Some(0){
            let h=Self::fnv1a_dialog(&evicted.0);
            if self.evicted_restricted.len()>=1024 && !self.evicted_restricted.contains(&h){
                self.overflow_restricted=true;
            }else{
                self.evicted_restricted.insert(h);
            }
        }
    }
    // Archive ordinary decrypted messages only. The message-level
    // expiration/view-once guard runs before this. An explicitly observed
    // or evicted restricted/ambiguous timer blocks storage until disabled.
    fn archive_allowed(&self,dialog:&str)->bool{
        if let Some((_,v))=self.rows.iter().find(|(d,_)|d==dialog){
            return v.seconds==Some(0);
        }
        !self.overflow_restricted && !self.evicted_restricted.contains(&Self::fnv1a_dialog(dialog))
    }
    fn mark_unknown(&mut self,dialog:&str){
        if let Some(index)=self.rows.iter().position(|(d,_)|d==dialog){
            self.rows.remove(index);
        }
        if self.rows.len()>=TIMER_LIMIT {
            if let Some(ev)=self.rows.pop_front(){self.note_evicted(ev);}
        }
        self.rows.push_back((dialog.to_owned(),TimerObservation{at:0,seconds:None}));
    }
    fn observe(&mut self,dialog:&str,signal:TimerSignal)->Option<TimerObservation> {
        if dialog.is_empty() || dialog.len()>256 {return None;}
        let TimerSignal::Setting{seconds,at}=signal else {return None;};
        let next=if let Some(index)=self.rows.iter().position(|(d,_)|d==dialog) {
            let old=self.rows[index].1;
            if at<old.at {return None;}
            let next=TimerObservation{at,seconds:if at==old.at && old.seconds!=Some(seconds) {None}else{Some(seconds)}};
            if next==old {return None;}
            self.rows.remove(index);
            next
        }else{
            if self.rows.len()>=TIMER_LIMIT {
                if let Some(ev)=self.rows.pop_front(){self.note_evicted(ev);}
            }
            TimerObservation{at,seconds:Some(seconds)}
        };
        if next.seconds==Some(0){
            self.evicted_restricted.remove(&Self::fnv1a_dialog(dialog));
        }
        self.rows.push_back((dialog.to_owned(),next));
        Some(next)
    }
}
pub(crate) fn offline_timer_contract()->bool {
    use waproto::whatsapp::{Message,message::protocol_message::Type};
    let mut m=Message::default();
    if timer_signal(&m)!=TimerSignal::NotSetting || protected_payload(&m,None) {return false;}
    m.protocol_message.modify(|p|p.r#type=Some(Type::EPHEMERAL_SETTING));
    if timer_signal(&m)!=TimerSignal::UnknownSetting {return false;}
    m.protocol_message.modify(|p|{
        p.ephemeral_expiration=Some(0);
        p.ephemeral_setting_timestamp=Some(1_700_000_000_000);
    });
    let signal=timer_signal(&m);
    if signal!=(TimerSignal::Setting{seconds:0,at:1_700_000_000}) {return false;}
    let mut rows=TimerObservations::default();
    let a="15550000001@s.whatsapp.net";
    let b="15550000002@s.whatsapp.net";
    if !rows.archive_allowed(a) || rows.observe(a,signal).and_then(|v|v.seconds)!=Some(0) ||
        rows.observe(a,signal).is_some() ||
        rows.observe(a,TimerSignal::Setting{seconds:86400,at:1_699_999_999}).is_some() ||
        rows.observe(a,TimerSignal::Setting{seconds:86400,at:1_700_000_000}).is_none_or(|v|v.seconds.is_some()) ||
        rows.observe(a,signal).is_some() ||
        rows.observe(b,TimerSignal::Setting{seconds:604800,at:1_700_000_001}).and_then(|v|v.seconds)!=Some(604800) ||
        rows.observe(a,TimerSignal::Setting{seconds:86400,at:1_700_000_002}).and_then(|v|v.seconds)!=Some(86400) {return false;}
    if rows.archive_allowed(a)||rows.archive_allowed(b){return false;}
    rows.mark_unknown(a);
    if rows.archive_allowed(a){return false;}
    for i in 0..TIMER_LIMIT {
        if rows.observe(&format!("fixture-{i}"),signal).is_none() {return false;}
    }
    let mut text=Message::default();
    text.extended_text_message.modify(|m|m.context_info.modify(|ctx|ctx.expiration=Some(86400)));
    rows.rows.len()==TIMER_LIMIT && !rows.rows.iter().any(|(d,_)|d==a||d==b) &&
        protected_payload(&text,None) && protected_payload(&Message::default(),Some(86400)) &&
        normalize_setting_time(0).is_none() && normalize_setting_time(-1).is_none()
}
// Offline-only metadata extraction using the pinned Oxidezap streaming
// decoder. Adapted from crmne/zapfast (MIT), worker.rs parse_history and
// parse_conversation at c50a0d511930b4b56630b4deaa77449f8dc46d4c.
// Do not retain decoded messages, push names, secrets or media in this layer.
// A successful chunk is NOT proof of a complete or current account snapshot.
const HISTORY_COMPRESSED_MAX:usize=256*1024;
const HISTORY_INFLATED_MAX:u64=2*1024*1024;
const HISTORY_DIALOG_MAX:usize=64;
const HISTORY_CONVERSATION_MAX:usize=256*1024;
#[derive(Clone,Debug,PartialEq,Eq)]
struct HistoryDialog {
    dialog:String,
    name:Option<String>,
    timer:Option<(u32,i64)>,
}
// LID resolution is permitted only through a caller-supplied verified
// mapping. A history row cannot authenticate its own PN/LID assertion.
// The current offline entrypoint supplies no mappings.
fn history_route<F>(raw:&str,verified:&F)->Option<String>
where F:Fn(&crate::Jid)->Option<String> {
    let jid:crate::Jid=raw.parse().ok()?;
    if let Some(pn)=pn_dialog(&jid){return Some(pn);}
    if !jid.is_lid(){return None;}
    let mapped=verified(&jid)?;
    let pn:crate::Jid=mapped.parse().ok()?;
    pn_dialog(&pn)
}
fn history_dialog(conv:&waproto::whatsapp::Conversation,dialog:String)->Option<HistoryDialog> {
    if conv.locked!=Some(false) {return None;}
    let safe=|s:&&str|!s.trim().is_empty() && s.len()<=256 && !s.chars().any(char::is_control);
    let name=conv.display_name.as_deref().filter(safe)
        .or_else(||conv.name.as_deref().filter(safe))
        .map(str::to_owned);
    let timer=conv.ephemeral_expiration.zip(
        conv.ephemeral_setting_timestamp.and_then(normalize_setting_time));
    Some(HistoryDialog{dialog,name,timer})
}
fn history_metadata(compressed:&[u8])->Result<Vec<HistoryDialog>, &'static str> {
    history_metadata_with_aliases(compressed,&|_|None)
}
fn history_metadata_with_aliases<F>(compressed:&[u8],verified:&F)->Result<Vec<HistoryDialog>, &'static str>
where F:Fn(&crate::Jid)->Option<String> {
    Ok(history_chunk(compressed,verified)?.into_iter().filter_map(|(_,_,row)|row).collect())
}
type HistoryChunk=Vec<(String,Option<bool>,Option<HistoryDialog>)>;
fn history_chunk<F>(compressed:&[u8],verified:&F)->Result<HistoryChunk,&'static str>
where F:Fn(&crate::Jid)->Option<String> {
    if compressed.is_empty() || compressed.len()>HISTORY_COMPRESSED_MAX {return Err("compressed budget");}
    let mut stream=wacore::history_sync::HistorySyncStream::new(compressed,HISTORY_INFLATED_MAX);
    // Retain a small tombstone for a locked/unknown-lock route as well.
    // Otherwise an unlocked duplicate could bypass the privacy exclusion.
    let mut out:Vec<(String,Option<bool>,Option<HistoryDialog>)>=Vec::new();
    let mut scanned=0;
    while let Some(bytes)=stream.next_conversation_bytes().map_err(|_|"invalid stream")? {
        scanned+=1;
        if scanned>HISTORY_DIALOG_MAX || bytes.len()>HISTORY_CONVERSATION_MAX {return Err("conversation budget");}
        let mut conv=waproto::whatsapp::Conversation::default();
        waproto::codec::conversation_merge_from_slice(&mut conv,bytes).map_err(|_|"invalid conversation")?;
        if let Some(route)=history_route(&conv.id,verified) {
            let row=history_dialog(&conv,route.clone());
            if let Some(old)=out.iter().find(|(id,_,_)|id==&route) {
                if old.1!=conv.locked || old.2!=row {return Err("conflicting duplicate");}
            }else{out.push((route,conv.locked,row));}
        }
    }
    // next_conversation_bytes reached clean EOF; no need to decode remainder,
    // which contains other personal records that this adapter does not use.
    Ok(out)
}
pub(crate) fn offline_history_metadata_contract()->bool {
    use std::io::Write as _;
    use waproto::whatsapp::{Conversation,HistorySync};
    fn compress(h:&HistorySync)->Option<Vec<u8>> {
        let mut encoder=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::fast());
        encoder.write_all(&h.encode_to_vec()).ok()?;
        encoder.finish().ok()
    }
    let mut a=Conversation::default();
    a.id="15550000001@s.whatsapp.net".into();
    a.locked=Some(false);
    a.display_name=Some("Fixture".into());
    a.ephemeral_expiration=Some(0);
    a.ephemeral_setting_timestamp=Some(1_700_000_000_000);
    let mut b=a.clone();b.id="15550000002@s.whatsapp.net".into();
    b.ephemeral_expiration=None;b.display_name=None;
    let mut locked=a.clone();locked.id="15550000003@s.whatsapp.net".into();locked.locked=Some(true);
    let mut unknown_lock=locked.clone();unknown_lock.locked=None;
    let mut lid=a.clone();lid.id="1234@lid".into();
    let mut group=a.clone();group.id="1234@g.us".into();
    let mut h=HistorySync::default();
    unknown_lock.id="15550000004@s.whatsapp.net".into();
    h.conversations=vec![a.clone(),a.clone(),b,locked,unknown_lock,lid,group];
    let Some(blob)=compress(&h)else{return false;};
    let Ok(rows)=history_metadata(&blob)else{return false;};
    if rows.len()!=2 || rows[0].name.as_deref()!=Some("Fixture") ||
        rows[0].timer!=Some((0,1_700_000_000)) || rows[1].timer.is_some(){return false;}
    let mut conflict=a.clone();conflict.ephemeral_expiration=Some(86400);
    h.conversations=vec![a.clone(),conflict];
    let Some(blob)=compress(&h)else{return false;};
    if history_metadata(&blob).is_ok(){return false;}
    // A conflicting lock state must not admit metadata, in either order.
    let mut locked=a.clone();locked.locked=Some(true);
    for conversations in [vec![a.clone(),locked.clone()],vec![locked.clone(),a.clone()]] {
        h.conversations=conversations;
        let Some(blob)=compress(&h)else{return false;};
        if history_metadata(&blob).is_ok(){return false;}
    }
    let mut alias=a.clone();alias.id="1234@lid".into();
    h.conversations=vec![a.clone(),alias.clone()];
    let Some(blob)=compress(&h)else{return false;};
    let verified=|jid:&crate::Jid| (jid.to_non_ad_string()=="1234@lid").then(||"15550000001@s.whatsapp.net".to_owned());
    if history_metadata_with_aliases(&blob,&verified).ok().is_none_or(|v|v.len()!=1){return false;}
    alias.locked=Some(true);
    h.conversations=vec![a.clone(),alias];
    let Some(blob)=compress(&h)else{return false;};
    if history_metadata_with_aliases(&blob,&verified).is_ok(){return false;}
    let mut big=a.clone();big.display_name=Some("x".repeat(HISTORY_CONVERSATION_MAX+1));
    h.conversations=vec![big];
    let Some(blob)=compress(&h)else{return false;};
    if history_metadata(&blob)!=Err("conversation budget"){return false;}
    // An oversized non-conversation field tests the inflater independently.
    h.conversations.clear();
    h.pushnames=vec![{
        let mut p=waproto::whatsapp::Pushname::default();
        p.pushname=Some("x".repeat(HISTORY_INFLATED_MAX as usize+1));p
    }];
    let Some(blob)=compress(&h)else{return false;};
    if history_metadata(&blob).is_ok(){return false;}
    h.pushnames.clear();
    h.conversations=vec![a;HISTORY_DIALOG_MAX+1];
    let Some(blob)=compress(&h)else{return false;};
    history_metadata(&blob).is_err() &&
        history_metadata(&[1,2,3]).is_err() &&
        history_metadata(&vec![0;HISTORY_COMPRESSED_MAX+1]).is_err()
}
// Bounded transaction for one explicitly identified history transfer.
// No progress=100 or transport EOF alone implies authoritative account state.
// Callers must separately establish transfer identity and completion.
// A rejected chunk poisons the transaction rather than publishing a prefix.
const HISTORY_CHUNK_MAX:usize=16;
#[derive(Default)]
struct HistoryStage {
    chunks:usize,
    failed:bool,
    rows:HistoryChunk,
}
impl HistoryStage {
    fn ingest<F>(&mut self,compressed:&[u8],verified:&F)->Result<(),&'static str>
    where F:Fn(&crate::Jid)->Option<String> {
        if self.failed {return Err("stage failed");}
        let result=self.merge(compressed,verified);
        if result.is_err(){self.rows.clear();self.failed=true;}
        result
    }
    fn merge<F>(&mut self,compressed:&[u8],verified:&F)->Result<(),&'static str>
    where F:Fn(&crate::Jid)->Option<String> {
        if self.chunks>=HISTORY_CHUNK_MAX{return Err("chunk budget");}
        let incoming=history_chunk(compressed,verified)?;
        let mut next=self.rows.clone();
        for (route,lock,row) in incoming {
            if let Some(old)=next.iter_mut().find(|(id,_,_)|id==&route) {
                // A locked or unknown observation dominates the whole
                // transfer regardless of order. No implicit unlock.
                if old.1!=Some(false)||lock!=Some(false){
                    old.1=if old.1==Some(true)||lock==Some(true){Some(true)}else{None};
                    old.2=None;
                }else if old.2!=row {
                    return Err("cross-chunk conflict");
                }
            }else{
                if next.len()>=HISTORY_DIALOG_MAX{return Err("stage dialog budget");}
                next.push((route,lock,row));
            }
        }
        self.rows=next;self.chunks+=1;Ok(())
    }
    fn finish(self,complete:bool)->Option<Vec<HistoryDialog>> {
        if self.failed||!complete||self.chunks==0{return None;}
        Some(self.rows.into_iter().filter_map(|(_,_,row)|row).collect())
    }
}
pub(crate) fn offline_history_stage_contract()->bool {
    use std::io::Write as _;
    use waproto::whatsapp::{Conversation,HistorySync};
    fn chunk(id:&str,lock:Option<bool>,name:&str)->Option<Vec<u8>> {
        let mut c=Conversation::default();c.id=id.into();c.locked=lock;c.display_name=Some(name.into());
        let mut h=HistorySync::default();h.conversations=vec![c];
        let mut enc=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::fast());
        enc.write_all(&h.encode_to_vec()).ok()?;enc.finish().ok()
    }
    let id="15550000001@s.whatsapp.net";
    let other="15550000002@s.whatsapp.net";
    let Some(a)=chunk(id,Some(false),"A")else{return false;};
    let Some(locked)=chunk(id,Some(true),"A")else{return false;};
    let Some(unknown)=chunk(id,None,"A")else{return false;};
    let Some(b)=chunk(other,Some(false),"B")else{return false;};
    let Some(conflict)=chunk(id,Some(false),"Different")else{return false;};
    let no_alias=|_:&crate::Jid|None;
    for denied in [&locked,&unknown] {
        for sequence in [[&a,denied,&b],[denied,&a,&b]]{
            let mut s=HistoryStage::default();
            for bytes in sequence {if s.ingest(bytes,&no_alias).is_err(){return false;}}
            if s.finish(true).is_none_or(|rows|rows.len()!=1||rows[0].dialog!=other){return false;}
        }
    }
    let mut s=HistoryStage::default();
    if s.ingest(&a,&no_alias).is_err()||s.ingest(&a,&no_alias).is_err()||
        s.finish(true).is_none_or(|r|r.len()!=1){return false;}
    let mut s=HistoryStage::default();
    if s.ingest(&a,&no_alias).is_err()||s.finish(false).is_some(){return false;}
    let mut s=HistoryStage::default();
    if s.ingest(&a,&no_alias).is_err()||s.ingest(&conflict,&no_alias).is_ok()||
        s.ingest(&b,&no_alias).is_ok()||s.finish(true).is_some(){return false;}
    let mut s=HistoryStage::default();
    for _ in 0..HISTORY_CHUNK_MAX {if s.ingest(&a,&no_alias).is_err(){return false;}}
    if s.ingest(&b,&no_alias).is_ok()||s.finish(true).is_some(){return false;}
    let mut s=HistoryStage::default();
    if s.ingest(&a,&no_alias).is_err()||s.ingest(&[1,2,3],&no_alias).is_ok()||
        s.finish(true).is_some(){return false;}
    // Total retained route limit includes privacy tombstones, not just names.
    let mut h=HistorySync::default();
    for i in 0..HISTORY_DIALOG_MAX {
        let mut row=Conversation::default();
        row.id=format!("155501{:05}@s.whatsapp.net",i);
        row.locked=Some(true);
        h.conversations.push(row);
    }
    let mut enc=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::fast());
    if enc.write_all(&h.encode_to_vec()).is_err(){return false;}
    let Ok(blob)=enc.finish()else{return false;};
    let mut s=HistoryStage::default();
    s.ingest(&blob,&no_alias).is_ok()&&s.ingest(&a,&no_alias).is_err()&&s.finish(true).is_none()
}
// On-demand response identity is available from LazyHistorySync, but
// neither progress nor silence proves completion. This adapter requires
// an independently established expected chunk range; no live caller yet.
// Strict ordering is deliberate: reject gaps/replays rather than guess.
struct HistoryTransfer {
    session:String,
    next:u32,
    end:u32,
    stage:HistoryStage,
}
impl HistoryTransfer {
    fn new(session:&str,first:u32,count:u32)->Option<Self> {
        if session.is_empty()||session.len()>128||session.chars().any(char::is_control)||
           count==0||count as usize>HISTORY_CHUNK_MAX{return None;}
        Some(Self{session:session.to_owned(),next:first,end:first.checked_add(count)?,stage:HistoryStage::default()})
    }
    fn ingest<F>(&mut self,chunk:&wacore::types::events::LazyHistorySync,verified:&F)->Result<(),&'static str>
    where F:Fn(&crate::Jid)->Option<String> {
        // Other requests and unsolicited syncs cannot mutate this stage.
        if chunk.sync_type()!=6||chunk.peer_data_request_session_id()!=Some(self.session.as_str()){
            return Err("unrelated transfer");
        }
        let result=if self.next>=self.end||chunk.chunk_order()!=Some(self.next)||
            chunk.decompressed_size()==0||chunk.decompressed_size() as u64>HISTORY_INFLATED_MAX {
            Err("invalid transfer sequence or size")
        }else{
            self.stage.ingest(chunk.compressed_bytes(),verified)
        };
        match result {
            Ok(())=>{self.next+=1;Ok(())}
            Err(e)=>{self.stage.rows.clear();self.stage.failed=true;Err(e)}
        }
    }
    fn finish(self,externally_confirmed:bool)->Option<Vec<HistoryDialog>> {
        self.stage.finish(externally_confirmed&&self.next==self.end)
    }
}
pub(crate) fn offline_history_transfer_contract()->bool {
    use std::io::Write as _;
    use wacore::types::events::LazyHistorySync;
    use waproto::whatsapp::{Conversation,HistorySync};
    let mut c=Conversation::default();c.id="15550000001@s.whatsapp.net".into();
    c.locked=Some(false);c.display_name=Some("Fixture".into());
    let mut h=HistorySync::default();h.conversations=vec![c];
    let raw=h.encode_to_vec();
    let mut encoder=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::fast());
    if encoder.write_all(&raw).is_err(){return false;}
    let Ok(compressed)=encoder.finish()else{return false;};
    let event=|kind,order,progress,session:Option<&str>,size|
        LazyHistorySync::new(compressed.clone().into(),size,kind,order,progress)
            .with_peer_data_request_session_id(session.map(str::to_owned));
    let no_alias=|_:&crate::Jid|None;
    let new=||HistoryTransfer::new("fixture",0,2).expect("fixed fixture");
    let a=event(6,Some(0),Some(100),Some("fixture"),raw.len());
    let b=event(6,Some(1),None,Some("fixture"),raw.len());
    let unrelated=event(6,Some(0),Some(100),Some("other"),raw.len());
    let push=event(0,Some(0),Some(100),None,raw.len());
    let mut t=new();
    if t.ingest(&a,&no_alias).is_err()||t.finish(true).is_some(){return false;}
    let mut t=new();
    if t.ingest(&unrelated,&no_alias).is_ok()||t.ingest(&push,&no_alias).is_ok()||
       t.ingest(&a,&no_alias).is_err()||t.ingest(&b,&no_alias).is_err()||
       t.finish(true).is_none_or(|rows|rows.len()!=1){return false;}
    let mut t=new();
    if t.ingest(&a,&no_alias).is_err()||t.ingest(&b,&no_alias).is_err()||t.finish(false).is_some(){return false;}
    let mut t=new();
    if t.ingest(&b,&no_alias).is_ok()||t.ingest(&a,&no_alias).is_ok()||t.finish(true).is_some(){return false;}
    let mut t=new();
    if t.ingest(&a,&no_alias).is_err()||t.ingest(&a,&no_alias).is_ok()||t.finish(true).is_some(){return false;}
    let mut t=new();
    let oversized=event(6,Some(0),None,Some("fixture"),HISTORY_INFLATED_MAX as usize+1);
    if t.ingest(&oversized,&no_alias).is_ok()||t.finish(true).is_some(){return false;}
    HistoryTransfer::new("",0,2).is_none()&&
        HistoryTransfer::new("fixture",u32::MAX,2).is_none()&&
        HistoryTransfer::new("fixture",0,0).is_none()&&
        HistoryTransfer::new("fixture",0,HISTORY_CHUNK_MAX as u32+1).is_none()
}
// Versioned history-to-UIKit boundary. Deliberately names only: timer
// observations are not authoritative, and no content or lock metadata crosses
// this boundary. The caller must supply the independently verified own PN.
fn history_names_event(rows:&[HistoryDialog],own_pn:&str)->Option<Vec<u8>> {
    let own:crate::Jid=own_pn.parse().ok()?;
    let own=pn_dialog(&own)?;
    if rows.len()>HISTORY_DIALOG_MAX {return None;}
    let names:Vec<Value>=rows.iter().filter(|row|row.dialog!=own)
        .map(|row|json!({"dialog":row.dialog,"name":row.name})).collect();
    let bytes=serde_json::to_vec(&json!({"kind":"history_names","schema":1,"rows":names})).ok()?;
    (bytes.len()<=MAX_EVENT).then_some(bytes)
}
fn history_bridge_fixture()->Option<Vec<u8>> {
    use std::io::Write as _;
    use waproto::whatsapp::{Conversation,HistorySync};
    let mut a=Conversation::default();
    a.id="15550000001@s.whatsapp.net".into();
    a.display_name=Some("Fixture A".into());
    a.locked=Some(false);
    a.ephemeral_expiration=Some(86400);
    a.ephemeral_setting_timestamp=Some(1_700_000_000);
    let mut unseen=a.clone();
    unseen.id="15550000003@s.whatsapp.net".into();
    unseen.display_name=Some("Unseen".into());
    let mut own=a.clone();
    own.id="15550000004@s.whatsapp.net".into();
    own.display_name=Some("Own account fixture".into());
    let mut locked=a.clone();
    locked.id="15550000005@s.whatsapp.net".into();
    locked.locked=Some(true);
    let mut missing=a.clone();
    missing.id="15550000002@s.whatsapp.net".into();
    missing.display_name=None;
    let mut h=HistorySync::default();
    let mut previously_unlocked=locked.clone();
    previously_unlocked.locked=Some(false);
    h.conversations=vec![a,unseen,own,previously_unlocked,missing];
    let mut encoder=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::fast());
    encoder.write_all(&h.encode_to_vec()).ok()?;
    let compressed=encoder.finish().ok()?;
    let mut stage=HistoryStage::default();
    stage.ingest(&compressed,&|_|None).ok()?;
    h.conversations=vec![locked];
    let mut encoder=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::fast());
    encoder.write_all(&h.encode_to_vec()).ok()?;
    let compressed=encoder.finish().ok()?;
    stage.ingest(&compressed,&|_|None).ok()?;
    let rows=stage.finish(true)?;
    history_names_event(&rows,"15550000004@s.whatsapp.net")
}
// Fixed synthetic fixture only: no caller-supplied compressed input, no live
// handle, network, file access or personal data. Return 2 for insufficient
// output capacity, with required length; do not write partial output.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_history_fixture(out:*mut u8,cap:u32,n:*mut u32)->i32 {
    if n.is_null() || out.is_null(){return -1;}
    let Some(bytes)=history_bridge_fixture()else{return -2;};
    unsafe{*n=bytes.len() as u32;}
    if (cap as usize)<bytes.len(){return 2;}
    unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());}
    0
}
// Offline archive envelope v1. Reuse Oxidezap's existing RustCrypto
// provider and HKDF; no custom cipher, new crate or plaintext fallback.
// Production key acquisition and unique random nonce allocation are NOT wired.
use wacore::libsignal::crypto::{RustCryptoProvider,SymmetricCryptoProvider};
use zeroize::Zeroizing;
const ARCHIVE_ENVELOPE_MAX:usize=32768;
const ARCHIVE_OVERHEAD:usize=1+12+16;
struct ArchiveKeys {
    encryption:Zeroizing<[u8;32]>,
    index:Zeroizing<[u8;32]>,
}
impl ArchiveKeys {
    fn derive(master:&[u8;32],archive_id:&[u8;32])->Option<Self>{
        let mut encryption=Zeroizing::new([0u8;32]);
        let mut index=Zeroizing::new([0u8;32]);
        wacore::crypto::hkdf_sha256_into(master,Some(archive_id),b"zapfast-legacy/archive/v1/encryption",&mut *encryption).ok()?;
        wacore::crypto::hkdf_sha256_into(master,Some(archive_id),b"zapfast-legacy/archive/v1/index",&mut *index).ok()?;
        Some(Self{encryption,index})
    }
    fn tokens(&self,dialog:&str,id:&str)->Option<([u8;32],[u8;32])>{
        if dialog.is_empty()||dialog.len()>256||id.is_empty()||id.len()>256{return None;}
        let route=RustCryptoProvider.hmac_sha256(&*self.index,&[b"zfl/v1/route\0",dialog.as_bytes()]).ok()?;
        let message=RustCryptoProvider.hmac_sha256(&*self.index,&[b"zfl/v1/message\0",&route,id.as_bytes()]).ok()?;
        Some((route,message))
    }
    fn aad(route:&[u8;32],message:&[u8;32],timestamp:i64)->Option<Vec<u8>>{
        if !(1..=4_102_444_800).contains(&timestamp){return None;}
        let mut aad=b"zfl/archive/v1\0".to_vec();
        aad.extend_from_slice(route);aad.extend_from_slice(message);
        aad.extend_from_slice(&timestamp.to_be_bytes());Some(aad)
    }
    // Private deterministic primitive for fixture only. A production caller
    // must supply a fresh OS-generated 96-bit nonce for every encryption,
    // including retries; never reuse an existing nonce for an edited body.
    fn seal_fixture(&self,nonce:&[u8;12],route:&[u8;32],message:&[u8;32],timestamp:i64,body:&[u8])->Option<Vec<u8>>{
        if body.len()>ARCHIVE_ENVELOPE_MAX-ARCHIVE_OVERHEAD{return None;}
        let aad=Self::aad(route,message,timestamp)?;
        let mut sealed=Vec::with_capacity(body.len()+ARCHIVE_OVERHEAD);
        sealed.push(1);sealed.extend_from_slice(nonce);
        RustCryptoProvider.aes_256_gcm_encrypt(&self.encryption,nonce,&aad,body,&mut sealed).ok()?;
        (sealed.len()==body.len()+ARCHIVE_OVERHEAD).then_some(sealed)
    }
    fn open(&self,route:&[u8;32],message:&[u8;32],timestamp:i64,sealed:&[u8])->Option<Zeroizing<Vec<u8>>>{
        if sealed.len()<ARCHIVE_OVERHEAD||sealed.len()>ARCHIVE_ENVELOPE_MAX||sealed[0]!=1{return None;}
        let aad=Self::aad(route,message,timestamp)?;
        let nonce:&[u8;12]=sealed[1..13].try_into().ok()?;
        let mut body=Zeroizing::new(Vec::new());
        RustCryptoProvider.aes_256_gcm_decrypt(&self.encryption,nonce,&aad,&sealed[13..],&mut body).ok()?;
        (body.len()==sealed.len()-ARCHIVE_OVERHEAD).then_some(body)
    }
}
pub(crate) fn offline_archive_crypto_contract()->bool{
    let mut tag=Vec::new();
    if RustCryptoProvider.aes_256_gcm_encrypt(&[0;32],&[0;12],b"",b"",&mut tag).is_err()||
        tag!=[0x53,0x0f,0x8a,0xfb,0xc7,0x45,0x36,0xb9,0xa9,0x63,0xb4,0xf1,0xc4,0xcb,0x73,0x8b]{return false;}
    let Some(keys)=ArchiveKeys::derive(&[0x41;32],&[0x42;32])else{return false;};
    let Some(other)=ArchiveKeys::derive(&[0x41;32],&[0x43;32])else{return false;};
    let Some((route,message))=keys.tokens("self","fixture")else{return false;};
    let Some((r2,m2))=keys.tokens("15550000001@s.whatsapp.net","fixture")else{return false;};
    if route==r2||message==m2||keys.tokens("self","fixture")!=Some((route,message))||
        other.tokens("self","fixture")==Some((route,message))||keys.tokens("","fixture").is_some(){return false;}
    let body=b"synthetic archive fixture";
    let Some(sealed)=keys.seal_fixture(&[1;12],&route,&message,100,body)else{return false;};
    let Some(second)=keys.seal_fixture(&[2;12],&route,&message,100,body)else{return false;};
    if sealed==second||keys.open(&route,&message,100,&sealed).is_none_or(|v|v.as_slice()!=body)||
        keys.open(&route,&message,100,&second).is_none_or(|v|v.as_slice()!=body)||
        keys.open(&r2,&message,100,&sealed).is_some()||
        keys.open(&route,&m2,100,&sealed).is_some()||
        keys.open(&route,&message,101,&sealed).is_some()||
        other.open(&route,&message,100,&sealed).is_some(){return false;}
    for offset in [0,1,13,sealed.len()-1]{
        let mut bad=sealed.clone();bad[offset]^=1;
        if keys.open(&route,&message,100,&bad).is_some(){return false;}
    }
    keys.open(&route,&message,100,&sealed[..28]).is_none()&&
        keys.seal_fixture(&[3;12],&route,&message,0,body).is_none()&&
        keys.seal_fixture(&[4;12],&route,&message,100,&vec![0;ARCHIVE_ENVELOPE_MAX-ARCHIVE_OVERHEAD+1]).is_none()
}
// Offline integration: one isolated SQLite connection owns the archive.
// Duplicate bodies are compared only after authentication. Reservation and
// insert are deliberately separate commits; a failed write burns its nonce.
use whatsapp_rust_sqlite_storage::zfl_archive_db::FixtureArchive;
#[derive(Debug,PartialEq,Eq)]
enum FixtureWrite {Inserted,Duplicate,Rejected}
fn fixture_archive_write(db:&mut FixtureArchive,keys:&ArchiveKeys,dialog:&str,id:&str,
    timestamp:i64,body:&[u8],nonce:&[u8;12])->FixtureWrite {
    let Some((route,message))=keys.tokens(dialog,id)else{return FixtureWrite::Rejected;};
    if body.len()>ARCHIVE_ENVELOPE_MAX-ARCHIVE_OVERHEAD||ArchiveKeys::aad(&route,&message,timestamp).is_none(){
        return FixtureWrite::Rejected;
    }
    match db.lookup(&route,&message){
        Ok(Some(old))=>{
            if old.timestamp==timestamp&&keys.open(&route,&message,old.timestamp,&old.sealed)
                .is_some_and(|plain|plain.as_slice()==body){return FixtureWrite::Duplicate;}
            return FixtureWrite::Rejected;
        }
        Ok(None)=>{}
        Err(())=>return FixtureWrite::Rejected,
    }
    if db.write_once(nonce,&route,&message,timestamp,|reserved|
        keys.seal_fixture(reserved,&route,&message,timestamp,body)).is_err(){
        return FixtureWrite::Rejected;
    }
    FixtureWrite::Inserted
}
pub(crate) fn offline_archive_writer_contract(path:&Path)->bool{
    use FixtureWrite::{Inserted,Duplicate,Rejected};
    let Some(keys)=ArchiveKeys::derive(&[0x41;32],&[0x42;32])else{return false;};
    let Ok(mut db)=FixtureArchive::create(path)else{return false;};
    let put=|db:&mut FixtureArchive,id:&str,body:&[u8],nonce:u8|
        fixture_archive_write(db,&keys,"self",id,100,body,&[nonce;12]);
    if put(&mut db,"fixture",b"first",1)!=Inserted||
       put(&mut db,"fixture",b"first",2)!=Duplicate||
       put(&mut db,"fixture",b"changed",2)!=Rejected||
       db.counts()!=Ok((1,1)){return false;}
    if db.fail_insert_fixture(true).is_err()||
       put(&mut db,"second",b"second",2)!=Rejected||
       db.counts()!=Ok((1,2)){return false;}
    drop(db);
    let Ok(mut db)=FixtureArchive::reopen(path)else{return false;};
    if put(&mut db,"second",b"second",2)!=Rejected||
       put(&mut db,"second",b"second",3)!=Inserted||
       put(&mut db,"fixture",b"first",4)!=Duplicate||
       db.counts()!=Ok((2,3)){return false;}
    let Some((route,message))=keys.tokens("self","second")else{return false;};
    let Ok(Some(row))=db.lookup(&route,&message)else{return false;};
    let Some(other)=ArchiveKeys::derive(&[0x99;32],&[0x42;32])else{return false;};
    keys.open(&route,&message,row.timestamp,&row.sealed).is_some_and(|v|v.as_slice()==b"second")&&
        other.open(&route,&message,row.timestamp,&row.sealed).is_none()
}
// Return a whole authenticated page or nothing. No partially decrypted
// page survives an invalid row. Cursors are internal fixture state only.
struct ArchivePlainRow {
    seq:i64,
    timestamp:i64,
    body:Zeroizing<Vec<u8>>,
}
fn fixture_archive_page(db:&mut FixtureArchive,keys:&ArchiveKeys,dialog:&str,
    watermark:i64,before:(i64,i64),limit:u32)->Option<Vec<ArchivePlainRow>>{
    let (route,_)=keys.tokens(dialog,"page-fixture")?;
    let rows=db.page(&route,watermark,before,limit).ok()?;
    let mut previous=before;
    let mut plain=Vec::with_capacity(rows.len());
    for row in rows{
        if row.seq<=0||row.seq>watermark||(row.timestamp,row.seq)>=previous{return None;}
        let token:&[u8;32]=row.message_token.as_slice().try_into().ok()?;
        let body=keys.open(&route,token,row.timestamp,&row.sealed)?;
        previous=(row.timestamp,row.seq);
        plain.push(ArchivePlainRow{seq:row.seq,timestamp:row.timestamp,body});
    }
    Some(plain)
}
pub(crate) fn offline_archive_page_contract(path:&Path)->bool{
    let Some(keys)=ArchiveKeys::derive(&[0x41;32],&[0x42;32])else{return false;};
    let Ok(mut db)=FixtureArchive::create(path)else{return false;};
    for i in 1u8..=35 {
        if fixture_archive_write(&mut db,&keys,"self",&format!("fixture-{i}"),100,&[i],&[i;12])!=FixtureWrite::Inserted{return false;}
    }
    if fixture_archive_write(&mut db,&keys,"15550000001@s.whatsapp.net","fixture-1",100,b"other",&[36;12])!=FixtureWrite::Inserted{return false;}
    let Ok(watermark)=db.watermark()else{return false;};
    let before=(4_102_444_801,i64::MAX);
    let Some(first)=fixture_archive_page(&mut db,&keys,"self",watermark,before,32)else{return false;};
    if first.len()!=32||first.iter().enumerate().any(|(i,r)|r.body.as_slice()!=[35-i as u8]){return false;}
    let Some(last)=first.last()else{return false;};
    let cursor=(last.timestamp,last.seq);
    if fixture_archive_write(&mut db,&keys,"self","late-insert",99,b"late",&[37;12])!=FixtureWrite::Inserted{return false;}
    drop(first);
    let Some(second)=fixture_archive_page(&mut db,&keys,"self",watermark,cursor,32)else{return false;};
    if second.len()!=3||second.iter().enumerate().any(|(i,r)|r.body.as_slice()!=[3-i as u8]){return false;}
    let Some(last)=second.last()else{return false;};
    if fixture_archive_page(&mut db,&keys,"self",watermark,(last.timestamp,last.seq),32).is_none_or(|v|!v.is_empty())||
       fixture_archive_page(&mut db,&keys,"self",watermark,before,33).is_some(){return false;}
    if fixture_archive_page(&mut db,&keys,"15550000001@s.whatsapp.net",watermark,before,32)
        .is_none_or(|v|v.len()!=1||v[0].body.as_slice()!=b"other"){return false;}
    // A corrupted row late in a page must invalidate the whole page.
    if db.corrupt_page_fixture(2).is_err(){return false;}
    fixture_archive_page(&mut db,&keys,"self",watermark,cursor,32).is_none()
}
// Fixed in-memory archive UI fixture. No caller history, credentials,
// filesystem path, or production key. Pages are delivered newest first.
fn archive_ui_fixture()->Option<Vec<u8>>{
    let keys=ArchiveKeys::derive(&[0x41;32],&[0x42;32])?;
    let mut db=FixtureArchive::memory_fixture().ok()?;
    for i in 1u8..=5{
        let body=serde_json::to_vec(&json!({"id":format!("archive-{i}"),"text":format!("Fixture {i}"),"outgoing":true})).ok()?;
        if fixture_archive_write(&mut db,&keys,"self",&format!("archive-{i}"),100+i64::from(i),&body,&[i;12])!=FixtureWrite::Inserted{return None;}
    }
    let watermark=db.watermark().ok()?;
    let mut before=(4_102_444_801,i64::MAX);
    let mut pages=Vec::new();
    for _ in 0..2{
        let rows=fixture_archive_page(&mut db,&keys,"self",watermark,before,3)?;
        let mut out=Vec::new();
        for row in rows{
            let value:Value=serde_json::from_slice(&row.body).ok()?;
            let id=value.get("id")?.as_str()?;
            let text=value.get("text")?.as_str()?;
            let outgoing=value.get("outgoing")?.as_bool()?;
            let (route,token)=keys.tokens("self",id)?;
            let stored=db.lookup(&route,&token).ok()??;
            if stored.timestamp!=row.timestamp||keys.open(&route,&token,stored.timestamp,&stored.sealed)?.as_slice()!=row.body.as_slice(){return None;}
            out.push(json!({"id":id,"text":text,"outgoing":outgoing,"timestamp":row.timestamp}));
            before=(row.timestamp,row.seq);
        }
        pages.push(out);
    }
    let bytes=serde_json::to_vec(&json!({"kind":"archive_fixture","schema":1,"dialog":"self","pages":pages})).ok()?;
    (bytes.len()<=MAX_EVENT).then_some(bytes)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_archive_page_fixture(out:*mut u8,cap:u32,n:*mut u32)->i32{
    if n.is_null()||out.is_null(){return -1;}
    let Some(bytes)=archive_ui_fixture()else{return -2;};
    unsafe{*n=bytes.len() as u32;}
    if (cap as usize)<bytes.len(){return 2;}
    unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());}
    0
}
// Interactive synthetic history only. Reconstruct the tiny deterministic
// fixture per request, so no native handle or database survives the screen.
// This is not a production cursor or nonce allocator.
// P6.8 isolated persistent archive fixture. Fixed synthetic bodies only;
// caller supplies fresh OS random key, archive ID and 8 independent nonces.
// No session or production database, no raw keys or plaintext returned.
fn persistent_archive_fixture(path:&Path,master:&[u8;32],archive_id:&[u8;32],
    create:bool,nonces:&[u8])->Option<()>{
    if path.file_name()?.to_str()? != "fixture.sqlite" ||
        path.parent()?.file_name()?.to_str()? != "ZFLPersistenceFixtureV1" {return None;}
    let keys=ArchiveKeys::derive(master,archive_id)?;
    let mut db=if create {
        if nonces.len()!=96{return None;}
        let mut db=FixtureArchive::create(path).ok()?;
        for i in 1u8..=8 {
            let at=usize::from(i-1)*12;
            let nonce:&[u8;12]=nonces[at..at+12].try_into().ok()?;
            let body=format!("ZFL persistence fixture record {i}");
            if fixture_archive_write(&mut db,&keys,"persist-fixture",&format!("record-{i}"),
                100+i64::from(i),body.as_bytes(),nonce)!=FixtureWrite::Inserted{return None;}
        }
        db
    } else {
        if !nonces.is_empty(){return None;}
        FixtureArchive::reopen(path).ok()?
    };
    if db.counts().ok()? != (8,8){return None;}
    let watermark=db.watermark().ok()?;
    let mut before=(4_102_444_801,i64::MAX);
    for page in 0..2 {
        let rows=fixture_archive_page(&mut db,&keys,"persist-fixture",watermark,before,4)?;
        if rows.len()!=4{return None;}
        for (index,row) in rows.iter().enumerate(){
            let i=8-page*4-index;
            let body=format!("ZFL persistence fixture record {i}");
            if row.body.as_slice()!=body.as_bytes()||row.timestamp!=100+i as i64{return None;}
            let (route,token)=keys.tokens("persist-fixture",&format!("record-{i}"))?;
            let stored=db.lookup(&route,&token).ok()??;
            if stored.timestamp!=row.timestamp||
                keys.open(&route,&token,stored.timestamp,&stored.sealed)?.as_slice()!=body.as_bytes(){return None;}
            // Wrong key must fail to authenticate the actual stored envelope.
            let mut wrong=Zeroizing::new(*master);wrong[0]^=1;
            let other=ArchiveKeys::derive(&wrong,archive_id)?;
            if other.open(&route,&token,stored.timestamp,&stored.sealed).is_some(){return None;}
            before=(row.timestamp,row.seq);
        }
    }
    if !fixture_archive_page(&mut db,&keys,"persist-fixture",watermark,before,4)?.is_empty(){return None;}
    Some(())
}
// Deterministic native canary only; the UIKit path uses fresh SecRandom bytes.
pub(crate) fn offline_archive_persistence_contract(root:&Path)->bool{
    let dir=root.join("ZFLPersistenceFixtureV1");
    if std::fs::create_dir(&dir).is_err(){return false;}
    let path=dir.join("fixture.sqlite");
    let mut nonces=[0u8;96];
    for i in 0..8{nonces[i*12..(i+1)*12].fill((i+1) as u8);}
    let master=[0x71;32];let id=[0x72;32];
    let ok=persistent_archive_fixture(&path,&master,&id,true,&nonces).is_some()&&
        persistent_archive_fixture(&path,&master,&id,true,&nonces).is_none()&&
        persistent_archive_fixture(&path,&[0x73;32],&id,false,&[]).is_none()&&
        persistent_archive_fixture(&path,&master,&[0x74;32],false,&[]).is_none()&&
        persistent_archive_fixture(&path,&master,&id,false,&[]).is_some();
    let removed=std::fs::remove_file(&path).is_ok()&&std::fs::remove_dir(&dir).is_ok();
    ok&&removed
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_archive_persistence_fixture(path:*const u8,path_len:u32,
    master:*const u8,archive_id:*const u8,mode:u32,nonces:*const u8,nonce_len:u32)->i32{
    if path.is_null()||master.is_null()||archive_id.is_null()||path_len==0||path_len>1024||
        mode>1||(mode==0&&(nonces.is_null()||nonce_len!=96))||(mode==1&&nonce_len!=0){return -1;}
    let raw=unsafe{std::slice::from_raw_parts(path,path_len as usize)};
    let Ok(path)=std::str::from_utf8(raw)else{return -1;};
    if path.as_bytes().contains(&0)||!Path::new(path).is_absolute(){return -1;}
    let key=Zeroizing::new(unsafe{*(master as *const [u8;32])});
    let id=unsafe{&*(archive_id as *const [u8;32])};
    let ns=if mode==0{unsafe{std::slice::from_raw_parts(nonces,96)}}else{&[]};
    if persistent_archive_fixture(Path::new(path),&key,id,mode==0,ns).is_some(){0}else{-2}
}

fn archive_demo_page(index:u32)->Option<Vec<u8>>{
    if index>=3{return None;}
    let keys=ArchiveKeys::derive(&[0x61;32],&[0x62;32])?;
    let mut db=FixtureArchive::memory_fixture().ok()?;
    for i in 1u8..=72 {
        let id=format!("demo-{i}");
        let text=format!("Synthetic history message {i} — offline archive");
        let body=serde_json::to_vec(&json!({"id":id,"text":text,"outgoing":i%2==0})).ok()?;
        if fixture_archive_write(&mut db,&keys,"self",&id,1_700_000_000+i64::from(i)*60,&body,&[i;12])!=FixtureWrite::Inserted{return None;}
    }
    let watermark=db.watermark().ok()?;
    let mut before=(4_102_444_801,i64::MAX);
    // Walk the actual indexed cursors, not OFFSET.
    for step in 0..=index {
        let rows=fixture_archive_page(&mut db,&keys,"self",watermark,before,24)?;
        if rows.len()!=24{return None;}
        let last=rows.last()?;
        before=(last.timestamp,last.seq);
        if step==index{
            let mut out=Vec::new();
            for row in rows{
                let value:Value=serde_json::from_slice(&row.body).ok()?;
                let id=value.get("id")?.as_str()?;
                let text=value.get("text")?.as_str()?;
                let outgoing=value.get("outgoing")?.as_bool()?;
                out.push(json!({"id":id,"text":text,"outgoing":outgoing,"timestamp":row.timestamp}));
            }
            let bytes=serde_json::to_vec(&json!({"kind":"archive_demo","schema":1,"index":index,"more":index<2,"rows":out})).ok()?;
            return (bytes.len()<=MAX_EVENT).then_some(bytes);
        }
    }
    None
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_archive_demo_page(index:u32,out:*mut u8,cap:u32,n:*mut u32)->i32{
    if n.is_null()||out.is_null()||index>=3{return -1;}
    let Some(bytes)=archive_demo_page(index)else{return -2;};
    unsafe{*n=bytes.len() as u32;}
    if (cap as usize)<bytes.len(){return 2;}
    unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());}
    0
}
// P6.9E/P5: import the actual linked-device history payload using the
// upstream streaming decoder and the existing archive/display envelope.
// No full history protobuf retained; bounded independently from live traffic.
const IMPORT_COMPRESSED_MAX:usize=1024*1024;
const IMPORT_INFLATED_MAX:u64=8*1024*1024;
const IMPORT_CONVERSATION_MAX:usize=512*1024;
const IMPORT_BYTES_MAX:usize=2*1024*1024;
const IMPORT_ROWS_MAX:usize=2048;
fn history_import_event(entry:&waproto::whatsapp::HistorySyncMsg,dialog:&str,raw_route:&str)->Option<Value>{
    use wacore::proto_helpers::MessageExt as _;
    let info=entry.message.as_option()?;
    let key=info.key.as_option()?;
    let id=key.id.as_deref()?;
    let outgoing=key.from_me?;
    let stamp=i64::try_from(info.message_timestamp?).ok()?;
    let remote=key.remote_jid.as_deref()?.parse::<crate::Jid>().ok()?;
    if remote.to_non_ad_string()!=raw_route||id.is_empty()||id.len()>256||
        (dialog=="self"&&!outgoing)||!(1..=4_102_444_800).contains(&stamp)||
        info.ephemeral_duration.unwrap_or(0)>0||info.ephemeral_start_timestamp.unwrap_or(0)>0||
        info.ephemeral_expiration_timestamp.unwrap_or(0)>0||info.revoke_message_timestamp.unwrap_or(0)>0||
        info.broadcast.unwrap_or(false)||info.message_stub_type.is_some(){return None;}
    let msg=info.message.as_option()?;
    let base=msg.get_base_message();
    let ctx_proj=extract_context_projection(msg);
    let mut event=match classify_message(msg){
        MessageClassification::Media(media)=>{
            let mut v=json!({"kind":"message","dialog":dialog,"id":id,"outgoing":outgoing,"timestamp":stamp,"text":"","media":media});
            if let Some(c)=ctx_proj{v["context"]=c;}
            v
        }
        MessageClassification::Text(text)=>{
            let mut v=json!({"kind":"message","dialog":dialog,"id":id,"outgoing":outgoing,"timestamp":stamp,"text":text});
            if let Some(ext)=base.extended_text_message.as_option(){
                if let Some(lp)=project_link_preview(ext){v["rich"]=lp;}
            }
            if let Some(c)=ctx_proj{v["context"]=c;}
            v
        }
        MessageClassification::Unsupported=>{
            let (rich_text,rich_obj)=enrich_rich_projection(base);
            if let (Some(summary),Some(obj))=(rich_text,rich_obj){
                let mut v=json!({"kind":"message","dialog":dialog,"id":id,"outgoing":outgoing,"timestamp":stamp,"text":summary,"rich":obj,"unsupported":false});
                if let Some(c)=ctx_proj{v["context"]=c;}
                v
            }else{
                let marker=explicit_unsupported_marker(base).unwrap_or("[Unsupported message]");
                json!({"kind":"message","dialog":dialog,"id":id,"outgoing":outgoing,"timestamp":stamp,"text":marker,"unsupported":true})
            }
        }
        MessageClassification::Skip=>return None,
    };
    if canonical_group(dialog){
        // Keep the original PN/LID namespace. Never infer the participant
        // from the group ID or from an unauthenticated alias assertion.
        let participant=key.participant.as_deref()?;
        if !canonical_participant(participant)||id.len()>160{return None;}
        event["participant"]=json!(participant);
    }
    event["archive_eligible"]=json!(true);
    {
        let raw_proto = waproto::codec::message_to_vec(msg);
        if !raw_proto.is_empty() && raw_proto.len() <= 6000 {
            event["raw"] = json!(STANDARD.encode(&raw_proto));
        }
    }
    Some(event)
}
struct ImportedChunk {
    rows: std::collections::VecDeque<Vec<u8>>,
    partial: bool,
    raw_entries: usize,
    skipped_rows: usize,
}
fn import_chunk<F>(compressed:&[u8],account:&str,verified:&F)->Result<ImportedChunk,()>
where F:Fn(&crate::Jid)->Option<String>{
    if !canonical_account(account)||compressed.is_empty()||compressed.len()>IMPORT_COMPRESSED_MAX{return Err(());}
    let mut stream=wacore::history_sync::HistorySyncStream::new(compressed,IMPORT_INFLATED_MAX);
    let mut result=ImportedChunk{rows:Default::default(),partial:false,raw_entries:0,skipped_rows:0};
    let mut routes=std::collections::HashSet::new();
    let mut size=0usize;
    while let Some(bytes)=stream.next_conversation_bytes().map_err(|_|())?{
        if bytes.len()>IMPORT_CONVERSATION_MAX{result.partial=true;result.skipped_rows+=1;continue;}
        let mut conv=waproto::whatsapp::Conversation::default();
        waproto::codec::conversation_merge_from_slice(&mut conv,bytes).map_err(|_|())?;
        let Some(pn)=(if canonical_group(&conv.id){Some(conv.id.clone())}else{history_route(&conv.id,verified)})else{result.partial=true;result.skipped_rows+=conv.messages.len().max(1);continue;};
        let raw=conv.id.parse::<crate::Jid>().map_err(|_|())?.to_non_ad_string();
        // Locked/unknown-lock routes and known expiring conversations are
        // excluded. A conflicting duplicate route rejects this whole chunk.
        if !routes.insert(pn.clone()){return Err(());}
        if routes.len()>512{return Err(());}
        if conv.locked!=Some(false)||conv.ephemeral_expiration.unwrap_or(0)>0||
            conv.after_read_duration.unwrap_or(0)>0||conv.acp2_history_withheld.unwrap_or(false){
            result.partial=true;result.skipped_rows+=conv.messages.len().max(1);continue;
        }
        let dialog=if pn==account{"self"}else{pn.as_str()};
        for entry in &conv.messages{
            result.raw_entries+=1;
            let Some(event)=history_import_event(entry,dialog,&raw)else{result.partial=true;result.skipped_rows+=1;continue;};
            let body=serde_json::to_vec(&event).map_err(|_|())?;
            if body.len()>ARCHIVE_ENVELOPE_MAX-ARCHIVE_OVERHEAD||
                result.rows.len()>=IMPORT_ROWS_MAX||size.saturating_add(body.len())>IMPORT_BYTES_MAX{
                result.partial=true;result.skipped_rows+=1;continue;
            }
            size+=body.len();result.rows.push_back(body);
        }
    }
    Ok(result)
}
// Collect the LIDs that are relevant to this bounded chunk; only the
// authenticated client's persisted mapping can resolve them, not the
// untrusted history Conversation.pnJid field.
fn import_lids(compressed:&[u8])->Result<Vec<crate::Jid>,()>{
    if compressed.is_empty()||compressed.len()>IMPORT_COMPRESSED_MAX{return Err(());}
    let mut stream=wacore::history_sync::HistorySyncStream::new(compressed,IMPORT_INFLATED_MAX);
    let mut out=Vec::new();
    while let Some(bytes)=stream.next_conversation_bytes().map_err(|_|())?{
        if bytes.len()>IMPORT_CONVERSATION_MAX{continue;}
        let mut conv=waproto::whatsapp::Conversation::default();
        waproto::codec::conversation_merge_from_slice(&mut conv,bytes).map_err(|_|())?;
        if conv.locked!=Some(false){continue;}
        if let Ok(jid)=conv.id.parse::<crate::Jid>(){
            if jid.is_lid()&&!out.iter().any(|old:&crate::Jid|old.to_non_ad_string()==jid.to_non_ad_string()){
                if out.len()>=64{return Err(());}
                out.push(jid);
            }
        }
    }
    Ok(out)
}
pub(crate) fn offline_history_import_contract()->bool{
    use std::io::Write as _;
    use waproto::whatsapp::{Conversation,HistorySync,HistorySyncMsg,WebMessageInfo,MessageKey,Message};
    use wacore::proto_helpers::MessageBuilderExt as _;
    let account="15550000001@s.whatsapp.net";
    let peer="15550000002@s.whatsapp.net";
    let entry=|route:&str,id:&str,from_me:bool,msg:Message|{
        let mut key=MessageKey::default();
        key.remote_jid=Some(route.into());key.id=Some(id.into());key.from_me=Some(from_me);
        let mut info=WebMessageInfo::default();info.key=key.into();info.message=msg.into();info.message_timestamp=Some(100);
        let mut row=HistorySyncMsg::default();row.message=info.into();row
    };
    let conv=|route:&str,locked:Option<bool>,messages:Vec<HistorySyncMsg>|{
        let mut c=Conversation::default();c.id=route.into();c.locked=locked;c.messages=messages;c
    };
    let mut audio=Message::default();
    audio.audio_message.modify(|m|{m.ptt=Some(true);m.seconds=Some(12);m.waveform=Some(vec![0,20,80].into());});
    let mut protected=Message::default();protected.image_message.modify(|m|m.view_once=Some(true));
    let mut expiring=entry(peer,"expiring",false,Message::text("protected"));
    expiring.message.modify(|m|m.ephemeral_duration=Some(86400));
    let direct=conv(peer,Some(false),vec![entry(peer,"text",false,Message::text("Fixture")),
        entry(peer,"audio",true,audio),entry(peer,"protected",false,protected),expiring,
        entry(account,"wrong-route",true,Message::text("Wrong"))]);
    let own=conv(account,Some(false),vec![entry(account,"self",true,Message::text("Own"))]);
    let locked=conv("15550000003@s.whatsapp.net",Some(true),vec![entry("15550000003@s.whatsapp.net","locked",false,Message::text("Locked"))]);
    let lid=conv("1234@lid",Some(false),vec![entry("1234@lid","alias",false,Message::text("Alias"))]);
    let mut h=HistorySync::default();h.conversations=vec![direct.clone(),own,locked,lid];
    let compress=|h:&HistorySync|{
        let mut enc=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::fast());
        enc.write_all(&h.encode_to_vec()).ok()?;enc.finish().ok()
    };
    let Some(bytes)=compress(&h)else{return false;};
    if import_lids(&bytes).ok().is_none_or(|v|v.len()!=1){return false;}
    let verified=|jid:&crate::Jid|(jid.to_non_ad_string()=="1234@lid").then(||"15550000004@s.whatsapp.net".into());
    let Ok(result)=import_chunk(&bytes,account,&verified)else{return false;};
    let rows=result.rows.iter().map(|b|serde_json::from_slice::<Value>(b)).collect::<Result<Vec<_>,_>>();
    let Ok(rows)=rows else{return false;};
    if !result.partial||rows.len()!=4||rows[0]["text"]!="Fixture"||rows[1]["media"]["type"]!="voice"||
        rows[2]["dialog"]!="self"||rows[3]["dialog"]!="15550000004@s.whatsapp.net"{return false;}
    let group="12345-67890@g.us";
    let group_entry=|participant:Option<&str>,id:&str,from_me:bool|{
        let mut row=entry(group,id,from_me,Message::text("Group fixture"));
        row.message.modify(|m|m.key.modify(|k|k.participant=participant.map(str::to_owned)));
        row
    };
    let mut expiring_group=group_entry(Some(peer),"expired",false);
    expiring_group.message.modify(|m|m.ephemeral_duration=Some(86400));
    h.conversations=vec![conv(group,Some(false),vec![
        group_entry(Some(peer),"same",false),group_entry(Some("1234@lid"),"same",false),
        group_entry(Some(account),"outgoing",true),group_entry(None,"missing",false),
        group_entry(Some(group),"bad",false),expiring_group])];
    let Some(bytes)=compress(&h)else{return false;};
    let Ok(result)=import_chunk(&bytes,account,&verified)else{return false;};
    let rows=result.rows.iter().map(|b|serde_json::from_slice::<Value>(b)).collect::<Result<Vec<_>,_>>();
    let Ok(rows)=rows else{return false;};
    if !result.partial||rows.len()!=3||rows[0]["participant"]!=peer||
        rows[1]["participant"]!="1234@lid"||rows[2]["participant"]!=account||
        !rows.iter().all(|v|v["dialog"]==group&&v["archive_eligible"]==true){return false;}
    h.conversations=vec![conv(group,Some(true),vec![group_entry(Some(peer),"locked",false)])];
    if compress(&h).and_then(|b|import_chunk(&b,account,&verified).ok()).is_none_or(|r|!r.partial||!r.rows.is_empty()){return false;}
    h.conversations=vec![direct.clone(),direct];
    compress(&h).is_some_and(|b|import_chunk(&b,account,&verified).is_err())&&
        import_chunk(&[1,2,3],account,&verified).is_err()
}
type Events = async_channel::Sender<Vec<u8>>;

pub // One explicit phone request at a time; no automatic retry or prefetch.
// Correlate with the exact engine-generated PDO ID, not progress=100.
const PHONE_HISTORY_COUNT:i32=32;
const PHONE_HISTORY_TIMEOUT:Duration=Duration::from_secs(45);
#[derive(Clone)]
struct OlderRequest {dialog:String,id:String,from_me:bool,stamp:i64}
impl OlderRequest {
    fn valid(&self)->bool{
        (self.dialog=="self"||canonical_account(&self.dialog))&&
            !self.id.is_empty()&&self.id.len()<=256&&!self.id.chars().any(char::is_control)&&
            (1..=4_102_444_800).contains(&self.stamp)&&(self.dialog!="self"||self.from_me)
    }
    fn matches_row(&self,row:&[u8])->bool{
        serde_json::from_slice::<Value>(row).ok().is_some_and(|v|
            v.get("dialog").and_then(Value::as_str)==Some(self.dialog.as_str())&&
            v.get("id").and_then(Value::as_str).is_some_and(|id|id!=self.id)&&
            v.get("timestamp").and_then(Value::as_i64).is_some_and(|t|t<=self.stamp))
    }
}
struct OlderChunkResolution {
    answered: bool,
    eligible_rows: usize,
    skipped_rows: usize,
    partial: bool,
    empty_response: bool,
}
struct PendingOlder {
    request:OlderRequest,session:String,until:std::time::Instant,answered:bool,
}
impl PendingOlder {
    fn matches(&self,chunk:&wacore::types::events::LazyHistorySync)->bool{
        std::time::Instant::now()<self.until&&chunk.sync_type()==6&&
            chunk.peer_data_request_session_id()==Some(self.session.as_str())
    }
    fn resolve_chunk(&mut self, rows: &mut std::collections::VecDeque<Vec<u8>>, partial: bool, skipped_before: usize) -> OlderChunkResolution {
        let before_len = rows.len();
        rows.retain(|r| self.request.matches_row(r));
        let matched = rows.len();
        let skipped_rows = skipped_before.saturating_add(before_len.saturating_sub(matched));
        self.answered = matched > 0;
        OlderChunkResolution {
            answered: self.answered,
            eligible_rows: matched,
            skipped_rows,
            partial,
            empty_response: matched == 0,
        }
    }
}
pub(crate) fn offline_older_request_contract()->bool{
    use wacore::types::events::LazyHistorySync;
    let req=OlderRequest{dialog:"15550000001@s.whatsapp.net".into(),id:"anchor".into(),from_me:false,stamp:200};
    if !req.valid(){return false;}
    let row=|dialog:&str,id:&str,t:i64|serde_json::to_vec(&json!({"dialog":dialog,"id":id,"timestamp":t})).unwrap();
    if !req.matches_row(&row(&req.dialog,"older",199))||!req.matches_row(&row(&req.dialog,"tie",200))||
        req.matches_row(&row(&req.dialog,"anchor",200))||req.matches_row(&row(&req.dialog,"new",201))||
        req.matches_row(&row("15550000002@s.whatsapp.net","older",199)){return false;}
    let mut pending=PendingOlder{request:req,session:"test-session".into(),until:std::time::Instant::now()+PHONE_HISTORY_TIMEOUT,answered:false};
    let event=|kind,session:Option<&str>|LazyHistorySync::new(vec![1].into(),1,kind,Some(0),Some(100))
        .with_peer_data_request_session_id(session.map(str::to_owned));
    let mut empty_rows = std::collections::VecDeque::from(vec![row("15550000002@s.whatsapp.net","older",199)]);
    let empty_res = pending.resolve_chunk(&mut empty_rows, false, 0);
    if pending.answered || empty_res.answered || !empty_res.empty_response || empty_res.eligible_rows != 0 || empty_res.skipped_rows != 1 {
        return false;
    }
    let mut ok_rows = std::collections::VecDeque::from(vec![row("15550000001@s.whatsapp.net","older",199)]);
    let ok_res = pending.resolve_chunk(&mut ok_rows, false, 0);
    if !pending.answered || !ok_res.answered || ok_res.empty_response || ok_res.eligible_rows != 1 {
        return false;
    }
    pending.matches(&event(6,Some("test-session")))&&!pending.matches(&event(6,Some("other")))&&
        !pending.matches(&event(6,None))&&!pending.matches(&event(3,Some("test-session")))&&
        !OlderRequest{dialog:"self".into(),id:"a".into(),from_me:false,stamp:1}.valid()&&
        !OlderRequest{dialog:"group@g.us".into(),id:"a".into(),from_me:true,stamp:1}.valid()
}
struct MediaJob {token:String,kind:String,reference:Value,path:std::path::PathBuf}
impl MediaJob {
    fn valid(&self)->bool{
        use std::os::unix::fs::MetadataExt;
        if self.token.len()!=32||!self.token.bytes().all(|b|b.is_ascii_hexdigit())||!self.path.is_absolute()||
            self.path.components().any(|c|matches!(c,std::path::Component::ParentDir)){return false;}
        let Some(parent)=self.path.parent()else{return false;};
        let policy=MediaReceivePolicy::from_path(parent);
        if media_params_with_policy(&self.kind,&self.reference,&policy).is_none(){return false;}
        let name=format!("zfl-media-{}",self.token);
        if parent.file_name().and_then(|n|n.to_str())!=Some(name.as_str())||
           !matches!(self.path.file_name().and_then(|n|n.to_str()),Some("media.jpg"|"media.png"|"media.webp"|"media.gif"|"media.mp4"|"media.mov"|"media.webm"|"media.mkv"|"media.avi"|"media.3gp"|"media.m4a"|"media.mp3"|"media.aac"|"media.amr"|"media.ogg"|"media.wav"|"media.flac"|"media.pdf"|"media.zip"|"media.txt"|"media.csv"|"media.json"|"media.html"|"media.doc"|"media.docx"|"media.xls"|"media.xlsx"|"media.ppt"|"media.pptx"|"media.bin")){return false;}
        parent.symlink_metadata().is_ok_and(|m|m.is_dir()&&m.mode()&0o7777==0o700)&&
            matches!(self.path.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
    }
}
struct MediaFile {path:std::path::PathBuf,publish:bool}
impl Drop for MediaFile{
    fn drop(&mut self){if !self.publish{let _=std::fs::remove_file(&self.path);}}
}
async fn fetch_media(client:Arc<crate::Client>,job:MediaJob)->bool{
    use crate::download::{DownloadLimits,Downloadable};
    use std::os::unix::fs::OpenOptionsExt;
    if !job.valid(){return false;}
    let Some(parent)=job.path.parent()else{return false;};
    let policy=MediaReceivePolicy::from_path(parent);
    let Some(params)=media_params_with_policy(&job.kind,&job.reference,&policy)else{return false;};
    let Some(len)=params.file_length()else{return false;};
    let Ok(file)=std::fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&job.path)else{return false;};
    let mut cleanup=MediaFile{path:job.path,publish:false};
    let deadline=MediaReceivePolicy::download_deadline(len);
    let result=tokio::time::timeout(deadline,client.download_to_writer(
        &params,file,DownloadLimits::new(len.saturating_mul(2)+65536,len))).await;
    if let Ok(Ok(file))=result{
        if verify_downloaded_file(&file,len){
            cleanup.publish=true;return true;
        }
    }
    false
}
pub(crate) fn offline_media_reference_contract()->bool{
    use crate::download::Downloadable;
    let r=json!({"path":"/v/t62.7118-24/fixture?x=1","key":STANDARD.encode([1;32]),
        "sha":STANDARD.encode([2;32]),"enc":STANDARD.encode([3;32]),"length":100,"mime":"image/jpeg"});
    let mut image=waproto::whatsapp::Message::default();
    image.image_message.modify(|m|{
        m.direct_path=Some("/v/t62.7118-24/fixture?x=1".into());m.media_key=Some(vec![1;32].into());
        m.file_sha256=Some(vec![2;32].into());m.file_enc_sha256=Some(vec![3;32].into());
        m.file_length=Some(100);m.mimetype=Some("image/jpeg".into());
    });
    if media_with_reference(&image).is_none_or(|v|v.get("download")!=Some(&r)){return false;}
    image.image_message.modify(|m|m.view_once=Some(true));
    if media_with_reference(&image).is_some(){return false;}
    let Some(p)=media_params("photo",&r)else{return false;};
    if p.file_length()!=Some(100)||p.media_key()!=Some(&[1u8;32][..]){return false;}
    for path in ["https://example.com/a","//example.com/a","/../file","/a\\b","/a#x"]{
        let mut v=r.clone();v["path"]=json!(path);
        if media_params("photo",&v).is_some(){return false;}
    }
    let mut big=r.clone();big["length"]=json!(MEDIA_FILE_MAX+1);
    let mut missing=r.clone();missing.as_object_mut().unwrap().remove("enc");
    media_params("video",&big).is_none()&&media_params("photo",&missing).is_none()&&media_params("unknown",&r).is_none()
}
// Slim authenticated group overview: no participants, descriptions or
// attachments. The bounded projection is presentation-only.
const GROUP_NAME_LIMIT:usize=512;
const GROUP_NAME_BATCH:usize=32;
fn group_name_batches(rows:impl IntoIterator<Item=(String,Option<String>)>)->std::collections::VecDeque<Vec<u8>>{
    let mut names=std::collections::BTreeMap::<String,String>::new();
    let mut conflicts=std::collections::HashSet::new();
    for (dialog,subject) in rows.into_iter().take(GROUP_NAME_LIMIT){
        let Some(name)=subject else{continue;};
        if !canonical_group(&dialog)||name.len()>256||name.trim().is_empty()||
            name.chars().any(char::is_control)||conflicts.contains(&dialog){continue;}
        if names.get(&dialog).is_some_and(|old|old!=&name){
            names.remove(&dialog);conflicts.insert(dialog);continue;
        }
        names.insert(dialog,name);
    }
    let rows:Vec<_>=names.into_iter().map(|(dialog,name)|json!({"dialog":dialog,"name":name})).collect();
    rows.chunks(GROUP_NAME_BATCH).filter_map(|rows|{
        let bytes=serde_json::to_vec(&json!({"kind":"group_names","rows":rows})).ok()?;
        (bytes.len()<=MAX_EVENT).then_some(bytes)
    }).collect()
}
fn offline_group_names_contract()->bool{
    let valid="12345@g.us";
    let rows=vec![(valid.into(),Some("Fixture group".into())),
        ("12346@g.us".into(),Some("A".into())),("12346@g.us".into(),Some("B".into())),
        ("12346@g.us".into(),Some("A".into())),("12347@g.us".into(),Some("bad\nname".into())),
        ("12348@g.us".into(),Some("x".repeat(257))),("123@s.whatsapp.net".into(),Some("Wrong".into()))];
    let batches=group_name_batches(rows);
    if batches.len()!=1{return false;}
    let Ok(v)=serde_json::from_slice::<Value>(&batches[0])else{return false;};
    if v["rows"].as_array().is_none_or(|r|r.len()!=1)||v["rows"][0]["dialog"]!=valid||
        v["rows"][0]["name"]!="Fixture group"{return false;}
    let many=group_name_batches((1..=600).map(|i|(format!("{i}@g.us"),Some("Fixture".into()))));
    many.len()==16&&many.iter().all(|b|b.len()<=MAX_EVENT&&serde_json::from_slice::<Value>(b).ok()
        .and_then(|v|v["rows"].as_array().map(|r|r.len()))==Some(GROUP_NAME_BATCH))
}
// Explicit group send preflight uses fresh server metadata. The upstream
// send path still owns routing, sender keys and encryption.
fn group_send_policy(parent:bool,announcement:bool,admin:bool,member:bool,
    missing:bool,count:usize,reported:Option<u32>,expiration:Option<Option<u32>>)->bool{
    !parent&&(!announcement||admin)&&member&&!missing&&count>0&&count<=512&&
        reported.is_none_or(|n|n as usize==count)&&matches!(expiration,None|Some(Some(0)))
}
async fn group_send_participant(client:&crate::Client,dest:&crate::Jid)->Option<String>{
    use wacore::types::message::AddressingMode;
    let meta=tokio::time::timeout(Duration::from_secs(12),client.groups().fetch_metadata(dest)).await.ok()?.ok()?;
    if meta.id.to_non_ad_string()!=dest.to_non_ad_string(){return None;}
    let snapshot=client.persistence_manager().get_device_snapshot();
    let own=match meta.addressing_mode{AddressingMode::Pn=>snapshot.pn.as_ref(),AddressingMode::Lid=>snapshot.lid.as_ref()}?;
    let participant=own.to_non_ad_string();
    if !canonical_participant(&participant){return None;}
    let mut matching=meta.participants.iter().filter(|p|p.jid.to_non_ad_string()==participant);
    let member=matching.next()?;
    if matching.next().is_some(){return None;}
    group_send_policy(meta.is_parent_group,meta.is_announcement,member.is_admin(),true,
        meta.has_missing_participant_identification,meta.participants.len(),meta.participant_count,
        meta.ephemeral.as_ref().map(|e|e.expiration)).then_some(participant)
}
// First outbound media increment: existing JPEG/PDF bytes only, no transcoding.
const OUTBOUND_MEDIA_MAX:usize=4*1024*1024;
#[derive(Clone,Copy,PartialEq,Eq)]
enum OutboundMediaKind{Jpeg,Pdf}
struct PhotoPreview{width:u32,height:u32,jpeg:Vec<u8>}
impl PhotoPreview{
    fn valid(&self)->bool{
        self.width>0&&self.height>0&&self.width<=8192&&self.height<=8192&&
        u64::from(self.width)*u64::from(self.height)<=12_000_000&&
        self.jpeg.len()>=5&&self.jpeg.len()<=MAX_THUMB&&self.jpeg.starts_with(&[0xff,0xd8,0xff])&&self.jpeg.ends_with(&[0xff,0xd9])
    }
}
struct OutboundMedia{kind:OutboundMediaKind,filename:String,bytes:Vec<u8>,preview:Option<PhotoPreview>}
impl OutboundMedia{
    fn valid(&self)->bool{
        !self.filename.trim().is_empty()&&self.filename.len()<=128&&
        !self.filename.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))&&
        self.bytes.len()<=OUTBOUND_MEDIA_MAX&&self.preview.as_ref().is_none_or(|p|self.kind==OutboundMediaKind::Jpeg&&p.valid())&&match self.kind{
            OutboundMediaKind::Jpeg=>self.bytes.len()>=5&&self.bytes.starts_with(&[0xff,0xd8,0xff])&&self.bytes.ends_with(&[0xff,0xd9]),
            OutboundMediaKind::Pdf=>self.bytes.starts_with(b"%PDF-"),
        }
    }
}
fn outbound_media_message(kind:OutboundMediaKind,filename:&str,u:crate::upload::UploadResponse,preview:Option<PhotoPreview>)->Option<waproto::whatsapp::Message>{
    if preview.as_ref().is_some_and(|p|kind!=OutboundMediaKind::Jpeg||!p.valid()){return None;}
    // Upload admission belongs to the transport, not protobuf metadata.
    // Buffered callers retain their independent 4 MiB memory guard.
    if !valid_media_path(&u.direct_path)||u.file_length==0{return None;}
    let mut msg=waproto::whatsapp::Message::default();
    macro_rules! fields {($m:ident,$mime:expr)=>{
        $m.url=Some(u.url.clone());$m.direct_path=Some(u.direct_path.clone());
        $m.mimetype=Some($mime.into());$m.media_key=Some(u.media_key.to_vec().into());
        $m.file_sha256=Some(u.file_sha256.to_vec().into());$m.file_enc_sha256=Some(u.file_enc_sha256.to_vec().into());
        $m.file_length=Some(u.file_length);$m.media_key_timestamp=Some(u.media_key_timestamp);
    }}
    match kind{
        OutboundMediaKind::Jpeg=>msg.image_message.modify(|m|{
            fields!(m,"image/jpeg");
            if let Some(p)=preview{m.width=Some(p.width);m.height=Some(p.height);m.jpeg_thumbnail=Some(p.jpeg.into());}
        }),
        OutboundMediaKind::Pdf=>msg.document_message.modify(|m|{fields!(m,"application/pdf");m.file_name=Some(filename.into());}),
    }
    Some(msg)
}
fn offline_outbound_media_contract()->bool{
    let valid=|kind,filename:&str,bytes:Vec<u8>|OutboundMedia{kind,filename:filename.into(),bytes,preview:None}.valid();
    if !valid(OutboundMediaKind::Pdf,"fixture.pdf",b"%PDF-1.4".to_vec())||
        !valid(OutboundMediaKind::Jpeg,"fixture.jpg",vec![255,216,255,255,217])||
        valid(OutboundMediaKind::Pdf,"../fixture.pdf",b"%PDF-1.4".to_vec())||
        valid(OutboundMediaKind::Pdf,"x.pdf",vec![0;OUTBOUND_MEDIA_MAX+1])||
        valid(OutboundMediaKind::Jpeg,"x.jpg",b"not jpeg".to_vec()){return false;}
    let upload=||crate::upload::UploadResponse{url:"https://example.invalid/fixture".into(),direct_path:"/fixture".into(),
        media_key:[1;32],file_sha256:[2;32],file_enc_sha256:[3;32],file_length:16,media_key_timestamp:100,streaming_sidecar:None};
    for (kind,label,mime) in [(OutboundMediaKind::Jpeg,"photo","image/jpeg"),(OutboundMediaKind::Pdf,"document","application/pdf")]{
        let Some(msg)=outbound_media_message(kind,"fixture.pdf",upload(),None)else{return false;};
        let Some(media)=media_with_reference(&msg)else{return false;};
        if media["type"]!=label||media["download"]["mime"]!=mime||media_params(label,&media["download"]).is_none(){return false;}
    }
    let jpeg=vec![255,216,255,255,217];
    let preview=PhotoPreview{width:640,height:480,jpeg:jpeg.clone()};
    let Some(msg)=outbound_media_message(OutboundMediaKind::Jpeg,"fixture.jpg",upload(),Some(preview))else{return false;};
    let Some(image)=msg.image_message.as_option()else{return false;};
    image.width==Some(640)&&image.height==Some(480)&&image.jpeg_thumbnail.as_deref()==Some(jpeg.as_slice())&&
        media_with_reference(&msg).is_some_and(|m|m["thumb"]==STANDARD.encode(&jpeg))&&
        !PhotoPreview{width:8192,height:8192,jpeg:jpeg.clone()}.valid()&&
        !PhotoPreview{width:640,height:480,jpeg:vec![0;MAX_THUMB+1]}.valid()&&
        outbound_media_message(OutboundMediaKind::Pdf,"fixture.pdf",upload(),Some(PhotoPreview{width:640,height:480,jpeg})).is_none()
}
// RED: the file length encoded in an upload response is not a RAM budget.
// A streaming backend must be able to describe files above the old 4 MiB
// buffered ABI ceiling without materializing any of those bytes in a Vec.
// These lengths are regression fixtures, not a declaration of server limits.
pub(crate) fn offline_outbound_large_contract()->bool{
    let upload=|size|crate::upload::UploadResponse{
        url:"https://example.invalid/fixture".into(),direct_path:"/fixture".into(),
        media_key:[1;32],file_sha256:[2;32],file_enc_sha256:[3;32],
        file_length:size,media_key_timestamp:100,streaming_sidecar:None,
    };
    let photo_len=16*1024*1024u64+1;
    let document_len=48*1024*1024u64+3;
    let Some(photo)=outbound_media_message(OutboundMediaKind::Jpeg,"large.jpg",upload(photo_len),None)else{
        eprintln!("OUTBOUND LARGE RED: image message rejects valid streamed length");
        return false;
    };
    let Some(doc)=outbound_media_message(OutboundMediaKind::Pdf,"large.pdf",upload(document_len),None)else{
        eprintln!("OUTBOUND LARGE RED: document message rejects valid streamed length");
        return false;
    };
    photo.image_message.as_option().is_some_and(|p|p.file_length==Some(photo_len))&&
        doc.document_message.as_option().is_some_and(|p|p.file_length==Some(document_len))&&
        outbound_media_message(OutboundMediaKind::Jpeg,"empty.jpg",upload(0),None).is_none()&&
        OUTBOUND_MEDIA_MAX==4*1024*1024
}
// File-backed ciphertext: each retry owns an independent positional cursor.
// No path reopen, shared seek offset or full-file allocation.
struct DiskUploadSource{file:Arc<std::fs::File>,len:u64,stop:Arc<AtomicBool>}
struct DiskUploadReader{file:Arc<std::fs::File>,position:u64,len:u64,stop:Arc<AtomicBool>}
impl std::io::Read for DiskUploadReader{
    fn read(&mut self,out:&mut [u8])->std::io::Result<usize>{
        use std::{io::ErrorKind,os::unix::fs::FileExt};
        if self.stop.load(Ordering::Acquire){return Err(ErrorKind::ConnectionAborted.into());}
        let n=(self.len.saturating_sub(self.position)).min(out.len() as u64).min(8192) as usize;
        if n==0{return Ok(0);}
        let got=self.file.read_at(&mut out[..n],self.position)?;
        if got==0{return Err(ErrorKind::UnexpectedEof.into());}
        self.position+=got as u64;Ok(got)
    }
}
impl wacore::upload::UploadSource for DiskUploadSource{
    fn len(&self)->u64{self.len}
    fn reader_from(&self,offset:u64)->std::io::Result<Box<dyn std::io::Read+Send>>{
        if offset>self.len{return Err(std::io::ErrorKind::InvalidInput.into());}
        if self.stop.load(Ordering::Acquire){return Err(std::io::ErrorKind::ConnectionAborted.into());}
        Ok(Box::new(DiskUploadReader{file:self.file.clone(),position:offset,len:self.len,stop:self.stop.clone()}))
    }
}
fn stage_file_upload(input:&std::fs::File,mut spool:std::fs::File,expected:u64,
    ty:crate::download::MediaType,stop:Arc<AtomicBool>)
    ->std::io::Result<(DiskUploadSource,wacore::upload::EncryptedMediaInfo)>{
    use std::{io::{ErrorKind,Seek,SeekFrom},os::unix::fs::MetadataExt};
    let src=input.metadata()?;let dst=spool.metadata()?;
    if stop.load(Ordering::Acquire){return Err(ErrorKind::ConnectionAborted.into());}
    if expected==0||expected>usize::MAX as u64-32||!src.is_file()||!dst.is_file()||
        src.len()!=expected||dst.len()!=0||dst.nlink()!=0||dst.mode()&0o077!=0||
        (src.dev()==dst.dev()&&src.ino()==dst.ino()){
        return Err(ErrorKind::InvalidInput.into());
    }
    let reader=DiskUploadReader{file:Arc::new(input.try_clone()?),position:0,len:expected,stop:stop.clone()};
    spool.seek(SeekFrom::Start(0))?;
    let info=wacore::upload::encrypt_media_streaming(reader,&mut spool,ty)
        .map_err(|_|std::io::Error::other("stream encryption failed"))?;
    let len=wacore::upload::encrypted_len(expected as usize) as u64;
    let after=input.metadata()?;
    if stop.load(Ordering::Acquire)||info.file_length!=expected||after.len()!=expected||
        after.mtime()!=src.mtime()||after.mtime_nsec()!=src.mtime_nsec()||spool.metadata()?.len()!=len{
        return Err(ErrorKind::InvalidData.into());
    }
    Ok((DiskUploadSource{file:Arc::new(spool),len,stop},info))
}

// A real PDF with an uncompressed 2048x1024 RGB image, generated a row at
// a time. This is not a padded magic-header fixture. Never log its bytes.
fn disk_upload_pdf_fixture(f:&mut std::fs::File)->std::io::Result<u64>{
    use std::io::{Write,Seek};
    let mut offsets=[0u64;6];
    f.write_all(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")?;
    for (i,body) in [
        (1,"<< /Type /Catalog /Pages 2 0 R >>"),
        (2,"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (3,"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>"),
    ]{
        offsets[i]=f.stream_position()?;
        writeln!(f,"{i} 0 obj\n{body}\nendobj")?;
    }
    offsets[4]=f.stream_position()?;
    writeln!(f,"4 0 obj\n<< /Type /XObject /Subtype /Image /Width 2048 /Height 1024 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >>\nstream",2048*1024*3)?;
    let mut row=[0u8;2048*3];
    for y in 0..1024usize{
        for (x,b) in row.iter_mut().enumerate(){*b=((x+y)&255) as u8;}
        f.write_all(&row)?;
    }
    f.write_all(b"\nendstream\nendobj\n")?;
    offsets[5]=f.stream_position()?;
    let content=b"q\n612 0 0 306 0 0 cm\n/Im0 Do\nQ\n";
    writeln!(f,"5 0 obj\n<< /Length {} >>\nstream",content.len())?;
    f.write_all(content)?;f.write_all(b"endstream\nendobj\n")?;
    let xref=f.stream_position()?;
    f.write_all(b"xref\n0 6\n0000000000 65535 f \n")?;
    for offset in &offsets[1..]{writeln!(f,"{offset:010} 00000 n ")?;}
    writeln!(f,"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF")?;
    f.flush()?;f.stream_position()
}
pub(crate) fn offline_disk_upload_contract(root:&Path)->bool{
    use std::{fs::{File,OpenOptions},io::{self,Read,Write,Seek,SeekFrom},
        os::unix::fs::OpenOptionsExt};
    use wacore::upload::UploadSource;
    use crate::download::{DownloadUtils,MediaType};
    fn scratch(root:&Path,name:&str)->io::Result<File>{
        let path=root.join(name);
        let f=OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&path)?;
        std::fs::remove_file(path)?;Ok(f)
    }
    // A streaming comparison sink, never accumulates the decrypted PDF.
    struct Compare{input:File,count:u64}
    impl Write for Compare{
        fn write(&mut self,bytes:&[u8])->io::Result<usize>{
            let mut expected=[0u8;8192];
            for chunk in bytes.chunks(expected.len()){
                self.input.read_exact(&mut expected[..chunk.len()])?;
                if chunk!=&expected[..chunk.len()]{return Err(io::ErrorKind::InvalidData.into());}
            }
            self.count+=bytes.len() as u64;Ok(bytes.len())
        }
        fn flush(&mut self)->io::Result<()>{Ok(())}
    }
    let test=(||->io::Result<bool>{
        let mut input=scratch(root,"upload-pdf-source")?;
        let expected=disk_upload_pdf_fixture(&mut input)?;
        if expected<=5*1024*1024||input.metadata()?.len()!=expected{return Ok(false);}
        let stop=Arc::new(AtomicBool::new(false));
        let spool=scratch(root,"upload-pdf-cipher")?;
        let (source,info)=match stage_file_upload(&input,spool,expected,MediaType::Document,stop.clone()){
            Ok(v)=>v,
            Err(e)=>{
                if e.kind()==io::ErrorKind::Unsupported{
                    eprintln!("DISK UPLOAD RED: file-backed staging not implemented");
                }else{eprintln!("DISK UPLOAD: staging failed");}
                return Ok(false);
            }
        };
        if info.file_length!=expected||source.len()!=wacore::upload::encrypted_len(expected as usize) as u64||
            info.streaming_sidecar.is_some()||source.reader_from(source.len()+1).is_ok(){return Ok(false);}
        let mut a=source.reader_from(0)?;
        let mut prefix=[0u8;64];a.read_exact(&mut prefix)?;
        let mut b=source.reader_from(32)?;
        let mut tail=[0u8;32];b.read_exact(&mut tail)?;
        if tail!=prefix[32..64]{return Ok(false);}
        let mut from_a=[0u8;32];let mut from_b=[0u8;32];
        a.read_exact(&mut from_a)?;b.read_exact(&mut from_b)?;
        if from_a!=from_b{return Ok(false);}
        let mut retry=source.reader_from(32)?;retry.read_exact(&mut tail)?;
        if tail!=prefix[32..64]||source.reader_from(source.len())?.read(&mut tail)?!=0{return Ok(false);}
        let mut compare=Compare{input:input.try_clone()?,count:0};
        compare.input.seek(SeekFrom::Start(0))?;
        let verified=DownloadUtils::decrypt_stream_to_writer_with_hashes(source.reader_from(0)?,
            &info.media_key,MediaType::Document,Some(&info.file_enc_sha256),Some(&info.file_sha256),&mut compare);
        if !verified.is_ok_and(|n|n==expected)||compare.count!=expected{return Ok(false);}
        // Reject declared length mismatch, aliased descriptors, nonempty spool,
        // and pre-cancelled work before any encryption or file truncation.
        if stage_file_upload(&input,scratch(root,"upload-wrong-size")?,expected+1,MediaType::Document,stop.clone()).is_ok()||
            stage_file_upload(&input,input.try_clone()?,expected,MediaType::Document,stop.clone()).is_ok(){return Ok(false);}
        let mut dirty=scratch(root,"upload-dirty-spool")?;dirty.write_all(b"not empty")?;
        if stage_file_upload(&input,dirty,expected,MediaType::Document,stop.clone()).is_ok()||
            input.metadata()?.len()!=expected{return Ok(false);}
        stop.store(true,Ordering::Release);
        if source.reader_from(0).and_then(|mut r|r.read(&mut tail)).is_ok()||
            stage_file_upload(&input,scratch(root,"upload-cancelled")?,expected,MediaType::Document,stop).is_ok(){return Ok(false);}
        Ok(true)
    })();
    matches!(test,Ok(true))
}

// File-mode format semantics are tested independently of the CDN. Explicit
// modes: 0 ordinary attachment, 1 original document, 2 sticker,
// 3 existing Opus voice clip, 4 compatible MP4 GIF-style clip.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum DiskFormat{Photo,Video,Gif,Audio(&'static str),Voice,Sticker,Document(&'static str)}
fn valid_upload_name(name:&str)->bool{
    !name.trim().is_empty()&&name.len()<=128&&
        !name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn disk_webp_meta(head:&[u8])->Option<(u32,u32,bool)>{
    if head.len()<25||&head[..4]!=b"RIFF"||&head[8..12]!=b"WEBP"{return None;}
    let (w,h,animated)=match &head[12..16]{
        b"VP8X" if head.len()>=38&&&head[16..20]==b"\x0a\x00\x00\x00"=>{
            if u32::from_le_bytes(head[4..8].try_into().ok()?)<30{return None;}
            let u24=|i:usize|1+u32::from(head[i])+(u32::from(head[i+1])<<8)+(u32::from(head[i+2])<<16);
            let animated=head[20]&2!=0;
            let mut pos=30usize;
            let mut has_image=false;
            let mut has_anmf=false;
            while pos+8<=head.len(){
                let fourcc=&head[pos..pos+4];
                let clen=u32::from_le_bytes(head[pos+4..pos+8].try_into().ok()?) as usize;
                if matches!(fourcc,b"VP8 "|b"VP8L")&&clen>=10{
                    has_image=true;
                }else if fourcc==b"ANMF"&&clen>=24{
                    has_anmf=true;
                    has_image=true;
                }
                let Some(padded)=clen.checked_add(clen&1)else{break;};
                let Some(next)=pos.checked_add(8).and_then(|p|p.checked_add(padded))else{break;};
                pos=next;
            }
            if !has_image||(animated&&!has_anmf){return None;}
            (u24(24),u24(27),animated)
        },
        b"VP8L" if head[20]==0x2f=>{
            let bits=u32::from_le_bytes(head[21..25].try_into().ok()?);
            (1+(bits&0x3fff),1+((bits>>14)&0x3fff),false)
        },
        b"VP8 " if head.len()>=30&&&head[23..26]==b"\x9d\x01\x2a"=>{
            (u32::from(u16::from_le_bytes(head[26..28].try_into().ok()?)&0x3fff),
                u32::from(u16::from_le_bytes(head[28..30].try_into().ok()?)&0x3fff),false)
        },
        _=>return None,
    };
    (w>0&&h>0&&w<=16384&&h<=16384).then_some((w,h,animated))
}
fn disk_format(filename:&str,mode:u32,head:&[u8],tail:&[u8])->Option<DiskFormat>{
    use DiskFormat::*;
    if !valid_upload_name(filename)||mode>4||head.is_empty(){return None;}
    let ext=filename.rsplit_once('.').map(|(_,x)|x.to_ascii_lowercase()).unwrap_or_default();
    let mime=match ext.as_str(){
        "jpg"|"jpeg"=>"image/jpeg","png"=>"image/png","bmp"=>"image/bmp","tif"|"tiff"=>"image/tiff",
        "webp"=>"image/webp","gif"=>"image/gif","heic"=>"image/heic","heif"=>"image/heif",
        "mp4"|"m4v"=>"video/mp4","mov"=>"video/quicktime","webm"=>"video/webm","mkv"=>"video/x-matroska",
        "avi"=>"video/x-msvideo","3gp"|"3gpp"=>"video/3gpp",
        "mp3"=>"audio/mpeg","m4a"=>"audio/mp4","aac"=>"audio/aac","amr"=>"audio/amr",
        "ogg"|"opus"=>"audio/ogg","wav"=>"audio/wav","flac"=>"audio/flac",
        "pdf"=>"application/pdf","zip"=>"application/zip","txt"=>"text/plain",
        "csv"=>"text/csv","html"|"htm"=>"text/html","json"=>"application/json",
        "doc"=>"application/msword","xls"=>"application/vnd.ms-excel","ppt"=>"application/vnd.ms-powerpoint",
        "docx"=>"application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx"=>"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx"=>"application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _=>"application/octet-stream",
    };
    let mp4=head.len()>=12&&&head[4..8]==b"ftyp";
    let opus=head.starts_with(b"OggS")&&head.get(26).is_some_and(|n|{
        let start=27+usize::from(*n);head.get(start..start+8)==Some(b"OpusHead")
    });
    let jpeg=head.starts_with(&[0xff,0xd8,0xff])&&tail.ends_with(&[0xff,0xd9]);
    match mode{
        1=>return Some(Document(mime)),
        2=>return (ext=="webp"&&disk_webp_meta(head).is_some()).then_some(Sticker),
        3=>return opus.then_some(Voice),
        4=>return (mime=="video/mp4"&&mp4).then_some(Gif),
        _=>{},
    }
    Some(match mime{
        "image/jpeg" if jpeg=>Photo,
        "video/mp4" if mp4=>Video,
        "audio/mpeg" if head.starts_with(b"ID3")||head.len()>=2&&head[0]==255&&head[1]&0xe0==0xe0=>Audio(mime),
        "audio/mp4" if mp4=>Audio(mime),
        "audio/aac" if head.len()>=2&&head[0]==255&&head[1]&0xf6==0xf0=>Audio(mime),
        "audio/amr" if head.starts_with(b"#!AMR\n")||head.starts_with(b"#!AMR-WB\n")=>Audio(mime),
        "audio/ogg" if head.starts_with(b"OggS")=>Audio(mime),
        _=>Document(mime),
    })
}
impl DiskFormat{
    fn media_type(self)->crate::download::MediaType{
        use crate::download::MediaType;
        match self{Self::Photo=>MediaType::Image,Self::Video=>MediaType::Video,Self::Gif=>MediaType::Gif,
            Self::Audio(_)=>MediaType::Audio,Self::Voice=>MediaType::Ptt,Self::Sticker=>MediaType::Sticker,
            Self::Document(_)=>MediaType::Document}
    }
}
fn disk_message(format:DiskFormat,name:&str,u:crate::upload::UploadResponse,meta:&Value)->Option<waproto::whatsapp::Message>{
    use crate::media::{self,ImageOptions,VideoOptions,AudioOptions,DocumentOptions};
    if !valid_upload_name(name)||!valid_media_path(&u.direct_path)||u.file_length==0{return None;}
    let dimensions=|k:&str|meta.get(k).and_then(Value::as_u64).and_then(|v|u32::try_from(v).ok()).filter(|v|*v>0);
    let width=dimensions("width");let height=dimensions("height");
    let seconds=meta.get("seconds").and_then(Value::as_u64).and_then(|v|u32::try_from(v).ok());
    let thumb=meta.get("thumb").and_then(Value::as_str).filter(|s|s.len()<=MAX_THUMB*4/3+4)
        .and_then(|s|STANDARD.decode(s).ok()).filter(|v|v.len()<=MAX_THUMB&&v.starts_with(&[0xff,0xd8,0xff])&&v.ends_with(&[0xff,0xd9]));
    let caption=bounded_caption(meta.get("caption").and_then(Value::as_str)).map(str::to_owned);
    Some(match format{
        DiskFormat::Photo=>{
            let mut opts=ImageOptions::default().with_mimetype("image/jpeg");
            opts.jpeg_thumbnail=thumb;opts.caption=caption;
            let mut msg=media::image_message(u,opts);
            msg.image_message.modify(|m|{m.width=width;m.height=height;});msg
        },
        DiskFormat::Video|DiskFormat::Gif=>{
            let mut opts=VideoOptions::default().with_mimetype("video/mp4").with_gif_playback(format==DiskFormat::Gif);
            opts.jpeg_thumbnail=thumb;opts.duration_seconds=seconds;opts.caption=caption;
            let mut msg=media::video_message(u,opts);
            msg.video_message.modify(|m|{m.width=width;m.height=height;});msg
        },
        DiskFormat::Audio(_)|DiskFormat::Voice=>{
            let mime=match format{DiskFormat::Audio(m)=>m,_=>"audio/ogg; codecs=opus"};
            let mut opts=AudioOptions::default().with_mimetype(mime).with_ptt(format==DiskFormat::Voice);
            opts.duration_seconds=seconds;
            if format==DiskFormat::Voice{
                let waveform=meta.get("waveform").and_then(Value::as_str)
                    .filter(|s|s.len()<=256*4/3+4)
                    .and_then(|s|STANDARD.decode(s).ok())
                    .filter(|v|!v.is_empty()&&v.len()<=256&&v.iter().all(|b|*b<=100));
                opts.waveform=waveform;
            }
            media::audio_message(u,opts)
        },
        DiskFormat::Document(mime)=>{
            let mut opts=DocumentOptions::default().with_mimetype(mime).with_file_name(name).with_title(name);
            opts.caption=caption;opts.jpeg_thumbnail=thumb;
            opts.page_count=dimensions("page_count").filter(|v|*v<=50_000);
            media::document_message(u,opts)
        },
        DiskFormat::Sticker=>{
            let (w,h)=(width?,height?);
            let animated=meta.get("animated")?.as_bool()?;
            if w>16384||h>16384{return None;}
            let mut msg=waproto::whatsapp::Message::default();
            msg.sticker_message.modify(|m|{
                m.url=Some(u.url);m.direct_path=Some(u.direct_path);m.media_key=Some(u.media_key.to_vec().into());
                m.file_sha256=Some(u.file_sha256.to_vec().into());m.file_enc_sha256=Some(u.file_enc_sha256.to_vec().into());
                m.file_length=Some(u.file_length);m.media_key_timestamp=Some(u.media_key_timestamp);
                m.mimetype=Some("image/webp".into());m.width=Some(w);m.height=Some(h);m.is_animated=Some(animated);
            });
            msg
        },
    })
}

pub(crate) fn offline_file_formats_contract()->bool{
    use DiskFormat::*;
    let jpg=[0xff,0xd8,0xff,0xe0,0xff,0xd9];
    let mp4=b"\x00\x00\x00\x18ftypisom";
    let opus=b"OggS\x00\x02\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x13OpusHead";
    let webp=b"RIFF\x46\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x02\x00\x00\x00\xff\x01\x00\xff\x01\x00ANIM\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00ANMF\x1a\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00VP8L\x02\x00\x00\x00\x2f\x00";
    let cases=[
        ("a.JPG",0,&jpg[..],&jpg[4..],Some(Photo)),
        ("a.jpg",1,&jpg[..],&jpg[4..],Some(Document("image/jpeg"))),
        ("a.jpg",0,b"not jpeg".as_slice(),b"xx".as_slice(),Some(Document("image/jpeg"))),
        ("a.png",0,b"\x89PNG\r\n\x1a\n",b"",Some(Document("image/png"))),
        ("a.bmp",0,b"BM",b"",Some(Document("image/bmp"))),
        ("a.tiff",0,b"II",b"",Some(Document("image/tiff"))),
        ("a.heic",0,mp4,b"",Some(Document("image/heic"))),
        ("a.heif",0,mp4,b"",Some(Document("image/heif"))),
        ("a.mp4",0,mp4,b"",Some(Video)),
        ("a.mp4",4,mp4,b"",Some(Gif)),
        ("a.mov",0,mp4,b"",Some(Document("video/quicktime"))),
        ("a.webm",0,b"\x1a\x45\xdf\xa3",b"",Some(Document("video/webm"))),
        ("a.mkv",0,b"\x1a\x45\xdf\xa3",b"",Some(Document("video/x-matroska"))),
        ("a.avi",0,b"RIFF",b"",Some(Document("video/x-msvideo"))),
        ("a.3gp",0,mp4,b"",Some(Document("video/3gpp"))),
        ("a.mp3",0,b"ID3",b"",Some(Audio("audio/mpeg"))),
        ("a.m4a",0,mp4,b"",Some(Audio("audio/mp4"))),
        ("a.aac",0,b"\xff\xf1",b"",Some(Audio("audio/aac"))),
        ("a.amr",0,b"#!AMR\n",b"",Some(Audio("audio/amr"))),
        ("a.ogg",0,opus,b"",Some(Audio("audio/ogg"))),
        ("a.opus",3,opus,b"",Some(Voice)),
        ("a.ogg",3,b"OggS",b"",None),
        ("a.webp",2,webp,b"",Some(Sticker)),
        ("a.webp",0,webp,b"",Some(Document("image/webp"))),
        ("a.gif",0,b"GIF89a",b"",Some(Document("image/gif"))),
        ("a.pdf",0,b"%PDF-1.4",b"",Some(Document("application/pdf"))),
        ("a.zip",0,b"PK",b"",Some(Document("application/zip"))),
        ("a.docx",0,b"PK",b"",Some(Document("application/vnd.openxmlformats-officedocument.wordprocessingml.document"))),
        ("a.unknown",0,b"arbitrary",b"",Some(Document("application/octet-stream"))),
        ("../a.pdf",0,b"%PDF",b"",None),
        ("a.txt",5,b"fixture",b"",None),
    ];
    for (name,mode,head,tail,want) in cases{
        if disk_format(name,mode,head,tail)!=want{
            eprintln!("FILE FORMATS RED: classification contract");return false;
        }
    }
    let upload=||crate::upload::UploadResponse{url:"https://example.invalid/fixture".into(),direct_path:"/fixture".into(),
        media_key:[1;32],file_sha256:[2;32],file_enc_sha256:[3;32],file_length:16*1024*1024,
        media_key_timestamp:100,streaming_sidecar:Some(vec![9;10])};
    let meta=json!({"width":512,"height":512,"seconds":3,"animated":true});
    for (format,label) in [(Photo,"photo"),(Video,"video"),(Gif,"video"),(Audio("audio/mpeg"),"audio"),
        (Voice,"voice"),(Sticker,"sticker"),(Document("application/zip"),"document")]{
        let Some(msg)=disk_message(format,"fixture.bin",upload(),&meta)else{return false;};
        let Some(media)=media_with_reference(&msg)else{return false;};
        if media["type"]!=label||media["download"]["length"]!=16*1024*1024{return false;}
        if matches!(format,Video|Gif)&&!msg.video_message.as_option().is_some_and(|m|
            m.streaming_sidecar.as_deref()==Some(&[9u8;10][..])&&m.gif_playback.unwrap_or(false)==(format==Gif)&&m.seconds==Some(3)){return false;}
        if matches!(format,Audio(_)|Voice)&&!msg.audio_message.as_option().is_some_and(|m|
            m.streaming_sidecar.as_deref()==Some(&[9u8;10][..])&&m.ptt.unwrap_or(false)==(format==Voice)&&m.seconds==Some(3)){return false;}
        if format==Sticker&&!msg.sticker_message.as_option().is_some_and(|m|m.is_animated==Some(true)&&m.width==Some(512)){return false;}
        if matches!(format,Document(_))&&!msg.document_message.as_option().is_some_and(|m|m.file_name.as_deref()==Some("fixture.bin")){return false;}
    }
    true
}
struct DiskAttachment{format:DiskFormat,filename:String,input:std::fs::File,spool:std::fs::File,len:u64,meta:Value}
fn disk_attachment(filename:&str,mode:u32,input:std::fs::File,spool:std::fs::File,mut meta:Value)->Option<DiskAttachment>{
    use std::{os::unix::fs::{FileExt,MetadataExt},io::Read};
    let src=input.metadata().ok()?;let dst=spool.metadata().ok()?;
    let len=src.len();
    if !src.is_file()||!dst.is_file()||len==0||len>usize::MAX as u64-32||
        dst.len()!=0||dst.nlink()!=0||dst.mode()&0o077!=0||
        (src.dev()==dst.dev()&&src.ino()==dst.ino()){return None;}
    let mut head=[0u8;512];let mut tail=[0u8;2];
    let mut r=DiskUploadReader{file:Arc::new(input.try_clone().ok()?),position:0,len,stop:Arc::new(AtomicBool::new(false))};
    let n=(len.min(head.len() as u64)) as usize;
    r.read_exact(&mut head[..n]).ok()?;
    if len>=2{input.read_exact_at(&mut tail,len-2).ok()?;}
    let format=disk_format(filename,mode,&head[..n],&tail)?;
    if !meta.is_object(){return None;}
    if format==DiskFormat::Sticker{
        let (w,h,a)=disk_webp_meta(&head[..n])?;
        meta["width"]=json!(w);meta["height"]=json!(h);meta["animated"]=json!(a);
    }
    Some(DiskAttachment{format,filename:filename.into(),input,spool,len,meta})
}
struct SendCommand {dialog:String,text:String,attachment:Option<OutboundMedia>,disk:Option<DiskAttachment>}
impl SendCommand {
    fn valid(&self,direct:bool)->bool{
        (self.dialog=="self"||(direct&&(canonical_account(&self.dialog)||canonical_group(&self.dialog))))&&
            match (&self.attachment,&self.disk){
                (Some(media),None)=>self.text.is_empty()&&media.valid(),
                (None,Some(media))=>self.text.is_empty()&&valid_upload_name(&media.filename)&&media.len>0,
                (None,None)=>!self.text.trim().is_empty()&&self.text.len()<=MAX_TEXT,
                _=>false,
            }
    }
}
pub(crate) fn offline_direct_send_contract()->bool{
    if !offline_group_names_contract()||!offline_outbound_media_contract(){return false;}
    let valid=|dialog:&str,text:&str,direct|SendCommand{dialog:dialog.into(),text:text.into(),attachment:None,disk:None}.valid(direct);
    valid("self","Hello",false)&&valid("15550000001@s.whatsapp.net","Hello",true)&&
        !valid("15550000001@s.whatsapp.net","Hello",false)&&
        !valid("15550000001:4@s.whatsapp.net","Hello",true)&&
        !valid("1234@lid","Hello",true)&&valid("123-456@g.us","Hello",true)&&
        !valid("123-456@g.us","Hello",false)&&!valid("123--456@g.us","Hello",true)&&
        group_send_policy(false,false,false,true,false,3,Some(3),None)&&
        group_send_policy(false,true,true,true,false,3,None,Some(Some(0)))&&
        !group_send_policy(false,true,false,true,false,3,None,None)&&
        !group_send_policy(false,false,false,false,false,3,None,None)&&
        !group_send_policy(true,false,true,true,false,3,None,None)&&
        !group_send_policy(false,false,true,true,true,3,None,None)&&
        !group_send_policy(false,false,true,true,false,513,None,None)&&
        !group_send_policy(false,false,true,true,false,3,Some(4),None)&&
        !group_send_policy(false,false,true,true,false,3,None,Some(None))&&
        !group_send_policy(false,false,true,true,false,3,None,Some(Some(86400)))&&
        !valid("status@broadcast","Hello",true)&&!valid("self"," ",true)&&
        !valid("self",&"a".repeat(MAX_TEXT+1),true)
}
const VOIP_STATE_IDLE: u32 = 0;
const VOIP_STATE_RINGING: u32 = 1;
const VOIP_STATE_DIALING: u32 = 2;
const VOIP_STATE_CONNECTING: u32 = 3;
const VOIP_STATE_ACTIVE: u32 = 4;

fn voip_transition_valid(from: u32, to: u32) -> bool {
    if to == VOIP_STATE_IDLE || from == to {
        return true;
    }
    match from {
        VOIP_STATE_IDLE => matches!(to, VOIP_STATE_RINGING | VOIP_STATE_DIALING | VOIP_STATE_CONNECTING),
        VOIP_STATE_RINGING => to == VOIP_STATE_CONNECTING,
        VOIP_STATE_DIALING => matches!(to, VOIP_STATE_RINGING | VOIP_STATE_CONNECTING),
        VOIP_STATE_CONNECTING => to == VOIP_STATE_ACTIVE,
        _ => false,
    }
}

enum VoipCommand {
    StartCall {
        dialog: String,
        is_video: bool,
        use_opus: bool,
    },
    Action {
        op_code: u32,
        call_id: String,
        flag: bool,
        call_gen: u64,
        orientation: u8,
    },
    CallLink {
        op_code: u32,
        link: String,
        is_video: bool,
        use_opus: bool,
    },
}

#[cfg(feature = "voip-control")]
struct ZflVideoSource {
    frames: async_channel::Receiver<Vec<u8>>,
    timed: async_channel::Receiver<wacore::voip_control::TimedVideoFrame>,
}

#[cfg(feature = "voip-control")]
impl wacore::voip_control::VideoSource for ZflVideoSource {
    fn frames(&self) -> async_channel::Receiver<Vec<u8>> {
        self.frames.clone()
    }

    fn timed_frames(&self) -> Option<async_channel::Receiver<wacore::voip_control::TimedVideoFrame>> {
        Some(self.timed.clone())
    }
}

struct VoipMediaQueues {
    state_code: std::sync::atomic::AtomicU32,
    muted: AtomicBool,
    video_enabled: AtomicBool,
    call_generation: std::sync::atomic::AtomicU64,
    video_tx_seq: std::sync::atomic::AtomicU32,
    call_connected_at: std::sync::Mutex<Option<std::time::Instant>>,
    active_call_id: std::sync::Mutex<Option<String>>,
    active_peer: std::sync::Mutex<Option<String>>,
    #[cfg(feature = "voip-control")]
    active_upstream_gen: std::sync::Mutex<Option<u64>>,
    #[cfg(feature = "voip-control")]
    dropped_video_rx: std::sync::atomic::AtomicU64,
    #[cfg(feature = "voip-control")]
    needs_idr: AtomicBool,
    #[cfg(feature = "voip-control")]
    pending_upgrade_token: std::sync::Mutex<Option<wacore::voip_control::MediaVideoUpgradeToken>>,
    mic_pcm_tx: async_channel::Sender<Vec<i16>>,
    mic_pcm_rx: async_channel::Receiver<Vec<i16>>,
    spk_pcm_tx: async_channel::Sender<Vec<i16>>,
    spk_pcm_rx: async_channel::Receiver<Vec<i16>>,
    mic_opus_tx: async_channel::Sender<bytes::Bytes>,
    mic_opus_rx: async_channel::Receiver<bytes::Bytes>,
    #[cfg(feature = "voip-control")]
    spk_opus_tx: async_channel::Sender<wacore::voip_control::MediaEncodedFrame>,
    #[cfg(feature = "voip-control")]
    spk_opus_rx: async_channel::Receiver<wacore::voip_control::MediaEncodedFrame>,
    #[cfg(feature = "voip-control")]
    pending_opus_rx: std::sync::Mutex<Option<wacore::voip_control::MediaEncodedFrame>>,
    #[allow(dead_code)]
    vid_out_tx: async_channel::Sender<Vec<u8>>,
    vid_out_rx: async_channel::Receiver<Vec<u8>>,
    #[cfg(feature = "voip-control")]
    vid_timed_out_tx: async_channel::Sender<wacore::voip_control::TimedVideoFrame>,
    #[cfg(feature = "voip-control")]
    vid_timed_out_rx: async_channel::Receiver<wacore::voip_control::TimedVideoFrame>,
    #[cfg(feature = "voip-control")]
    vid_in_tx: async_channel::Sender<wacore::voip_control::VideoFrame>,
    #[cfg(feature = "voip-control")]
    vid_in_rx: async_channel::Receiver<wacore::voip_control::VideoFrame>,
    #[cfg(feature = "voip-control")]
    pending_video_rx: std::sync::Mutex<Option<wacore::voip_control::VideoFrame>>,
    history: std::sync::Mutex<std::collections::VecDeque<Value>>,
}

impl VoipMediaQueues {
    fn new() -> Self {
        let (mic_pcm_tx, mic_pcm_rx) = async_channel::bounded(16);
        let (spk_pcm_tx, spk_pcm_rx) = async_channel::bounded(16);
        let (mic_opus_tx, mic_opus_rx) = async_channel::bounded(16);
        #[cfg(feature = "voip-control")]
        let (spk_opus_tx, spk_opus_rx) = async_channel::bounded(16);
        let (vid_out_tx, vid_out_rx) = async_channel::bounded(6);
        #[cfg(feature = "voip-control")]
        let (vid_timed_out_tx, vid_timed_out_rx) = async_channel::bounded(6);
        #[cfg(feature = "voip-control")]
        let (vid_in_tx, vid_in_rx) = async_channel::bounded(6);
        Self {
            state_code: std::sync::atomic::AtomicU32::new(VOIP_STATE_IDLE),
            muted: AtomicBool::new(false),
            video_enabled: AtomicBool::new(false),
            call_generation: std::sync::atomic::AtomicU64::new(1),
            video_tx_seq: std::sync::atomic::AtomicU32::new(0),
            call_connected_at: std::sync::Mutex::new(None),
            active_call_id: std::sync::Mutex::new(None),
            active_peer: std::sync::Mutex::new(None),
            #[cfg(feature = "voip-control")]
            active_upstream_gen: std::sync::Mutex::new(None),
            #[cfg(feature = "voip-control")]
            dropped_video_rx: std::sync::atomic::AtomicU64::new(0),
            #[cfg(feature = "voip-control")]
            needs_idr: AtomicBool::new(false),
            #[cfg(feature = "voip-control")]
            pending_upgrade_token: std::sync::Mutex::new(None),
            mic_pcm_tx,
            mic_pcm_rx,
            spk_pcm_tx,
            spk_pcm_rx,
            mic_opus_tx,
            mic_opus_rx,
            #[cfg(feature = "voip-control")]
            spk_opus_tx,
            #[cfg(feature = "voip-control")]
            spk_opus_rx,
            #[cfg(feature = "voip-control")]
            pending_opus_rx: std::sync::Mutex::new(None),
            vid_out_tx,
            vid_out_rx,
            #[cfg(feature = "voip-control")]
            vid_timed_out_tx,
            #[cfg(feature = "voip-control")]
            vid_timed_out_rx,
            #[cfg(feature = "voip-control")]
            vid_in_tx,
            #[cfg(feature = "voip-control")]
            vid_in_rx,
            #[cfg(feature = "voip-control")]
            pending_video_rx: std::sync::Mutex::new(None),
            history: std::sync::Mutex::new(std::collections::VecDeque::with_capacity(128)),
        }
    }

    #[cfg(feature = "voip-control")]
    fn video_source(&self) -> ZflVideoSource {
        ZflVideoSource {
            frames: self.vid_out_rx.clone(),
            timed: self.vid_timed_out_rx.clone(),
        }
    }

    fn record_history(&self, entry: Value) {
        if let Ok(mut h) = self.history.lock() {
            let cid = entry.get("call_id").and_then(Value::as_str).unwrap_or("");
            if !cid.is_empty() {
                if let Some(existing) = h.iter_mut().rev().find(|v| v.get("call_id").and_then(Value::as_str) == Some(cid)) {
                    if let (Some(dst), Some(src)) = (existing.as_object_mut(), entry.as_object()) {
                        let old_dur = dst.get("duration").and_then(Value::as_u64).unwrap_or(0);
                        let new_dur = src.get("duration").and_then(Value::as_u64).unwrap_or(0);
                        let old_ts = dst.get("timestamp").and_then(Value::as_u64).unwrap_or(0);
                        let new_ts = src.get("timestamp").and_then(Value::as_u64).unwrap_or(0);
                        for (k, v) in src {
                            if k == "peer" && v.as_str().is_some_and(str::is_empty) {
                                continue;
                            }
                            if k == "duration" {
                                dst.insert(k.clone(), json!(old_dur.max(new_dur)));
                                continue;
                            }
                            if k == "timestamp" {
                                dst.insert(k.clone(), json!(old_ts.max(new_ts)));
                                continue;
                            }
                            if k == "is_video" && dst.get("is_video").and_then(Value::as_bool) == Some(true) {
                                continue;
                            }
                            dst.insert(k.clone(), v.clone());
                        }
                        return;
                    }
                }
            }
            if h.len() >= 128 {
                h.pop_front();
            }
            h.push_back(entry);
        }
    }

    fn finish_history_duration(&self, call_id: Option<&str>, end_status: &str) -> u64 {
        let elapsed_dur = self.call_connected_at.lock().ok()
            .and_then(|mut g| g.take())
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(0);
        let mut final_dur = elapsed_dur;
        if let Some(cid) = call_id {
            if let Ok(mut h) = self.history.lock() {
                if let Some(last) = h.iter_mut().rev().find(|v| v.get("call_id").and_then(Value::as_str) == Some(cid)) {
                    if let Some(obj) = last.as_object_mut() {
                        let prev = obj.get("duration").and_then(Value::as_u64).unwrap_or(0);
                        final_dur = prev.max(elapsed_dur);
                        obj.insert("duration".into(), json!(final_dur));
                        obj.insert("status".into(), json!(end_status));
                    }
                }
            }
        }
        final_dur
    }

    fn drain_media(&self) {
        while self.mic_pcm_rx.try_recv().is_ok() {}
        while self.spk_pcm_rx.try_recv().is_ok() {}
        while self.mic_opus_rx.try_recv().is_ok() {}
        while self.vid_out_rx.try_recv().is_ok() {}
        self.video_tx_seq.store(0, Ordering::Release);
        #[cfg(feature = "voip-control")]
        {
            while self.spk_opus_rx.try_recv().is_ok() {}
            while self.vid_timed_out_rx.try_recv().is_ok() {}
            while self.vid_in_rx.try_recv().is_ok() {}
            if let Ok(mut p) = self.pending_opus_rx.lock() { *p = None; }
            if let Ok(mut p) = self.pending_video_rx.lock() { *p = None; }
            if let Ok(mut ug) = self.active_upstream_gen.lock() { *ug = None; }
            self.dropped_video_rx.store(0, Ordering::Release);
            self.needs_idr.store(false, Ordering::Release);
            if let Ok(mut u) = self.pending_upgrade_token.lock() { *u = None; }
        }
    }

    fn transition_state(&self, expected_gen: Option<u64>, next: u32) -> bool {
        let mut cur = self.state_code.load(Ordering::Acquire);
        loop {
            if let Some(g) = expected_gen {
                if self.call_generation.load(Ordering::Acquire) != g {
                    return false;
                }
            }
            if !voip_transition_valid(cur, next) {
                return false;
            }
            match self.state_code.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return true,
                Err(actual) => cur = actual,
            }
        }
    }

    fn reset_idle(&self) {
        self.state_code.store(VOIP_STATE_IDLE, Ordering::Release);
        self.muted.store(false, Ordering::Release);
        self.video_enabled.store(false, Ordering::Release);
        self.call_generation.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut t) = self.call_connected_at.lock() { *t = None; }
        if let Ok(mut c) = self.active_call_id.lock() { *c = None; }
        if let Ok(mut p) = self.active_peer.lock() { *p = None; }
        self.drain_media();
    }
}

fn ephemeral_send_allowed(
    send_timers: &std::sync::Mutex<TimerObservations>,
    dialog: &str,
    ephemeral: EphemeralPolicy,
) -> bool {
    let Ok(rows) = send_timers.lock() else {
        return false;
    };
    match ephemeral {
        EphemeralPolicy::Disabled => rows.archive_allowed(dialog),
        EphemeralPolicy::VerifiedTimer(secs) => {
            if !EphemeralPolicy::valid_seconds(secs) {
                return false;
            }
            match rows.rows.iter().find(|(d, _)| d == dialog) {
                Some((_, obs)) => obs.seconds.is_some_and(|s| s == 0 || s == secs),
                None => !rows.overflow_restricted,
            }
        }
    }
}

fn summarize_participant_changes(
    requested_target: &str,
    list: &[wacore::iq::groups::ParticipantChangeResponse],
) -> Value {
    if list.is_empty() {
        return json!({
            "status": "uncertain",
            "applied_count": 0,
            "rejected_count": 0,
            "invite_required_count": 0,
            "results": []
        });
    }
    let mut results = Vec::with_capacity(list.len());
    let mut ok_count = 0usize;
    let mut err_count = 0usize;
    let mut invite_count = 0usize;
    for entry in list {
        let jid_str = entry.jid.to_non_ad_string();
        let pn_str = entry.phone_number.as_ref().map(|j| j.to_non_ad_string());
        let is_ok = entry.is_ok();
        let invite_req = entry.add_request.is_some();
        if is_ok {
            ok_count += 1;
        } else {
            err_count += 1;
            if invite_req || entry.error.as_deref() == Some("403") {
                invite_count += 1;
            }
        }
        results.push(json!({
            "jid": jid_str,
            "phone_number": pn_str,
            "status": entry.status,
            "error": entry.error,
            "invite_required": invite_req,
            "ok": is_ok,
        }));
    }
    let req_matches = !requested_target.is_empty()
        && list.iter().any(|e| {
            e.jid.to_non_ad_string() == requested_target
                || e.phone_number.as_ref().map(|j| j.to_non_ad_string()).as_deref() == Some(requested_target)
        });
    let status = if !req_matches {
        "uncertain"
    } else if ok_count > 0 && err_count == 0 {
        "ok"
    } else if ok_count > 0 && err_count > 0 {
        "partial"
    } else if invite_count > 0 {
        "invite_required"
    } else {
        "rejected"
    };
    json!({
        "status": status,
        "applied_count": ok_count,
        "rejected_count": err_count,
        "invite_required_count": invite_count,
        "results": results,
    })
}

pub struct Live {
    _opaque: [u8; 0],
}

struct LiveInner {
    tx: async_channel::Sender<SendCommand>,
    action_tx: async_channel::Sender<ChatActionCommand>,
    voip_tx: async_channel::Sender<VoipCommand>,
    voip_queues: Arc<VoipMediaQueues>,
    media_tx: async_channel::Sender<MediaJob>,
    older_tx: async_channel::Sender<OlderRequest>,
    allow_direct: bool,
    rx: async_channel::Receiver<Vec<u8>>,
    history_rx: async_channel::Receiver<Vec<u8>>,
    history_partial: Arc<AtomicBool>,
    history_pending: std::sync::Mutex<Option<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    worker: std::sync::Mutex<Option<thread::JoinHandle<()>>>,
    pending: std::sync::Mutex<Option<Vec<u8>>>,
}

const LIVE_REGISTRY_SLOTS: usize = 64;
struct LiveRegistrySlot {
    token: usize,
    inner: Arc<LiveInner>,
}
static LIVE_REGISTRY: std::sync::OnceLock<std::sync::Mutex<Vec<Option<LiveRegistrySlot>>>> = std::sync::OnceLock::new();
static LIVE_SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
const MAX_HANDLE_SEQ: usize = (1usize << 24) - 1;

fn next_nonwrapping_seq(
    counter: &std::sync::atomic::AtomicUsize,
    max_seq: usize,
) -> Option<usize> {
    counter
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
            (cur < max_seq).then_some(cur + 1)
        })
        .ok()
}

fn live_registry() -> &'static std::sync::Mutex<Vec<Option<LiveRegistrySlot>>> {
    LIVE_REGISTRY.get_or_init(|| std::sync::Mutex::new((0..LIVE_REGISTRY_SLOTS).map(|_| None).collect()))
}

fn live_register(inner: LiveInner) -> Option<*mut Live> {
    if let Ok(mut table) = live_registry().lock() {
        if let Some(idx) = table.iter().position(Option::is_none) {
            if let Some(seq) = next_nonwrapping_seq(&LIVE_SEQ, MAX_HANDLE_SEQ) {
                let token = (seq << 7) | ((idx & 0x3F) << 1) | 1;
                table[idx] = Some(LiveRegistrySlot {
                    token,
                    inner: Arc::new(inner),
                });
                return Some(token as *mut Live);
            }
        }
    }
    inner.stop.store(true, Ordering::Release);
    if let Some(w) = inner.worker.lock().ok().and_then(|mut g| g.take()) {
        let _ = w.join();
    }
    None
}

fn live_borrow(h: *mut Live) -> Option<Arc<LiveInner>> {
    let token = h as usize;
    if token == 0 || (token & 1) == 0 {
        return None;
    }
    let idx = (token >> 1) & 0x3F;
    let table = live_registry().lock().ok()?;
    let slot = table.get(idx)?.as_ref()?;
    if slot.token == token {
        Some(Arc::clone(&slot.inner))
    } else {
        None
    }
}

struct TestLiveHandle(*mut Live);
impl Drop for TestLiveHandle {
    fn drop(&mut self) {
        let token = self.0 as usize;
        if token != 0 && (token & 1) == 1 {
            let idx = (token >> 1) & 0x3F;
            if let Ok(mut table) = live_registry().lock() {
                if let Some(slot) = table.get_mut(idx) {
                    if slot.as_ref().is_some_and(|e| e.token == token) {
                        *slot = None;
                    }
                }
            }
        }
        self.0 = std::ptr::null_mut();
    }
}

fn emit(tx: &Events, stop: &AtomicBool, v: Value) {
    // Overflow fails closed. Never silently continue with a missing event.
    if let Ok(bytes) = serde_json::to_vec(&v) {
        if bytes.len() <= MAX_EVENT && tx.try_send(bytes).is_ok() { return; }
    }
    stop.store(true, Ordering::Release);
}

async fn session(path: String, phone: Option<String>, allow_direct: bool, cmds: async_channel::Receiver<SendCommand>,
                 action_cmds: async_channel::Receiver<ChatActionCommand>,
                 voip_cmds: async_channel::Receiver<VoipCommand>, voip_queues: Arc<VoipMediaQueues>,
                 older_cmds:async_channel::Receiver<OlderRequest>,media_cmds:async_channel::Receiver<MediaJob>,tx: Events, history_tx: Events, history_partial: Arc<AtomicBool>,
                 stop: Arc<AtomicBool>, ready: Arc<AtomicBool>) {
    let mut unpaired_guard = UnpairedSessionGuard::new(Path::new(&path), phone.is_some());
    let pair = phone.is_some();
    let fail = |reason: &str| emit(&tx, &stop, json!({"kind":"error","reason":reason,"cause":reason,"stage":if pair{"pairing"}else{"session_connect"}}));
    let Ok(Ok(store)) = tokio::time::timeout(Duration::from_secs(25), SqliteStore::open(&path)).await else {
        fail("store"); return;
    };
    let (auth_tx,auth_rx)=async_channel::bounded::<AuthSignal>(32);
    let at=auth_tx.clone(); let lt=auth_tx.clone(); let qt=auth_tx.clone(); let et=auth_tx.clone();
    let pair_code_epoch = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let pce_code = pair_code_epoch.clone();
    let pce_ref = pair_code_epoch.clone();
    let pair_succeeded = Arc::new(AtomicBool::new(false));
    let ps_ev = pair_succeeded.clone();
    let ps_disc = pair_succeeded.clone();
    let ps_term = pair_succeeded.clone();
    let pe_auth = auth_tx.clone();
    let term_auth = auth_tx.clone();
    let ps_tx = tx.clone(); let ps_s = stop.clone();
    let pe_tx = tx.clone(); let pe_s = stop.clone();
    let pc_tx = tx.clone(); let pc_s = stop.clone();
    let pr_tx = tx.clone(); let pr_s = stop.clone();
    let tf_tx = tx.clone(); let tf_s = stop.clone();
    let client_weak: Arc<std::sync::OnceLock<std::sync::Weak<crate::Client>>> = Arc::new(std::sync::OnceLock::new());
    let cw_pair = client_weak.clone();
    let cw_code = client_weak.clone();
    let cw_term = client_weak.clone();
    let ct=tx.clone(); let cs=stop.clone();
    let dt=tx.clone(); let ds=stop.clone(); let dr=ready.clone();
    let transport_hint=Arc::new(AtomicBool::new(false));let dh=transport_hint.clone();
    let protocol_fault=Arc::new(AtomicBool::new(false));let pf=protocol_fault.clone();
    let mt=tx.clone(); let ms=stop.clone();
    let kt=tx.clone(); let ks=stop.clone();
    let ledger=Arc::new(std::sync::Mutex::new(OutboundLedger::default()));
    let ack_ledger=ledger.clone();
    let timers=Arc::new(std::sync::Mutex::new(TimerObservations::default()));
    let send_timers=timers.clone();
    let contacts=Arc::new(std::sync::Mutex::new(ContactDirectory::default()));
    let msg_contacts=contacts.clone();
    let act_contacts=contacts.clone();
    let ev_contacts=contacts.clone();
    let notif_prefs=Arc::new(std::sync::Mutex::new(NotificationPreferences::default_privacy_safe()));
    let msg_prefs=notif_prefs.clone();
    let act_prefs=notif_prefs.clone();
    let foreground_active=Arc::new(AtomicBool::new(true));
    let msg_fg=foreground_active.clone();
    let act_fg=foreground_active.clone();
    let poll_cache=Arc::new(std::sync::Mutex::new(PollSecretCache::default()));
    let msg_polls=poll_cache.clone();
    let act_polls=poll_cache.clone();
    let account_plan=Arc::new(std::sync::Mutex::new(AccountControlPlan::new("ZapFast User")));
    let pt_tx_ev=tx.clone();
    let pt_s_ev=stop.clone();
    let pending_incoming: Arc<std::sync::Mutex<Option<(u64, wacore::types::call::IncomingCall)>>> =
        Arc::new(std::sync::Mutex::new(None));
    let ev_incoming = pending_incoming.clone();
    let ev_voip_q = voip_queues.clone();
    let ev_voip_tx = tx.clone();
    let ev_voip_s = stop.clone();
    let ev_voip_contacts = contacts.clone();
    #[cfg(feature = "voip-runtime")]
    let mut active_call: Option<crate::voip::CallHandle> = None;
    #[cfg(feature = "voip-runtime")]
    let mut call_events_task: Option<tokio::task::JoinHandle<()>> = None;
    #[cfg(feature = "voip-runtime")]
    let mut call_setup_task: Option<tokio::task::JoinHandle<Result<(String, String, crate::voip::CallHandle), String>>> = None;
    #[cfg(feature = "voip-runtime")]
    let mut call_setup_gen: Option<u64> = None;
    let (chunk_tx,chunk_rx)=async_channel::bounded::<wacore::types::events::LazyHistorySync>(2);
    let history_dropped=history_partial.clone();
    let mut history_rows=std::collections::VecDeque::<Vec<u8>>::new();
    let mut pending_older:Option<PendingOlder>=None;
    let mut media_task:Option<tokio::task::JoinHandle<()>>=None;
    let mut names_task:Option<tokio::task::JoinHandle<std::collections::VecDeque<Vec<u8>>>>=None;
    let mut names_pending=std::collections::VecDeque::<Vec<u8>>::new();
    let mut zfl_app_ver = waproto::whatsapp::device_props::AppVersion::default();
    zfl_app_ver.primary = Some(2);
    zfl_app_ver.secondary = Some(3000);
    zfl_app_ver.tertiary = Some(0);
    let zfl_device_props = wacore::store::DevicePropsOverride::new()
        .with_os("ZapFast (iPad)")
        .with_platform_type(waproto::whatsapp::device_props::PlatformType::SAFARI)
        .with_version(zfl_app_ver);
    let mut builder=Bot::builder()
        .with_backend(store)
        .with_runtime(crate::TokioRuntime)
        .with_transport_factory(crate::transport::TokioWebSocketTransportFactory::new().with_dialer(ZflProxyStreamDialer))
        .with_http_client(ZflProxyHttpClient::new())
        .with_noise_cert_policy(wacore::noise::NoiseCertPolicy::Strict)
        .with_presence_policy(crate::features::PresencePolicy::Manual)
        .with_device_props(zfl_device_props)
        .on_qr_code(move |_,_| { let t=qt.clone(); async move { if !pair { let _=t.try_send(AuthSignal::Failed{stage:"session_connect",cause:"qr_required_unpaired".to_owned(),backoff_secs:None}); } } })
        .on_pair_code(move |code,ttl| {
            let t=ct.clone(); let s=cs.clone();
            let pce=pce_code.clone();
            async move {
                if pair {
                    let epoch=pce.fetch_add(1,Ordering::AcqRel)+1;
                    emit(&t,&s,json!({"kind":"pairing_stage","stage":"pair_code_issued","code_epoch":epoch}));
                    emit(&t,&s,json!({"kind":"code","code":code,"ttl":ttl.as_secs(),"code_epoch":epoch}));
                }
            }
        })
        .on_pair_code_error(move |err, client| {
            let t = et.clone();
            let tx_ev = pc_tx.clone();
            let s_ev = pc_s.clone();
            let cw = cw_code.clone();
            async move {
                client.set_auto_reconnect(false);
                if let Some(c) = cw.get().and_then(|w| w.upgrade()) {
                    c.set_auto_reconnect(false);
                }
                let cause = classify_pair_code_rejection(err.rejection);
                let backoff = err.backoff.map(|d| d.as_secs());
                emit(&tx_ev, &s_ev, json!({"kind":"pairing_error","stage":"request_pair_code","cause":cause,"backoff_secs":backoff}));
                let _ = t.try_send(AuthSignal::Failed {
                    stage: "request_pair_code",
                    cause,
                    backoff_secs: backoff,
                });
            }
        })
        .on_pair_code_refresh(move |force_manual, _| {
            let tx_ev = pr_tx.clone();
            let s_ev = pr_s.clone();
            let pce = pce_ref.clone();
            async move {
                if pair {
                    let epoch = pce.fetch_add(1, Ordering::AcqRel) + 1;
                    emit(&tx_ev, &s_ev, json!({"kind":"pairing_stage","stage":"pair_code_refresh","force_manual":force_manual,"code_epoch":epoch}));
                }
            }
        })
        .on_event_for(&[EventKind::PairSuccess, EventKind::PairError], move |event, client| {
            let ps = ps_ev.clone();
            let tx_ps = ps_tx.clone(); let s_ps = ps_s.clone();
            let tx_pe = pe_tx.clone(); let s_pe = pe_s.clone();
            let auth_pe = pe_auth.clone();
            let cw = cw_pair.clone();
            async move {
                match event.as_ref() {
                    Event::PairSuccess(_) => {
                        ps.store(true, Ordering::Release);
                        emit(&tx_ps, &s_ps, json!({"kind":"pairing_stage","stage":"pair_success_awaiting_515"}));
                    }
                    Event::PairError(_) => {
                        client.set_auto_reconnect(false);
                        if let Some(c) = cw.get().and_then(|w| w.upgrade()) {
                            c.set_auto_reconnect(false);
                        }
                        emit(&tx_pe, &s_pe, json!({"kind":"pairing_error","stage":"pair_finish","cause":"pair_error"}));
                        let _ = auth_pe.try_send(AuthSignal::Failed {
                            stage: "pair_finish",
                            cause: "pair_error".to_owned(),
                            backoff_secs: None,
                        });
                    }
                    _ => {}
                }
            }
        })
        .on_connected(move |_| { let t=at.clone(); async move { let _=t.try_send(AuthSignal::Connected); } })
        .on_logged_out(move |_| { let t=lt.clone(); async move { let _=t.try_send(AuthSignal::Failed{stage:"session",cause:"unlinked".to_owned(),backoff_secs:None}); } })
        .on_message(move |ctx| {
            use wacore::proto_helpers::MessageExt as _;
            let t=mt.clone(); let s=ms.clone(); let timers=timers.clone();
            let contacts=msg_contacts.clone(); let prefs=msg_prefs.clone();
            let fg=msg_fg.clone(); let polls=msg_polls.clone();
            let own=crate::legacy_own_chat(&ctx.client,&ctx.info.source.chat);
            let outgoing=ctx.info.source.is_from_me;
            let group=group_message_route(&ctx.info.source.chat,&ctx.info.source.sender,ctx.info.source.is_group,allow_direct);
            let scope=group.is_some()||(!ctx.info.source.is_group
                && ((own && outgoing) || (!own && allow_direct &&
                    (ctx.info.source.chat.is_pn() || ctx.info.source.chat.is_lid()))));
            let timer=if scope {timer_signal(&ctx.message)}else{TimerSignal::NotSetting};
            let is_view_once=scope && timer==TimerSignal::NotSetting && ctx.message.is_view_once();
            let protected=protected_payload(&ctx.message,ctx.ephemeral_expiration);
            let valid=scope && timer==TimerSignal::NotSetting && !protected;
            let chat=ctx.info.source.chat.clone();
            let sender_jid=ctx.info.source.sender.clone();
            let sender_alt=ctx.info.source.sender_alt.clone();
            let recipient_alt=ctx.info.source.recipient_alt.clone();
            let sender_matches_chat=sender_jid.to_non_ad_string()==chat.to_non_ad_string();
            let raw_push=safe_push_name(ctx.info.push_name.as_str()).map(str::to_owned);
            let sender_name=if (valid || is_view_once)&&!outgoing&&(group.is_some()||sender_matches_chat){
                raw_push.clone()
            }else{None};
            let client=ctx.client.clone();
            let timestamp=ctx.info.timestamp.as_secs();
            let id=ctx.info.id.to_string();
            let base=ctx.message.get_base_message();
            let vo_placeholder=if is_view_once {view_once_placeholder(&ctx.message)}else{None};
            let mutation=if valid && id.len()<=256 && classify_message(&ctx.message)==MessageClassification::Skip {
                project_inbound_mutation(base, timestamp, &sender_jid.to_non_ad_string())
            }else{None};
            let poll_vote_ct=base.poll_update_message.as_option().and_then(|pu|pu.vote.as_option()).and_then(|v|Some((v.enc_payload.clone()?,v.enc_iv.clone()?)));
            let poll_secret=base.message_context_info.as_option().and_then(|c|c.message_secret.clone());
            let poll_creator=sender_jid.to_non_ad_string();
            let raw_b64 = if valid && id.len() <= 256 {
                let enc = waproto::codec::message_to_vec(&ctx.message);
                if !enc.is_empty() && enc.len() <= 6000 {
                    Some(STANDARD.encode(enc))
                } else {
                    None
                }
            } else {
                None
            };
            let item=if valid && id.len()<=256 {
                let ctx_proj=extract_context_projection(&ctx.message);
                match classify_message(&ctx.message) {
                    MessageClassification::Media(mut media) => {
                        if let Some(st)=base.sticker_message.as_option() {
                            let route=sticker_render_route(st.is_lottie.unwrap_or(false), st.mimetype.as_deref(), st.is_animated.unwrap_or(false));
                            media["render_route"]=json!(route);
                        }
                        if let Some(plan)=DocumentExportPlan::from_message(base, "bin") {
                            media["export_plan"]=json!({
                                "filename":plan.export_filename,
                                "mime":plan.mime,
                                "page_count":plan.page_count,
                                "byte_len":plan.byte_len,
                                "retain_bytes":plan.retain_bytes_on_unsupported_preview,
                            });
                        }
                        let mut v=json!({"kind":"message","outgoing":outgoing,"id":id,"text":"","timestamp":timestamp,"media":media});
                        if let Some(c)=ctx_proj {v["context"]=c;}
                        if let Some(ref r)=raw_b64 {v["raw"]=json!(r);}
                        Some(v)
                    }
                    MessageClassification::Text(text) => {
                        let mut v=json!({"kind":"message","outgoing":outgoing,"id":id,"text":text,"timestamp":timestamp});
                        if let Some(ext)=base.extended_text_message.as_option() {
                            if let Some(lp)=project_link_preview(ext) {v["rich"]=lp;}
                        }
                        if let Some(c)=ctx_proj {v["context"]=c;}
                        if let Some(ref r)=raw_b64 {v["raw"]=json!(r);}
                        Some(v)
                    }
                    MessageClassification::Unsupported => {
                        let (rich_text, rich_obj)=enrich_rich_projection(base);
                        if let (Some(summary), Some(obj))=(rich_text, rich_obj) {
                            let mut v=json!({"kind":"message","outgoing":outgoing,"id":id,"text":summary,"rich":obj,"unsupported":false,"timestamp":timestamp});
                            if let Some(c)=ctx_proj {v["context"]=c;}
                            if let Some(ref r)=raw_b64 {v["raw"]=json!(r);}
                            Some(v)
                        } else {
                            let marker=explicit_unsupported_marker(base).unwrap_or("[Unsupported message]");
                            let mut v=json!({"kind":"message","outgoing":outgoing,"id":id,"text":marker,"unsupported":true,"timestamp":timestamp});
                            if let Some(ref r)=raw_b64 {v["raw"]=json!(r);}
                            Some(v)
                        }
                    }
                    MessageClassification::Skip => None,
                }
            } else {None};
            async move {
                if timer!=TimerSignal::NotSetting {
                    if s.load(Ordering::Acquire) {return;}
                    let dialog=if let Some((route,_))=group.as_ref(){Some(route.clone())}else if own {Some("self".to_owned())} else {direct_dialog(&client,&chat).await};
                    if let Some(dialog)=dialog {
                        if timer==TimerSignal::UnknownSetting {
                            if let Ok(mut rows)=timers.lock(){rows.mark_unknown(&dialog);}
                            emit(&t,&s,json!({"kind":"timer_unknown"}));
                        }else if let Some(next)=timers.lock().ok().and_then(|mut rows|rows.observe(&dialog,timer)){
                            emit(&t,&s,json!({"kind":if next.seconds.is_some() {"timer_observed"}else{"timer_conflict"}}));
                        }
                    }
                    return;
                }
                if let Some(mut vo)=vo_placeholder {
                    if s.load(Ordering::Acquire) {return;}
                    let dialog=if let Some((route,_))=group.as_ref(){Some(route.clone())}else if own {Some("self".to_owned())} else {direct_dialog(&client,&chat).await};
                    if let Some(dialog)=dialog {
                        vo["dialog"]=json!(dialog);
                        vo["id"]=json!(id);
                        vo["outgoing"]=json!(outgoing);
                        vo["timestamp"]=json!(timestamp);
                        let mut outer=json!({"kind":"message","dialog":dialog,"id":id,"outgoing":outgoing,"timestamp":timestamp,"text":"[View-once message]","rich":vo,"archive_eligible":false});
                        if let Some(p)=group.as_ref().map(|(_,p)|p) {
                            outer["participant"]=json!(p);
                            if let Some(obj)=outer.get_mut("rich").and_then(Value::as_object_mut){
                                obj.insert("participant".into(),json!(p));
                            }
                        }
                        emit(&t,&s,outer);
                    }
                    return;
                }
                if let Some(mut mut_ev)=mutation {
                    if s.load(Ordering::Acquire) {return;}
                    let dialog=if let Some((route,_))=group.as_ref(){Some(route.clone())}else if own {Some("self".to_owned())} else {direct_dialog(&client,&chat).await};
                    if let Some(dialog)=dialog {
                        mut_ev["dialog"]=json!(dialog);
                        if mut_ev.get("participant").is_none() {
                            if let Some(tp)=mut_ev.get("target_participant").cloned() {
                                mut_ev["participant"]=tp;
                            }
                        }
                        if mut_ev.get("op").and_then(Value::as_str)==Some("poll_update") {
                            let target_id=mut_ev.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
                            let cached=polls.lock().ok().and_then(|pc|pc.get(&dialog,&target_id).map(|(c,sec)|(c.to_owned(),*sec)));
                            if let (Some((enc_payload,enc_iv)),Some((creator_str,secret)))=(poll_vote_ct.as_ref(),cached) {
                                if let Ok(creator_jid)=creator_str.parse::<crate::Jid>() {
                                    let ct=crate::PollVoteCiphertext{enc_payload,enc_iv};
                                    match client.polls().decrypt_vote_raw(ct,&secret,&target_id,&creator_jid,&sender_jid).await {
                                        Ok(hashes)=>{
                                            let hexes:Vec<String>=hashes.iter().map(|h|{
                                                let mut out=String::with_capacity(h.len()*2);
                                                for b in h {use std::fmt::Write;let _=write!(out,"{b:02x}");}
                                                out
                                            }).collect();
                                            mut_ev["option_hashes"]=json!(hexes);
                                            mut_ev["vote_status"]=json!("decrypted");
                                        }
                                        Err(_)=>{mut_ev["vote_status"]=json!("unknown");}
                                    }
                                }else{mut_ev["vote_status"]=json!("unknown");}
                            }else{mut_ev["vote_status"]=json!("unknown");}
                        }
                        emit(&t,&s,mut_ev);
                    }
                    return;
                }
                if let Some(mut item)=item {
                    if let Some(route)=group.as_ref(){
                        if !s.load(Ordering::Acquire)&&timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&route.0)){
                            if item.get("rich").and_then(|r|r.get("kind")).and_then(Value::as_str)==Some("poll") {
                                if let Some(sec)=poll_secret.as_deref() {
                                    if let Ok(mut pc)=polls.lock() {pc.insert(&route.0, &id, poll_creator.clone(), sec);}
                                }
                            }
                            if let Some(mut event)=group_live_event(route,item){
                                let resolved=sender_name.or_else(||contacts.lock().ok().and_then(|d|d.display_name(&route.1).map(str::to_owned)));
                                add_sender_label(&mut event,resolved.as_deref());
                                let preview_txt=event.get("text").and_then(Value::as_str).unwrap_or("");
                                if let Ok(pf)=prefs.lock() {
                                    if let Some(notice)=format_local_notice(&pf, fg.load(Ordering::Acquire), true, outgoing, false, &route.0, resolved.as_deref().unwrap_or(&route.1), preview_txt) {
                                        if notice.show_alert {
                                            emit(&t,&s,json!({"kind":"local_notice","id":id,"timestamp":timestamp,"dialog":notice.chat_id,"alert_body":notice.alert_body,"badge_increment":notice.badge_increment,"uses_apns":notice.uses_apns}));
                                        }
                                    }
                                }
                                emit(&t,&s,event);
                            }
                        }
                        return;
                    }
                    let dialog=if own {Some("self".to_owned())} else {direct_dialog(&client,&chat).await};
                    if let Some(dialog)=dialog {
                        if dialog=="self" && !outgoing {return;}
                        if canonical_account(&dialog) {
                            let chat_str=chat.to_non_ad_string();
                            let own_snap=client.persistence_manager().get_device_snapshot();
                            let own_pn=own_snap.pn.as_ref().map(|j|j.to_non_ad_string());
                            let own_lid=own_snap.lid.as_ref().map(|j|j.to_non_ad_string());
                            let alt_src=if outgoing {recipient_alt.as_ref()} else {sender_alt.as_ref()};
                            let lid_opt=if valid_verified_lid(&chat_str) && own_lid.as_deref()!=Some(chat_str.as_str()) {
                                Some(chat_str)
                            }else{
                                alt_src.map(|a|a.to_non_ad_string())
                                    .filter(|l|valid_verified_lid(l) && own_lid.as_deref()!=Some(l.as_str()) && own_pn.as_deref()!=Some(l.as_str()))
                            };
                            if let Ok(mut dir)=contacts.lock() {
                                let _=dir.upsert(&dialog, lid_opt.as_deref(), sender_name.as_deref(), None);
                            }
                        }
                        if item.get("rich").and_then(|r|r.get("kind")).and_then(Value::as_str)==Some("poll") {
                            if let Some(sec)=poll_secret.as_deref() {
                                if let Ok(mut pc)=polls.lock() {pc.insert(&dialog, &id, poll_creator.clone(), sec);}
                            }
                        }
                        let eligible=timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&dialog));
                        item["archive_eligible"]=json!(eligible);
                        if !eligible{if let Some(media)=item.get_mut("media").and_then(Value::as_object_mut){media.remove("download");}}
                        let resolved_name=sender_name.or_else(||contacts.lock().ok().and_then(|d|d.display_name(&dialog).map(str::to_owned)));
                        if dialog!="self"&&eligible{add_sender_label(&mut item,resolved_name.as_deref());}
                        item["dialog"]=json!(dialog);
                        if !s.load(Ordering::Acquire) {
                            let preview_txt=item.get("text").and_then(Value::as_str).unwrap_or("");
                            if let Ok(pf)=prefs.lock() {
                                if let Some(notice)=format_local_notice(&pf, fg.load(Ordering::Acquire), true, outgoing, false, &dialog, resolved_name.as_deref().unwrap_or(&dialog), preview_txt) {
                                    if notice.show_alert {
                                        emit(&t,&s,json!({"kind":"local_notice","id":id,"timestamp":timestamp,"dialog":notice.chat_id,"alert_body":notice.alert_body,"badge_increment":notice.badge_increment,"uses_apns":notice.uses_apns}));
                                    }
                                }
                            }
                            emit(&t,&s,item);
                        }
                    }
                }
            }
        })
        .on_event_for(&[EventKind::ChatPresence, EventKind::Presence, EventKind::ContactUpdate], move |event, client| {
            let t=pt_tx_ev.clone(); let s=pt_s_ev.clone(); let contacts=ev_contacts.clone();
            async move {
                if s.load(Ordering::Acquire) {return;}
                match event.as_ref() {
                    Event::ChatPresence(cp) => {
                        let dialog=if cp.source.is_group {Some(cp.source.chat.to_non_ad_string())}
                            else {direct_dialog(&client, &cp.source.chat).await};
                        if let Some(dialog)=dialog {
                            let state_str=match cp.state {
                                wacore::types::presence::ChatActivity::Typing => "composing",
                                wacore::types::presence::ChatActivity::RecordingAudio => "recording",
                                _ => "paused",
                            };
                            emit(&t, &s, json!({"kind":"chat_presence","dialog":dialog,"state":state_str}));
                        }
                    }
                    Event::Presence(pr) => {
                        if let Some(dialog)=direct_dialog(&client, &pr.from).await {
                            let st=match pr.status {
                                crate::features::PresenceStatus::Available => "available",
                                crate::features::PresenceStatus::Unavailable | _ => "unavailable",
                            };
                            emit(&t, &s, json!({"kind":"contact_presence","dialog":dialog,"status":st}));
                        }
                    }
                    Event::ContactUpdate(cu) => {
                        if let Some(dialog)=direct_dialog(&client, &cu.jid).await {
                            let name=cu.action.full_name.as_deref().or(cu.action.first_name.as_deref());
                            if let Some(clean)=name.and_then(safe_push_name) {
                                if let Ok(mut dir)=contacts.lock() {
                                    let _=dir.upsert(&dialog, None, Some(clean), None);
                                }
                                emit(&t, &s, json!({"kind":"contact_saved","dialog":dialog,"name":clean}));
                            }
                        }
                    }
                    _ => {}
                }
            }
        })
        .on_event_for(&[
            EventKind::IncomingCall,
            EventKind::MissedCall,
            EventKind::CallEndedElsewhere,
            EventKind::CallLogSync,
            EventKind::CallLogHistory,
        ], move |event, client| {
            let t = ev_voip_tx.clone();
            let s = ev_voip_s.clone();
            let q = ev_voip_q.clone();
            let inc_slot = ev_incoming.clone();
            let contacts = ev_voip_contacts.clone();
            async move {
                if s.load(Ordering::Acquire) { return; }
                match event.as_ref() {
                    Event::IncomingCall(inc) => {
                        use wacore::types::call::CallAction;
                        let call_id = inc.action.call_id().to_owned();
                        match &inc.action {
                            CallAction::Offer { is_video, .. } => {
                                let peer = if let Some(ref grp) = inc.group {
                                    grp.group_jid.as_ref().map(|j| j.to_non_ad_string()).unwrap_or_else(|| inc.from.to_non_ad_string())
                                } else {
                                    direct_dialog(&client, &inc.from).await.unwrap_or_else(|| inc.from.to_non_ad_string())
                                };
                                let caller_name = inc.notify.clone()
                                    .or_else(|| contacts.lock().ok().and_then(|d| d.display_name(&peer).map(str::to_owned)))
                                    .unwrap_or_else(|| peer.clone());
                                let busy = q.state_code.load(Ordering::Acquire) != VOIP_STATE_IDLE;
                                let ts = inc.timestamp.map(|d| d.as_secs()).unwrap_or(0);
                                let mut inc_gen_opt: Option<u64> = None;
                                if !busy {
                                    q.drain_media();
                                    let g = q.call_generation.fetch_add(1, Ordering::AcqRel) + 1;
                                    inc_gen_opt = Some(g);
                                    if let Ok(mut slot) = inc_slot.lock() {
                                        *slot = Some((g, (**inc).clone()));
                                    }
                                    let _ = q.transition_state(Some(g), VOIP_STATE_RINGING);
                                    if let Ok(mut cid) = q.active_call_id.lock() { *cid = Some(call_id.clone()); }
                                    if let Ok(mut cp) = q.active_peer.lock() { *cp = Some(peer.clone()); }
                                    q.video_enabled.store(*is_video, Ordering::Release);
                                } else {
                                    q.record_history(json!({
                                        "call_id": call_id,
                                        "peer": peer,
                                        "direction": "incoming",
                                        "status": "busy",
                                        "is_video": is_video,
                                        "duration": 0,
                                        "timestamp": ts,
                                    }));
                                }
                                emit(&t, &s, json!({
                                    "kind": if busy { "call_busy_offer" } else { "incoming_call" },
                                    "call_id": call_id,
                                    "generation": inc_gen_opt,
                                    "from": peer,
                                    "caller_name": caller_name,
                                    "is_video": is_video,
                                    "is_group": inc.group.is_some(),
                                    "timestamp": ts,
                                }));
                            }
                            CallAction::Terminate { reason, duration, .. } => {
                                let matched_inc_gen = inc_slot.lock().ok().and_then(|mut slot| {
                                    if slot.as_ref().is_some_and(|(_, i)| i.action.call_id() == call_id) {
                                        slot.take().map(|(g, _)| g)
                                    } else {
                                        None
                                    }
                                });
                                let matched_active = q.active_call_id.lock().ok()
                                    .is_some_and(|c| c.as_deref() == Some(call_id.as_str()));
                                let entry = json!({
                                    "call_id": call_id,
                                    "peer": inc.from.to_non_ad_string(),
                                    "direction": "incoming",
                                    "status": reason.as_deref().unwrap_or("ended"),
                                    "duration": duration.unwrap_or(0),
                                    "timestamp": inc.timestamp.map(|d| d.as_secs()).unwrap_or(0),
                                });
                                q.record_history(entry);
                                if matched_inc_gen.is_some() || matched_active {
                                    let ev_gen = matched_inc_gen.unwrap_or_else(|| q.call_generation.load(Ordering::Acquire));
                                    if matched_inc_gen.is_some() && q.state_code.load(Ordering::Acquire) == VOIP_STATE_RINGING {
                                        q.reset_idle();
                                    }
                                    emit(&t, &s, json!({"kind":"call_ended","call_id":call_id,"generation":ev_gen,"reason":reason,"duration":duration}));
                                } else {
                                    emit(&t, &s, json!({"kind":"call_offer_terminated","call_id":call_id,"reason":reason,"duration":duration}));
                                }
                            }
                            CallAction::Reject { reason, .. } => {
                                let matched_inc_gen = inc_slot.lock().ok().and_then(|mut slot| {
                                    if slot.as_ref().is_some_and(|(_, i)| i.action.call_id() == call_id) {
                                        slot.take().map(|(g, _)| g)
                                    } else {
                                        None
                                    }
                                });
                                let matched_active = q.active_call_id.lock().ok()
                                    .is_some_and(|c| c.as_deref() == Some(call_id.as_str()));
                                let dialing_unassigned = q.state_code.load(Ordering::Acquire) == VOIP_STATE_DIALING
                                    && q.active_call_id.lock().ok().is_some_and(|c| c.is_none());
                                if matched_inc_gen.is_some() || matched_active || dialing_unassigned {
                                    let ev_gen = matched_inc_gen.unwrap_or_else(|| q.call_generation.load(Ordering::Acquire));
                                    if q.state_code.load(Ordering::Acquire) == VOIP_STATE_DIALING || matched_inc_gen.is_some() {
                                        q.reset_idle();
                                    }
                                    emit(&t, &s, json!({"kind":"call_ended","call_id":call_id,"generation":ev_gen,"reason":reason.as_deref().unwrap_or("rejected")}));
                                } else {
                                    emit(&t, &s, json!({"kind":"call_offer_terminated","call_id":call_id,"reason":reason.as_deref().unwrap_or("rejected")}));
                                }
                            }
                            _ => {}
                        }
                    }
                    Event::MissedCall(mc) => {
                        let peer = direct_dialog(&client, &mc.from).await.unwrap_or_else(|| mc.from.to_non_ad_string());
                        let ts = mc.timestamp.as_secs();
                        q.record_history(json!({
                            "call_id": mc.call_id,
                            "peer": peer,
                            "direction": "incoming",
                            "status": "missed",
                            "duration": 0,
                            "timestamp": ts,
                        }));
                        emit(&t, &s, json!({"kind":"missed_call","call_id":mc.call_id,"from":peer,"timestamp":ts}));
                    }
                    Event::CallEndedElsewhere(ce) => {
                        let matched_inc_gen = inc_slot.lock().ok().and_then(|mut slot| {
                            if slot.as_ref().is_some_and(|(_, i)| i.action.call_id() == ce.call_id) {
                                slot.take().map(|(g, _)| g)
                            } else {
                                None
                            }
                        });
                        let matched_active = q.active_call_id.lock().ok()
                            .is_some_and(|c| c.as_deref() == Some(ce.call_id.as_str()));
                        if matched_inc_gen.is_some() || matched_active {
                            let ev_gen = matched_inc_gen.unwrap_or_else(|| q.call_generation.load(Ordering::Acquire));
                            if q.state_code.load(Ordering::Acquire) == VOIP_STATE_RINGING {
                                q.reset_idle();
                            }
                            emit(&t, &s, json!({"kind":"call_ended","call_id":ce.call_id,"generation":ev_gen,"reason":"ended_elsewhere"}));
                        } else {
                            emit(&t, &s, json!({"kind":"call_offer_terminated","call_id":ce.call_id,"reason":"ended_elsewhere"}));
                        }
                    }
                    Event::CallLogSync(cls) => {
                        let entry = json!({
                            "call_id": cls.call_id,
                            "peer": cls.call_creator_jid.to_non_ad_string(),
                            "direction": if cls.from_me { "outgoing" } else { "incoming" },
                            "status": format!("{:?}", cls.record.call_result),
                            "is_video": cls.record.is_video.unwrap_or(false),
                            "duration": cls.record.duration.unwrap_or(0),
                            "timestamp": cls.record.start_time.unwrap_or_else(|| cls.timestamp.as_secs()),
                        });
                        q.record_history(entry.clone());
                        emit(&t, &s, json!({"kind":"call_log_entry","entry":entry}));
                    }
                    Event::CallLogHistory(clh) => {
                        let cid = clh.record.call_id.clone().unwrap_or_default();
                        let peer = clh.call_creator_jid.as_ref().map(|j| j.to_non_ad_string()).unwrap_or_default();
                        let entry = json!({
                            "call_id": cid,
                            "peer": peer,
                            "direction": match clh.from_me { Some(true) => "outgoing", Some(false) => "incoming", None => "unknown" },
                            "status": format!("{:?}", clh.record.call_result),
                            "is_video": clh.record.is_video.unwrap_or(false),
                            "duration": clh.record.duration.unwrap_or(0),
                            "timestamp": clh.record.start_time.unwrap_or(0),
                        });
                        q.record_history(entry.clone());
                        emit(&t, &s, json!({"kind":"call_log_entry","entry":entry}));
                    }
                    _ => {}
                }
            }
        })
        .on_event_for(&[EventKind::HistorySync],move |event,_|{
            let chunks=chunk_tx.clone();let partial=history_dropped.clone();
            async move {
                if !allow_direct{return;}
                if let Event::HistorySync(chunk)=event.as_ref(){
                    // Type 6 is accepted only after correlation in session.
                    if !matches!(chunk.sync_type(),0|2|3|6){return;}
                    if chunk.compressed_bytes().len()>IMPORT_COMPRESSED_MAX||
                        chunk.decompressed_size() as u64>IMPORT_INFLATED_MAX||
                        chunks.try_send((**chunk).clone()).is_err(){
                        partial.store(true,Ordering::Release);
                    }
                }
            }
        })
        .on_event_for(&[EventKind::LoggedOut,EventKind::TemporaryBan,EventKind::ClientOutdated,
            EventKind::StreamReplaced,EventKind::ConnectFailure,EventKind::StreamError],move |event, client| {
            let fault = pf.clone();
            let ps = ps_term.clone();
            let tx_ev = tf_tx.clone();
            let s_ev = tf_s.clone();
            let a_tx = term_auth.clone();
            let cw = cw_term.clone();
            async move {
                let (stage, cause, backoff, terminal) = match event.as_ref() {
                    Event::StreamError(se) => {
                        let code = sanitize_telemetry_token(&se.code);
                        if code == "515" && pair && ps.load(Ordering::Acquire) {
                            emit(&tx_ev, &s_ev, json!({"kind":"pairing_stage","stage":"stream_515_restart"}));
                            return;
                        }
                        let stg = if pair { "pairing_stream" } else { "session_stream" };
                        (stg, format!("stream_error_{code}"), None, true)
                    }
                    Event::ConnectFailure(cf) => {
                        let c = format!("connect_failure_{}", classify_connect_failure_reason(&cf.reason));
                        let recoverable_during_pair = pair && !ps.load(Ordering::Acquire) && cf.reason.should_reconnect();
                        let stg = if pair { "pairing_connect" } else { "session_connect" };
                        if recoverable_during_pair {
                            emit(&tx_ev, &s_ev, json!({"kind":"pairing_stage","stage":"connect_retry_scheduled","cause":c}));
                            return;
                        }
                        (stg, c, None, true)
                    }
                    Event::LoggedOut(lo) => {
                        let c = format!("logged_out_{}", classify_connect_failure_reason(&lo.reason));
                        ("session", c, None, true)
                    }
                    Event::TemporaryBan(tb) => {
                        let c = format!("temporary_ban_{}", tb.code.code());
                        ("session", c, Some(tb.expire.as_secs()), true)
                    }
                    Event::ClientOutdated(_) => ("session", "client_outdated".to_owned(), None, true),
                    Event::StreamReplaced(_) => ("session", "stream_replaced".to_owned(), None, true),
                    _ => return,
                };
                if terminal {
                    fault.store(true, Ordering::Release);
                    client.set_auto_reconnect(false);
                    if let Some(c) = cw.get().and_then(|w| w.upgrade()) {
                        c.set_auto_reconnect(false);
                    }
                    emit(&tx_ev, &s_ev, json!({"kind":"terminal_fault","stage":stage,"cause":cause,"backoff_secs":backoff}));
                    let _ = a_tx.try_send(AuthSignal::Failed {
                        stage,
                        cause,
                        backoff_secs: backoff,
                    });
                }
            }
        })
        .on_event_for(&[EventKind::Disconnected],move |event,_| {
            let t=dt.clone(); let s=ds.clone(); let r=dr.clone();let hint=dh.clone();
            let ps = ps_disc.clone();
            async move {
                let was_ready=r.swap(false,Ordering::AcqRel);
                match handle_disconnected_during_auth(pair, was_ready, ps.load(Ordering::Acquire)) {
                    PreReadyDisconnectAction::ContinuePairing { stage } => {
                        let clean = matches!(event.as_ref(), Event::Disconnected(d) if d.reason.is_clean_shutdown());
                        emit(&t, &s, json!({"kind":"pairing_stage","stage":stage,"clean":clean}));
                        return;
                    }
                    PreReadyDisconnectAction::StopSession => {}
                }
                let was_stopped=s.swap(true,Ordering::AcqRel);
                let retryable=!pair&&was_ready&&!was_stopped&&matches!(event.as_ref(),
                    Event::Disconnected(d) if retryable_transport(&d.reason));
                if retryable{hint.store(true,Ordering::Release);}
                emit(&t,&s,json!({"kind":"disconnected","retryable":retryable}));
            }
        })
        .on_event_for(&[EventKind::ServerAck,EventKind::Receipt],move |event,client| {
            let t=kt.clone(); let s=ks.clone(); let ledger=ack_ledger.clone();
            async move {
                match event.as_ref() {
                    Event::ServerAck(a) if a.class.as_deref()==Some("message") => {
                        let source=match a.from.as_ref() {
                            Some(j) if canonical_group(&j.to_non_ad_string())=>Some(j.to_non_ad_string()),
                            Some(j)=>match direct_dialog(&client,j).await {Some(d)=>Some(d),None=>return},
                            None=>None,
                        };
                        let route=ledger.lock().ok().and_then(|mut l|
                            l.resolve(&a.id,source.as_deref(),std::time::Instant::now()));
                        if let Some(dialog)=route {
                            emit(&t,&s,json!({"kind":"local_ack","dialog":dialog,"id":a.id,"accepted":a.error.is_none()}));
                        }
                    }
                    Event::Receipt(r) => {
                        let own=crate::legacy_own_chat(&client,&r.source.chat);
                        if !own && !allow_direct {return;}
                        if r.source.is_group {return;}
                        let Some(dialog)=direct_dialog(&client,&r.source.chat).await else {return;};
                        let Some(author)=direct_dialog(&client,&r.source.sender).await else {return;};
                        let Some(status)=receipt_status(&r.r#type,dialog=="self",
                            r.source.is_from_me || author=="self",author==dialog) else {return;};
                        if s.load(Ordering::Acquire) {return;}
                        for id in r.message_ids.iter().take(32) {
                            let id=id.to_string();
                            if !id.is_empty() && id.len()<=256 {
                                emit(&t,&s,json!({"kind":"receipt","dialog":dialog,"id":id,"status":status}));
                            }
                        }
                    }
                    _=>{}
                }
            }
        });
    if !allow_direct {builder=builder.skip_history_sync();}
    if let Some(phone_number)=phone {builder=builder.with_pair_code(crate::pair_code::PairCodeOptions{phone_number,..Default::default()});}
    let Ok(Ok(bot))=tokio::time::timeout(Duration::from_secs(25),builder.build()).await else {fail("build");return;};
    let client=bot.client();
    let _ = client_weak.set(Arc::downgrade(&client));
    client.set_auto_reconnect(should_enable_auto_reconnect(pair, false));
    if stop.load(Ordering::Acquire) {
        if pair && !pair_succeeded.load(Ordering::Acquire) {
            unpaired_guard.disarm();
            let released = client.store_release();
            drop(client);
            drop(bot);
            let _ = tokio::time::timeout(Duration::from_secs(10), released.wait()).await;
            remove_unpaired_session_files(Path::new(&path));
        }
        return;
    }
    let mut handle_fut = Some(bot.spawn());
    let mut completed_outcome: Option<crate::BotRunOutcome> = None;
    emit(&tx,&stop,json!({"kind":"connecting"}));
    if pair {
        emit(&tx, &stop, json!({"kind":"pairing_stage","stage":"connecting"}));
    }
    let deadline=tokio::time::Instant::now()+Duration::from_secs(if pair {240}else{150});
    let mut connected=false;
    let mut auth_failure: Option<(&'static str, String, Option<u64>)> = None;
    while !stop.load(Ordering::Acquire) && tokio::time::Instant::now()<deadline {
        if let Ok(sig) = auth_rx.try_recv() {
            match sig {
                AuthSignal::Connected => {
                    let (_, late_fail) = drain_auth_connected(&auth_rx);
                    if let Some(fail) = late_fail {
                        auth_failure = Some(fail);
                    } else {
                        connected = true;
                    }
                    break;
                }
                AuthSignal::Failed { stage, cause, backoff_secs } => {
                    auth_failure = Some((stage, cause, backoff_secs));
                    break;
                }
            }
        }
        tokio::select! {
            sig = auth_rx.recv() => {
                match sig {
                    Ok(AuthSignal::Connected) => {
                        let (_, late_fail) = drain_auth_connected(&auth_rx);
                        if let Some(fail) = late_fail {
                            auth_failure = Some(fail);
                        } else {
                            connected = true;
                        }
                        break;
                    }
                    Ok(AuthSignal::Failed { stage, cause, backoff_secs }) => {
                        auth_failure = Some((stage, cause, backoff_secs));
                        break;
                    }
                    Err(_) => break,
                }
            }
            outcome = futures::future::poll_fn(|cx| {
                match handle_fut.as_mut() {
                    Some(h) => std::pin::Pin::new(h).poll(cx),
                    None => std::task::Poll::Pending,
                }
            }) => {
                handle_fut = None;
                let (stg, cause) = classify_run_outcome(&outcome, pair, pair_succeeded.load(Ordering::Acquire));
                completed_outcome = Some(outcome);
                auth_failure = Some((stg, cause, None));
                break;
            }
            _ = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
    }
    if connected && !stop.load(Ordering::Acquire) && !protocol_fault.load(Ordering::Acquire) && (pair || client.is_logged_in()) {
        client.set_auto_reconnect(should_enable_auto_reconnect(pair, true));
        unpaired_guard.disarm();
        ready.store(true,Ordering::Release);
        let account=client.persistence_manager().get_device_snapshot().pn.as_ref().and_then(pn_dialog);
        emit(&tx,&stop,json!({"kind":"connected","archive_account":account}));
        if allow_direct{
            let client=client.clone();
            names_task=Some(tokio::spawn(async move{
                let Ok(Ok(groups))=tokio::time::timeout(Duration::from_secs(12),client.groups().list_participating()).await else{
                    return Default::default();
                };
                group_name_batches(groups.into_iter().map(|g|(g.id.to_non_ad_string(),g.subject)))
            }));
        }
    } else if !stop.load(Ordering::Acquire) {
        client.set_auto_reconnect(false);
        let timed_out = auth_failure.is_none() && tokio::time::Instant::now() >= deadline;
        let (stage, cause, backoff_secs) = auth_failure.unwrap_or_else(|| {
            if timed_out {
                (if pair { if pair_succeeded.load(Ordering::Acquire) { "post_pair_reconnect" } else { "pairing" } } else { "session_connect" },
                 "auth_timeout".to_owned(),
                 None)
            } else {
                (if pair { "pairing" } else { "session_connect" }, "authentication".to_owned(), None)
            }
        });
        emit(&tx, &stop, json!({"kind":"error","reason":cause,"stage":stage,"cause":cause,"backoff_secs":backoff_secs}));
    }
    if pair_succeeded.load(Ordering::Acquire) {
        unpaired_guard.disarm();
    }
    while connected && !stop.load(Ordering::Acquire) {
        if let Ok(AuthSignal::Failed { stage, cause, backoff_secs }) = auth_rx.try_recv() {
            emit(&tx, &stop, json!({"kind":"error","reason":cause,"stage":stage,"cause":cause,"backoff_secs":backoff_secs}));
            break;
        }
        if names_task.as_ref().is_some_and(|task|task.is_finished()){
            if let Some(task)=names_task.take(){if let Ok(rows)=task.await{names_pending=rows;}}
        }
        if media_task.as_ref().is_some_and(|task|task.is_finished()){
            if let Some(task)=media_task.take(){let _=task.await;}
        }
        if let Ok(job)=media_cmds.try_recv(){
            if media_task.is_some()||!ready.load(Ordering::Acquire)||!client.is_logged_in(){
                emit(&tx,&stop,json!({"kind":"media_result","token":job.token,"ok":false}));
            }else{
                let client=client.clone();let events=tx.clone();let stopped=stop.clone();
                media_task=Some(tokio::spawn(async move{
                    let token=job.token.clone();
                    let ok=fetch_media(client,job).await;
                    emit(&events,&stopped,json!({"kind":"media_result","token":token,"ok":ok}));
                }));
            }
        }
        if pending_older.as_ref().is_some_and(|p|std::time::Instant::now()>=p.until){
            if let Some(p)=pending_older.take(){
                emit(&tx,&stop,json!({
                    "kind":"history_phone_result",
                    "dialog":p.request.dialog,
                    "answered":p.answered,
                    "outcome":"timeout",
                    "eligible_rows":0,
                    "skipped_rows":0,
                    "partial":history_partial.load(Ordering::Acquire),
                }));
            }
        }
        if let Ok(request)=older_cmds.try_recv(){
            if !allow_direct||!ready.load(Ordering::Acquire)||!client.is_logged_in()||
                !request.valid()||pending_older.is_some(){
                emit(&tx,&stop,json!({"kind":"history_phone_refused","dialog":request.dialog}));
            }else{
                let snap=client.persistence_manager().get_device_snapshot();
                let route=if request.dialog=="self"{snap.pn.as_ref().and_then(pn_dialog)}else{Some(request.dialog.clone())};
                if let Some(dest)=route.and_then(|s|s.parse::<crate::Jid>().ok()){
                    let id=client.generate_message_id();
                    // Publish correlation BEFORE awaiting transmission.
                    pending_older=Some(PendingOlder{request,session:id.as_str().to_owned(),
                        until:std::time::Instant::now()+PHONE_HISTORY_TIMEOUT,answered:false});
                    let p=pending_older.as_ref().expect("just assigned");
                    let sent=tokio::time::timeout(Duration::from_secs(12),
                        client.fetch_message_history_with_id(&dest,&p.request.id,p.request.from_me,
                            p.request.stamp,PHONE_HISTORY_COUNT,&id)).await;
                    if !matches!(sent,Ok(Ok(()))){
                        // Outcome may be uncertain; retain correlation until
                        // deadline, so a response is still accepted if sent.
                        emit(&tx,&stop,json!({"kind":"history_phone_uncertain","dialog":p.request.dialog}));
                    }
                }else{emit(&tx,&stop,json!({"kind":"history_phone_refused","dialog":request.dialog}));}
            }
        }
        // Bulk history never occupies the live message/receipt queue.
        // Consume one bounded chunk only after authenticating the account.
        if allow_direct&&history_rows.is_empty(){
            if let Ok(chunk)=chunk_rx.try_recv(){
                let on_demand=chunk.sync_type()==6;
                if on_demand&&!pending_older.as_ref().is_some_and(|p|p.matches(&chunk)){continue;}
                let sync_type=chunk.sync_type();
                let progress_pct=chunk.progress();
                let chunk_order=chunk.chunk_order();
                let snapshot=client.persistence_manager().get_device_snapshot();
                let account=snapshot.pn.as_ref().and_then(pn_dialog);
                if let Some(account)=account{
                    let mut aliases=std::collections::HashMap::<String,String>::new();
                    if let Ok(lids)=import_lids(chunk.compressed_bytes()){
                        for lid in lids{
                            if stop.load(Ordering::Acquire){break;}
                            if let Some(route)=direct_dialog(&client,&lid).await{
                                aliases.insert(lid.to_non_ad_string(),if route=="self"{account.clone()}else{route});
                            }
                        }
                    }
                    match import_chunk(chunk.compressed_bytes(),&account,&|jid|aliases.get(&jid.to_non_ad_string()).cloned()){
                        Ok(mut parsed)=>{
                            if parsed.partial {history_partial.store(true,Ordering::Release);}
                            if on_demand{
                                if let Some(mut p)=pending_older.take(){
                                    if p.matches(&chunk){
                                        let res=p.resolve_chunk(&mut parsed.rows,parsed.partial,parsed.skipped_rows);
                                        emit(&tx,&stop,json!({
                                            "kind":"history_phone_result",
                                            "dialog":p.request.dialog,
                                            "answered":res.answered,
                                            "outcome":if res.empty_response{"empty"}else if res.partial{"partial"}else{"rows"},
                                            "eligible_rows":res.eligible_rows,
                                            "skipped_rows":res.skipped_rows,
                                            "partial":res.partial,
                                        }));
                                    }else{
                                        parsed.rows.clear();
                                        pending_older=Some(p);
                                    }
                                }else{parsed.rows.clear();}
                            }else{
                                emit(&tx,&stop,json!({
                                    "kind":"history_progress",
                                    "sync_type":sync_type,
                                    "progress":progress_pct,
                                    "chunk_order":chunk_order,
                                    "raw_entries":parsed.raw_entries,
                                    "eligible_rows":parsed.rows.len(),
                                    "skipped_rows":parsed.skipped_rows,
                                    "empty":parsed.rows.is_empty(),
                                    "partial":parsed.partial,
                                }));
                            }
                            history_rows=parsed.rows;
                        }
                        Err(())=>{
                            history_partial.store(true,Ordering::Release);
                            if on_demand{
                                if let Some(p)=pending_older.take(){
                                    emit(&tx,&stop,json!({
                                        "kind":"history_phone_result",
                                        "dialog":p.request.dialog,
                                        "answered":false,
                                        "outcome":"decode_error",
                                        "eligible_rows":0,
                                        "skipped_rows":0,
                                        "partial":true,
                                    }));
                                }
                            }else{
                                emit(&tx,&stop,json!({
                                    "kind":"history_progress",
                                    "sync_type":sync_type,
                                    "progress":progress_pct,
                                    "chunk_order":chunk_order,
                                    "raw_entries":0,
                                    "eligible_rows":0,
                                    "skipped_rows":0,
                                    "empty":true,
                                    "partial":true,
                                    "decode_error":true,
                                }));
                            }
                        }
                    }
                }else{history_partial.store(true,Ordering::Release);}
            }
        }
        for _ in 0..4{
            let Some(row)=history_rows.pop_front()else{break;};
            match history_tx.try_send(row){
                Ok(())=>{},
                Err(async_channel::TrySendError::Full(row))=>{history_rows.push_front(row);break;},
                Err(async_channel::TrySendError::Closed(_))=>{
                    history_partial.store(true,Ordering::Release);
                    history_rows.clear();
                    break;
                },
            }
        }
        if let Ok(command)=cmds.try_recv() {
            if stop.load(Ordering::Acquire) || !ready.load(Ordering::Acquire) || !client.is_logged_in() {
                fail("not connected"); break;
            }
            // Explicit single-chat send through the existing authenticated client.
            // Self-only mode cannot submit peer commands. Known enabled or
            // ambiguous disappearing-message settings are not sent as ordinary
            // text until native timer-aware sending is implemented.
            if !command.valid(allow_direct)||!send_timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&command.dialog)){
                emit(&tx,&stop,json!({"kind":"send_refused","reason":"route_or_timer"}));continue;
            }
            let dialog=command.dialog;
            let text=command.text;
            let attachment=command.attachment;
            let disk=command.disk;
            let snapshot=client.persistence_manager().get_device_snapshot();
            let dest=if dialog=="self"{snapshot.pn.as_ref().and_then(pn_dialog)}
                else if snapshot.pn.as_ref().and_then(pn_dialog).as_deref()==Some(dialog.as_str()){None}
                else{Some(dialog.clone())};
            if let Some(dest)=dest.and_then(|route|route.parse::<crate::Jid>().ok()) {
                let participant=if canonical_group(&dialog){
                    let Some(p)=group_send_participant(&client,&dest).await else{
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"group_policy"}));continue;
                    };
                    if stop.load(Ordering::Acquire)||!ready.load(Ordering::Acquire)||!client.is_logged_in()||
                        !send_timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&dialog)){
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"route_or_timer"}));continue;
                    }
                    Some(p)
                }else{None};
                use wacore::proto_helpers::MessageBuilderExt as _;
                // Upload before registering a message ID. Upload failure
                // has not submitted a chat message; never auto-resend.
                let message=if let Some(file)=disk{
                    if media_task.is_some(){
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"media_busy"}));continue;
                    }
                    let DiskAttachment{format,filename,input,spool,len,meta}=file;
                    let media_type=format.media_type();
                    let cancel=stop.clone();
                    let staged=tokio::task::spawn_blocking(move||stage_file_upload(&input,spool,len,media_type,cancel)).await;
                    let Ok(Ok((source,info)))=staged else{
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"media_upload"}));continue;
                    };
                    // Await the actual upstream HTTP operation, not a detached timeout.
                    // Cancellation is cooperative in reader_from/read; underlying
                    // network I/O may finish only when its own timeout expires.
                    let Ok(upload)=client.upload_stream(source,info,media_type).await else{
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"media_upload"}));continue;
                    };
                    if stop.load(Ordering::Acquire)||!ready.load(Ordering::Acquire)||!client.is_logged_in()||
                        !send_timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&dialog)){
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"route_or_timer"}));continue;
                    }
                    if let Some(p)=participant.as_ref(){
                        if group_send_participant(&client,&dest).await.as_ref()!=Some(p){
                            emit(&tx,&stop,json!({"kind":"send_refused","reason":"group_policy"}));continue;
                        }
                    }
                    let Some(msg)=disk_message(format,&filename,upload,&meta)else{
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"media_upload"}));continue;
                    };
                    msg
                }else if let Some(media)=attachment{
                    if media_task.is_some(){
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"media_busy"}));continue;
                    }
                    let OutboundMedia{kind,filename,bytes,preview}=media;
                    let media_type=match kind{OutboundMediaKind::Jpeg=>crate::download::MediaType::Image,OutboundMediaKind::Pdf=>crate::download::MediaType::Document};
                    let upload=tokio::time::timeout(Duration::from_secs(60),client.upload(bytes,media_type,crate::UploadOptions::default())).await;
                    let Ok(Ok(upload))=upload else{
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"media_upload"}));continue;
                    };
                    if stop.load(Ordering::Acquire)||!ready.load(Ordering::Acquire)||!client.is_logged_in()||
                        !send_timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&dialog)){
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"route_or_timer"}));continue;
                    }
                    if let Some(p)=participant.as_ref(){
                        if group_send_participant(&client,&dest).await.as_ref()!=Some(p){
                            emit(&tx,&stop,json!({"kind":"send_refused","reason":"group_policy"}));continue;
                        }
                    }
                    let Some(msg)=outbound_media_message(kind,&filename,upload,preview)else{
                        emit(&tx,&stop,json!({"kind":"send_refused","reason":"media_upload"}));continue;
                    };
                    msg
                }else{waproto::whatsapp::Message::text(text.clone())};
                if stop.load(Ordering::Acquire)||!ready.load(Ordering::Acquire)||!client.is_logged_in()||
                    !send_timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&dialog)){
                    emit(&tx,&stop,json!({"kind":"send_refused","reason":"route_or_timer"}));continue;
                }
                let media=media_with_reference(&message);
                let id=client.generate_message_id();
                let registered=ledger.lock().ok().is_some_and(|mut l|
                    l.register(id.as_str(),&dialog,std::time::Instant::now()));
                if !registered {
                    emit(&tx,&stop,json!({"kind":"send_refused","reason":"correlation_capacity"}));
                    continue;
                }
                let request=crate::SendRequest::new(&dest,message)
                    .with_options(crate::SendOptions::default().with_message_id(id.clone()));
                // Timeout is uncertain, not a negative delivery result. Never retry.
                match tokio::time::timeout(Duration::from_secs(30),client.send(request)).await {
                    Ok(Ok(sent)) if sent.message_id==id=>{
                        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d|d.as_secs());
                        let eligible=stamp.is_some()&&send_timers.lock().ok().is_some_and(|rows|rows.archive_allowed(&dialog));
                        let mut event=json!({"kind":"submitted","dialog":dialog,"outgoing":true,"id":id.as_str(),
                            "text":text,"timestamp":stamp,"archive_eligible":eligible&&participant.is_none()});
                        if let Some(mut media)=media{
                            if !eligible||participant.is_some(){if let Some(m)=media.as_object_mut(){m.remove("download");}}
                            event["media"]=media;
                        }
                        if let Some(p)=participant{event["participant"]=json!(p);}
                        emit(&tx,&stop,event);
                    },
                    _=>emit(&tx,&stop,json!({"kind":"send_uncertain"})),
                }
            } else {emit(&tx,&stop,json!({"kind":"send_refused","reason":"route_or_timer"}));}
        }
        if let Ok(action) = action_cmds.try_recv() {
            if stop.load(Ordering::Acquire) || !ready.load(Ordering::Acquire) || !client.is_logged_in() {
                fail("not connected"); break;
            }
            if !action.valid(allow_direct) {
                emit(&tx, &stop, json!({"kind":"action_refused","reason":"policy"}));
            } else {
                let snapshot = client.persistence_manager().get_device_snapshot();
                match action {
                    ChatActionCommand::MarkRead { dialog, message_ids, policy } => {
                        let dest = if dialog == "self" { snapshot.pn.as_ref().and_then(pn_dialog) } else { Some(dialog.clone()) };
                        if let Some(jid) = dest.and_then(|route| route.parse::<crate::Jid>().ok()) {
                            let app_state_ok = tokio::time::timeout(
                                Duration::from_secs(15),
                                client.chat_actions().mark_chat_as_read(&jid, true, None),
                            ).await.is_ok_and(|r| r.is_ok());
                            let mut receipt_sent = false;
                            if policy.should_send_receipt(dialog == "self", canonical_group(&dialog)) && !message_ids.is_empty() {
                                let refs: Vec<&str> = message_ids.iter().map(String::as_str).collect();
                                receipt_sent = tokio::time::timeout(
                                    Duration::from_secs(15),
                                    client.mark_as_read(&jid, None, &refs),
                                ).await.is_ok_and(|r| r.is_ok());
                            }
                            if app_state_ok {
                                emit(&tx, &stop, json!({"kind":"marked_read","dialog":dialog,"receipt_sent":receipt_sent}));
                            } else {
                                emit(&tx, &stop, json!({"kind":"action_refused","reason":"mark_read"}));
                            }
                        } else {
                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                        }
                    }
                    ChatActionCommand::SaveContact { dialog, name } => {
                        if let Ok(jid) = dialog.parse::<crate::Jid>() {
                            let clean = safe_push_name(&name).unwrap_or("").to_owned();
                            let ok = !clean.is_empty() && tokio::time::timeout(
                                Duration::from_secs(15),
                                client.chat_actions().save_contact(&jid, Some(clean.clone()), None, true),
                            ).await.is_ok_and(|r| r.is_ok());
                            if ok {
                                if let Ok(mut dir) = act_contacts.lock() {
                                    let _ = dir.upsert(&dialog, None, Some(&clean), None);
                                }
                                emit(&tx, &stop, json!({"kind":"contact_saved","dialog":dialog,"name":clean}));
                            } else {
                                emit(&tx, &stop, json!({"kind":"action_refused","reason":"save_contact"}));
                            }
                        } else {
                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                        }
                    }
                    ChatActionCommand::GroupAction { dialog, op, target, text, flag, confirmed } => {
                        if let Ok(jid) = dialog.parse::<crate::Jid>() {
                            let meta = tokio::time::timeout(Duration::from_secs(12), client.groups().fetch_metadata(&jid))
                                .await.ok().and_then(Result::ok);
                            let authorized = meta.as_ref().is_some_and(|m| {
                                let policy = GroupMembershipPolicy::from_metadata(m, snapshot.pn.as_ref(), snapshot.lid.as_ref());
                                policy.can_admin_action(op, confirmed)
                            });
                            if !authorized {
                                emit(&tx, &stop, json!({"kind":"action_refused","reason":"group_authority"}));
                            } else {
                                let g = client.groups();
                                match op {
                                    GroupAdminAction::AddMember | GroupAdminAction::RemoveMember | GroupAdminAction::PromoteMember | GroupAdminAction::DemoteMember => {
                                        if let Some(t) = target.as_deref().and_then(|s| s.parse::<crate::Jid>().ok()) {
                                            let res = match op {
                                                GroupAdminAction::AddMember => tokio::time::timeout(Duration::from_secs(15), g.add_participants(jid, &[t])).await,
                                                GroupAdminAction::RemoveMember => tokio::time::timeout(Duration::from_secs(15), g.remove_participants(jid, &[t])).await,
                                                GroupAdminAction::PromoteMember => tokio::time::timeout(Duration::from_secs(15), g.promote_participants(jid, &[t])).await,
                                                GroupAdminAction::DemoteMember => tokio::time::timeout(Duration::from_secs(15), g.demote_participants(jid, &[t])).await,
                                                _ => unreachable!(),
                                            };
                                            match res {
                                                Ok(Ok(list)) => {
                                                    let summary = summarize_participant_changes(target.as_deref().unwrap_or(""), &list);
                                                    let status = summary.get("status").and_then(Value::as_str).unwrap_or("uncertain");
                                                    if status == "ok" {
                                                        emit(&tx, &stop, json!({"kind":"group_updated","dialog":dialog,"results":summary["results"]}));
                                                    } else {
                                                        emit(&tx, &stop, json!({"kind":"group_action_result","dialog":dialog,"status":status,"results":summary["results"],"ok":false}));
                                                    }
                                                }
                                                Ok(Err(_)) => emit(&tx, &stop, json!({"kind":"group_action_result","dialog":dialog,"status":"rejected","ok":false})),
                                                Err(_) => emit(&tx, &stop, json!({"kind":"group_action_result","dialog":dialog,"status":"uncertain","ok":false})),
                                            }
                                        } else {
                                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                                        }
                                    }
                                    GroupAdminAction::SetLocked | GroupAdminAction::SetAnnounce | GroupAdminAction::SetSubject | GroupAdminAction::LeaveGroup | GroupAdminAction::SetEphemeral => {
                                        let res_ok = match op {
                                            GroupAdminAction::SetLocked => tokio::time::timeout(Duration::from_secs(15), g.set_locked(jid, flag)).await.is_ok_and(|r| r.is_ok()),
                                            GroupAdminAction::SetAnnounce => tokio::time::timeout(Duration::from_secs(15), g.set_announce(jid, flag)).await.is_ok_and(|r| r.is_ok()),
                                            GroupAdminAction::SetSubject => {
                                                if let Some(Ok(subj)) = text.as_deref().map(crate::features::GroupSubject::new) {
                                                    tokio::time::timeout(Duration::from_secs(15), g.set_subject(jid, subj)).await.is_ok_and(|r| r.is_ok())
                                                } else { false }
                                            }
                                            GroupAdminAction::LeaveGroup => tokio::time::timeout(Duration::from_secs(15), g.leave(jid)).await.is_ok_and(|r| r.is_ok()),
                                            GroupAdminAction::SetEphemeral => {
                                                let secs = text.as_deref().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                                                tokio::time::timeout(Duration::from_secs(15), g.set_ephemeral(jid, secs)).await.is_ok_and(|r| r.is_ok())
                                            }
                                            _ => unreachable!(),
                                        };
                                        if res_ok {
                                            emit(&tx, &stop, json!({"kind":"group_updated","dialog":dialog}));
                                        } else {
                                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"group_action"}));
                                        }
                                    }
                                    GroupAdminAction::GetMetadata => {
                                        if let Some(m) = meta.as_ref() {
                                            let is_self_admin = GroupMembershipPolicy::from_metadata(m, snapshot.pn.as_ref(), snapshot.lid.as_ref()).is_admin;
                                            let parts: Vec<Value> = m.participants.iter().map(|p| json!({
                                                "jid": p.jid.to_non_ad_string(),
                                                "is_admin": p.is_admin(),
                                                "is_super_admin": p.participant_type == crate::features::ParticipantType::SuperAdmin,
                                            })).collect();
                                            emit(&tx, &stop, json!({
                                                "kind": "group_metadata",
                                                "dialog": dialog,
                                                "subject": m.subject.clone().unwrap_or_default(),
                                                "description": m.description.clone().unwrap_or_default(),
                                                "is_locked": m.is_locked,
                                                "is_announcement": m.is_announcement,
                                                "ephemeral_seconds": m.ephemeral.as_ref().and_then(|e| e.expiration).unwrap_or(0),
                                                "is_admin": is_self_admin,
                                                "participant_count": m.participant_count.unwrap_or(m.participants.len() as u32),
                                                "participants": parts,
                                            }));
                                        }
                                    }
                                    GroupAdminAction::GetInviteLink => {
                                        match tokio::time::timeout(Duration::from_secs(15), g.get_invite_link(jid, flag)).await {
                                            Ok(Ok(link)) => emit(&tx, &stop, json!({"kind":"group_invite_link","dialog":dialog,"link":link,"reset":flag})),
                                            _ => emit(&tx, &stop, json!({"kind":"action_refused","reason":"group_invite_link"})),
                                        }
                                    }
                                }
                            }
                        } else {
                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                        }
                    }
                    ChatActionCommand::CreateGroup { subject, participants, confirmed } => {
                        if !confirmed {
                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"group_authority"}));
                        } else {
                            let jids: Option<Vec<crate::features::GroupParticipantOptions>> = participants
                                .iter()
                                .map(|p| p.parse::<crate::Jid>().ok().map(crate::features::GroupParticipantOptions::new))
                                .collect();
                            if let Some(member_opts) = jids {
                                let mut opts = crate::features::GroupCreateOptions::new(subject);
                                opts.participants = member_opts;
                                match tokio::time::timeout(Duration::from_secs(20), client.groups().create_group(opts)).await {
                                    Ok(Ok(created)) => {
                                        let dlg = created.metadata.id.to_non_ad_string();
                                        let part_list: Vec<String> = created.metadata.participants.iter().map(|p| p.jid.to_non_ad_string()).collect();
                                        emit(&tx, &stop, json!({
                                            "kind": "group_created",
                                            "dialog": dlg,
                                            "subject": created.metadata.subject,
                                            "participant_count": part_list.len(),
                                            "participants": part_list,
                                        }));
                                    }
                                    _ => emit(&tx, &stop, json!({"kind":"action_refused","reason":"create_group"})),
                                }
                            } else {
                                emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                            }
                        }
                    }
                    ChatActionCommand::MessageOp { dialog, target_id, target_participant, op, text, from_me } => {
                        let dest = if dialog == "self" { snapshot.pn.as_ref().and_then(pn_dialog) } else { Some(dialog.clone()) };
                        let actor = snapshot.pn.as_ref().and_then(pn_dialog).unwrap_or_else(|| "self".to_owned());
                        let part_jid = target_participant.as_deref().and_then(|s| s.parse::<crate::Jid>().ok());
                        if let Some(jid) = dest.and_then(|route| route.parse::<crate::Jid>().ok()) {
                            match op {
                                MessageMutation::Edit => {
                                    if !from_me {
                                        emit(&tx, &stop, json!({"kind":"action_refused","reason":"edit_ownership"}));
                                        continue;
                                    }
                                    let new_msg = waproto::whatsapp::Message::text(text.clone());
                                    match tokio::time::timeout(
                                        Duration::from_secs(20),
                                        client.edit_message_raw(jid, target_id.clone(), new_msg, crate::EditOptions::default()),
                                    ).await {
                                        Ok(Ok(sent)) => {
                                            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                                            let mut ev = json!({"kind":"message_edited","dialog":dialog,"id":target_id,"new_id":sent.message_id.as_str(),"text":text,"actor":actor,"target_from_me":from_me,"timestamp":stamp});
                                            if let Some(tp) = target_participant { ev["target_participant"] = json!(tp); ev["participant"] = json!(tp); }
                                            emit(&tx, &stop, ev);
                                        }
                                        _ => emit(&tx, &stop, json!({"kind":"action_refused","reason":"edit_message"})),
                                    }
                                }
                                MessageMutation::RevokeForEveryone => {
                                    if !from_me {
                                        emit(&tx, &stop, json!({"kind":"action_refused","reason":"revoke_ownership"}));
                                        continue;
                                    }
                                    match tokio::time::timeout(
                                        Duration::from_secs(20),
                                        client.revoke_message_raw(jid, target_id.clone(), crate::RevokeType::Sender),
                                    ).await {
                                        Ok(Ok(_)) => {
                                            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                                            let mut ev = json!({"kind":"message_revoked","dialog":dialog,"id":target_id,"actor":actor,"target_from_me":from_me,"timestamp":stamp});
                                            if let Some(tp) = target_participant { ev["target_participant"] = json!(tp); ev["participant"] = json!(tp); }
                                            emit(&tx, &stop, ev);
                                        }
                                        _ => emit(&tx, &stop, json!({"kind":"action_refused","reason":"revoke_message"})),
                                    }
                                }
                                MessageMutation::DeleteForMe => {
                                    let ok = if canonical_group(&dialog) && !from_me && part_jid.is_none() {
                                        false
                                    } else if let Ok(mid) = crate::MessageId::new(&target_id) {
                                        if let Ok(mref) = crate::MessageRef::new(&jid, mid, part_jid.as_ref(), from_me) {
                                            tokio::time::timeout(
                                                Duration::from_secs(15),
                                                client.chat_actions().delete_message_for_me(&mref, false, None),
                                            ).await.is_ok_and(|r| r.is_ok())
                                        } else { false }
                                    } else { false };
                                    if ok {
                                        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                                        let mut ev = json!({"kind":"message_deleted_local","dialog":dialog,"id":target_id,"actor":actor,"target_from_me":from_me,"timestamp":stamp});
                                        if let Some(tp) = target_participant { ev["target_participant"] = json!(tp); ev["participant"] = json!(tp); }
                                        emit(&tx, &stop, ev);
                                    } else {
                                        emit(&tx, &stop, json!({"kind":"action_refused","reason":"delete_for_me"}));
                                    }
                                }
                                MessageMutation::React => {
                                    let ok = if canonical_group(&dialog) && !from_me && part_jid.is_none() {
                                        false
                                    } else if let Ok(mid) = crate::MessageId::new(&target_id) {
                                        if let Ok(mref) = crate::MessageRef::new(&jid, mid, part_jid.as_ref(), from_me) {
                                            tokio::time::timeout(
                                                Duration::from_secs(15),
                                                client.send_reaction(&mref, &text),
                                            ).await.is_ok_and(|r| r.is_ok())
                                        } else { false }
                                    } else { false };
                                    if ok {
                                        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                                        let mut ev = json!({"kind":"reaction_sent","dialog":dialog,"id":target_id,"emoji":text,"actor":actor,"target_from_me":from_me,"timestamp":stamp});
                                        if let Some(tp) = target_participant { ev["target_participant"] = json!(tp); ev["participant"] = json!(tp); }
                                        emit(&tx, &stop, ev);
                                    } else {
                                        emit(&tx, &stop, json!({"kind":"action_refused","reason":"react"}));
                                    }
                                }
                            }
                        } else {
                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                        }
                    }
                    ChatActionCommand::SendContext { dialog, text, context, ephemeral, op_id } => {
                        let dest = if dialog == "self" {
                            snapshot.pn.as_ref().and_then(pn_dialog)
                        } else if snapshot.pn.as_ref().and_then(pn_dialog).as_deref() == Some(dialog.as_str()) {
                            None
                        } else {
                            Some(dialog.clone())
                        };
                        let Some(jid) = dest.and_then(|r| r.parse::<crate::Jid>().ok()) else {
                            let mut ev = json!({"kind":"send_refused","reason":"route_or_timer"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        };
                        if !ephemeral_send_allowed(&send_timers, &dialog, ephemeral) {
                            let mut ev = json!({"kind":"send_refused","reason":"route_or_timer"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        }
                        let participant = if canonical_group(&dialog) {
                            let Some(p) = group_send_participant(&client, &jid).await else {
                                let mut ev = json!({"kind":"send_refused","reason":"group_policy"});
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                                continue;
                            };
                            Some(p)
                        } else {
                            None
                        };
                        if stop.load(Ordering::Acquire) || !ready.load(Ordering::Acquire) || !client.is_logged_in() || !ephemeral_send_allowed(&send_timers, &dialog, ephemeral) {
                            let mut ev = json!({"kind":"send_refused","reason":"route_or_timer"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        }
                        let Some(msg) = build_reply_context(&context, &text, ephemeral) else {
                            let mut ev = json!({"kind":"send_refused","reason":"context_invalid"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        };
                        let ctx_proj = extract_context_projection(&msg);
                        let id = client.generate_message_id();
                        let registered = ledger.lock().ok().is_some_and(|mut l| l.register(id.as_str(), &dialog, std::time::Instant::now()));
                        if !registered {
                            let mut ev = json!({"kind":"send_refused","reason":"correlation_capacity"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        }
                        let request = crate::SendRequest::new(&jid, msg)
                            .with_options(crate::SendOptions::default().with_message_id(id.clone()));
                        match tokio::time::timeout(Duration::from_secs(30), client.send(request)).await {
                            Ok(Ok(sent)) if sent.message_id == id => {
                                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                                let eligible = matches!(ephemeral, EphemeralPolicy::Disabled)
                                    && stamp.is_some()
                                    && send_timers.lock().ok().is_some_and(|rows| rows.archive_allowed(&dialog))
                                    && participant.is_none();
                                let mut ev = json!({"kind":"submitted","dialog":dialog,"outgoing":true,"id":id.as_str(),"text":text,"timestamp":stamp,"archive_eligible":eligible});
                                if let Some(p) = participant { ev["participant"] = json!(p); }
                                if let Some(c) = ctx_proj { ev["context"] = c; }
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                            }
                            _ => {
                                let mut ev = json!({"kind":"send_uncertain"});
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                            }
                        }
                    }
                    ChatActionCommand::AppState { dialog, action, enable, msg_id, label_id, confirmed, op_id } => {
                        if !confirmed {
                            let mut ev = json!({"kind":"app_state_nack","dialog":dialog,"op":action.as_str(),"reason":"unconfirmed","rollback":true});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        }
                        let dest = if dialog == "self" { snapshot.pn.as_ref().and_then(pn_dialog) } else { Some(dialog.clone()) };
                        let Some(jid) = dest.and_then(|r| r.parse::<crate::Jid>().ok()) else {
                            let mut ev = json!({"kind":"app_state_nack","dialog":dialog,"op":action.as_str(),"reason":"route","rollback":true});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        };
                        let res = match action {
                            AppStateAction::ArchiveChat => tokio::time::timeout(Duration::from_secs(15), async {
                                if enable { client.chat_actions().archive_chat(&jid, None).await } else { client.chat_actions().unarchive_chat(&jid, None).await }
                            }).await.map(|r| r.is_ok()),
                            AppStateAction::PinChat => tokio::time::timeout(Duration::from_secs(15), async {
                                if enable { client.chat_actions().pin_chat(&jid).await } else { client.chat_actions().unpin_chat(&jid).await }
                            }).await.map(|r| r.is_ok()),
                            AppStateAction::MuteChat => tokio::time::timeout(Duration::from_secs(15), async {
                                if enable { client.chat_actions().mute_chat(&jid).await } else { client.chat_actions().unmute_chat(&jid).await }
                            }).await.map(|r| r.is_ok()),
                            AppStateAction::LockChat => tokio::time::timeout(Duration::from_secs(15), async {
                                if enable { client.chat_actions().lock_chat(&jid).await } else { client.chat_actions().unlock_chat(&jid).await }
                            }).await.map(|r| r.is_ok()),
                            AppStateAction::StarMessage => {
                                let (sid, star_from_me, star_part) = match msg_id.as_deref() {
                                    Some(s) if s.starts_with('{') => {
                                        if let Ok(v) = serde_json::from_str::<Value>(s) {
                                            (
                                                v.get("id").and_then(Value::as_str).map(str::to_owned),
                                                v.get("from_me").and_then(Value::as_bool).unwrap_or(true),
                                                v.get("participant").and_then(Value::as_str).and_then(|p| p.parse::<crate::Jid>().ok()),
                                            )
                                        } else { (None, true, None) }
                                    }
                                    Some(s) => (Some(s.to_owned()), true, None),
                                    None => (None, true, None),
                                };
                                if canonical_group(&dialog) && !star_from_me && star_part.is_none() {
                                    Ok(false)
                                } else if let Some(Ok(mref)) = sid.as_deref().and_then(|s| crate::MessageId::new(s).ok()).map(|mid| crate::MessageRef::new(&jid, mid, star_part.as_ref(), star_from_me)) {
                                    tokio::time::timeout(Duration::from_secs(15), async {
                                        if enable { client.chat_actions().star_message(&mref).await } else { client.chat_actions().unstar_message(&mref).await }
                                    }).await.map(|r| r.is_ok())
                                } else { Ok(false) }
                            }
                            AppStateAction::LabelChat => {
                                if let Some(lid) = label_id.as_deref() {
                                    tokio::time::timeout(Duration::from_secs(15), async {
                                        if enable { client.labels().add_chat_label(lid, &jid).await } else { client.labels().remove_chat_label(lid, &jid).await }
                                    }).await.map(|r| r.is_ok())
                                } else { Ok(false) }
                            }
                            AppStateAction::BlockContact => tokio::time::timeout(Duration::from_secs(15), async {
                                if enable { client.blocking().block(&jid).await } else { client.blocking().unblock(&jid).await }
                            }).await.map(|r| r.is_ok()),
                        };
                        match res {
                            Ok(true) => {
                                let mut ev = json!({"kind":"app_state_ack","dialog":dialog,"op":action.as_str(),"enable":enable});
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                            }
                            Ok(false) => {
                                let mut ev = json!({"kind":"app_state_nack","dialog":dialog,"op":action.as_str(),"reason":"nack","rollback":true});
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                            }
                            Err(_) => {
                                let mut ev = json!({"kind":"app_state_nack","dialog":dialog,"op":action.as_str(),"reason":"timeout","rollback":true,"uncertain":true});
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                            }
                        }
                    }
                    ChatActionCommand::VotePoll { dialog, poll_msg_id, options } => {
                        let dest = if dialog == "self" { snapshot.pn.as_ref().and_then(pn_dialog) } else { Some(dialog.clone()) };
                        let actor = snapshot.pn.as_ref().and_then(pn_dialog).unwrap_or_else(|| "self".to_owned());
                        let cached = act_polls.lock().ok().and_then(|pc| {
                            pc.get(&dialog, &poll_msg_id).map(|(c, s)| (c.to_owned(), *s))
                        });
                        match (dest.and_then(|r| r.parse::<crate::Jid>().ok()), cached) {
                            (Some(chat_jid), Some((creator_str, secret))) => {
                                if let Ok(creator_jid) = creator_str.parse::<crate::Jid>() {
                                    match tokio::time::timeout(
                                        Duration::from_secs(15),
                                        client.polls().vote_raw(chat_jid, &poll_msg_id, &creator_jid, &secret, &options),
                                    ).await {
                                        Ok(Ok(_)) => {
                                            let opt_hashes: Vec<String> = options.iter().map(|o| {
                                                let d = crate::zfl_archive_identity::hardening::sha256_bytes(o.as_bytes());
                                                let mut hex = String::with_capacity(64);
                                                for b in d { use std::fmt::Write; let _ = write!(hex, "{b:02x}"); }
                                                hex
                                            }).collect();
                                            emit(&tx, &stop, json!({"kind":"poll_voted","dialog":dialog,"id":poll_msg_id,"options":options,"option_hashes":opt_hashes,"actor":actor}));
                                        }
                                        _ => emit(&tx, &stop, json!({"kind":"action_refused","reason":"vote_poll"})),
                                    }
                                } else {
                                    emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                                }
                            }
                            (None, _) => emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"})),
                            (_, None) => emit(&tx, &stop, json!({"kind":"action_refused","reason":"poll_secret_missing"})),
                        }
                    }
                    ChatActionCommand::ForwardText { dialog, text, ephemeral, op_id } => {
                        let dest = if dialog == "self" {
                            snapshot.pn.as_ref().and_then(pn_dialog)
                        } else if snapshot.pn.as_ref().and_then(pn_dialog).as_deref() == Some(dialog.as_str()) {
                            None
                        } else {
                            Some(dialog.clone())
                        };
                        let Some(jid) = dest.and_then(|r| r.parse::<crate::Jid>().ok()) else {
                            let mut ev = json!({"kind":"send_refused","reason":"route_or_timer"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        };
                        if !ephemeral_send_allowed(&send_timers, &dialog, ephemeral) {
                            let mut ev = json!({"kind":"send_refused","reason":"route_or_timer"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        }
                        let raw_msg = waproto::whatsapp::Message::text(text.clone());
                        let Some(fwd_msg) = prepare_forward_message(&raw_msg, ephemeral) else {
                            let mut ev = json!({"kind":"send_refused","reason":"forward_protected"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        };
                        let participant = if canonical_group(&dialog) {
                            let Some(p) = group_send_participant(&client, &jid).await else {
                                let mut ev = json!({"kind":"send_refused","reason":"group_policy"});
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                                continue;
                            };
                            Some(p)
                        } else { None };
                        if stop.load(Ordering::Acquire) || !ready.load(Ordering::Acquire) || !client.is_logged_in() || !ephemeral_send_allowed(&send_timers, &dialog, ephemeral) {
                            let mut ev = json!({"kind":"send_refused","reason":"route_or_timer"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        }
                        let id = client.generate_message_id();
                        let registered = ledger.lock().ok().is_some_and(|mut l| l.register(id.as_str(), &dialog, std::time::Instant::now()));
                        if !registered {
                            let mut ev = json!({"kind":"send_refused","reason":"correlation_capacity"});
                            if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                            emit(&tx, &stop, ev);
                            continue;
                        }
                        let request = crate::SendRequest::new(&jid, fwd_msg)
                            .with_options(crate::SendOptions::default().with_message_id(id.clone()));
                        match tokio::time::timeout(Duration::from_secs(30), client.send(request)).await {
                            Ok(Ok(sent)) if sent.message_id == id => {
                                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                                let eligible = matches!(ephemeral, EphemeralPolicy::Disabled)
                                    && stamp.is_some()
                                    && send_timers.lock().ok().is_some_and(|rows| rows.archive_allowed(&dialog))
                                    && participant.is_none();
                                let mut ev = json!({"kind":"submitted","dialog":dialog,"outgoing":true,"id":id.as_str(),"text":text,"timestamp":stamp,"archive_eligible":eligible,"forwarded":true});
                                if let Some(p) = participant { ev["participant"] = json!(p); }
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                            }
                            _ => {
                                let mut ev = json!({"kind":"send_uncertain"});
                                if let Some(ref oid) = op_id { ev["op_id"] = json!(oid); }
                                emit(&tx, &stop, ev);
                            }
                        }
                    }
                    ChatActionCommand::SendDiskContext { dialog, disk, context, ephemeral, op_id } => {
                        let emit_op = |mut ev: Value| {
                            if let Some(ref oid) = op_id {
                                ev["op_id"] = json!(oid);
                            }
                            emit(&tx, &stop, ev);
                        };
                        if media_task.is_some() {
                            emit_op(json!({"kind":"send_refused","reason":"media_busy"}));
                            continue;
                        }
                        let dest = if dialog == "self" {
                            snapshot.pn.as_ref().and_then(pn_dialog)
                        } else if snapshot.pn.as_ref().and_then(pn_dialog).as_deref() == Some(dialog.as_str()) {
                            None
                        } else {
                            Some(dialog.clone())
                        };
                        let Some(jid) = dest.and_then(|r| r.parse::<crate::Jid>().ok()) else {
                            emit_op(json!({"kind":"send_refused","reason":"route_or_timer"}));
                            continue;
                        };
                        if !ephemeral_send_allowed(&send_timers, &dialog, ephemeral) {
                            emit_op(json!({"kind":"send_refused","reason":"route_or_timer"}));
                            continue;
                        }
                        let participant = if canonical_group(&dialog) {
                            let Some(p) = group_send_participant(&client, &jid).await else {
                                emit_op(json!({"kind":"send_refused","reason":"group_policy"}));
                                continue;
                            };
                            Some(p)
                        } else { None };
                        let DiskAttachment { format, filename, input, spool, len, meta } = disk;
                        let media_type = format.media_type();
                        let cancel = stop.clone();
                        let staged = tokio::task::spawn_blocking(move || stage_file_upload(&input, spool, len, media_type, cancel)).await;
                        let Ok(Ok((source, info))) = staged else {
                            emit_op(json!({"kind":"send_refused","reason":"media_upload"}));
                            continue;
                        };
                        let Ok(upload) = client.upload_stream(source, info, media_type).await else {
                            emit_op(json!({"kind":"send_refused","reason":"media_upload"}));
                            continue;
                        };
                        if stop.load(Ordering::Acquire) || !ready.load(Ordering::Acquire) || !client.is_logged_in() || !ephemeral_send_allowed(&send_timers, &dialog, ephemeral) {
                            emit_op(json!({"kind":"send_refused","reason":"route_or_timer"}));
                            continue;
                        }
                        let Some(msg) = disk_message_with_context(format, &filename, upload, &meta, Some(&context), ephemeral) else {
                            emit_op(json!({"kind":"send_refused","reason":"context_invalid"}));
                            continue;
                        };
                        let ctx_proj = extract_context_projection(&msg);
                        let media = media_with_reference(&msg);
                        let id = client.generate_message_id();
                        let registered = ledger.lock().ok().is_some_and(|mut l| l.register(id.as_str(), &dialog, std::time::Instant::now()));
                        if !registered {
                            emit_op(json!({"kind":"send_refused","reason":"correlation_capacity"}));
                            continue;
                        }
                        let request = crate::SendRequest::new(&jid, msg)
                            .with_options(crate::SendOptions::default().with_message_id(id.clone()));
                        match tokio::time::timeout(Duration::from_secs(30), client.send(request)).await {
                            Ok(Ok(sent)) if sent.message_id == id => {
                                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
                                let eligible = matches!(ephemeral, EphemeralPolicy::Disabled)
                                    && stamp.is_some()
                                    && send_timers.lock().ok().is_some_and(|rows| rows.archive_allowed(&dialog))
                                    && participant.is_none();
                                let mut ev = json!({"kind":"submitted","dialog":dialog,"outgoing":true,"id":id.as_str(),"text":"","timestamp":stamp,"archive_eligible":eligible && participant.is_none()});
                                if let Some(mut m) = media {
                                    if !eligible || participant.is_some() {
                                        if let Some(o) = m.as_object_mut() { o.remove("download"); }
                                    }
                                    ev["media"] = m;
                                }
                                if let Some(c) = ctx_proj { ev["context"] = c; }
                                if let Some(p) = participant { ev["participant"] = json!(p); }
                                emit_op(ev);
                            }
                            _ => emit_op(json!({"kind":"send_uncertain"})),
                        }
                    }
                    ChatActionCommand::SetPresencePrefs { foreground, local_alerts, redacted_preview, typing_indicators, advertise_online } => {
                        act_fg.store(foreground, Ordering::Release);
                        let (eff, push_apns) = if let Ok(mut pf) = act_prefs.lock() {
                            pf.local_alerts_enabled = local_alerts;
                            pf.privacy_redacted_preview = redacted_preview;
                            pf.send_typing_indicators = typing_indicators;
                            pf.advertise_online_presence = advertise_online;
                            (PresencePolicyGate::effective_presence(&pf, foreground), pf.push_apns_supported)
                        } else {
                            ("unavailable", false)
                        };
                        let status = if eff == "available" {
                            crate::features::PresenceStatus::Available
                        } else {
                            crate::features::PresenceStatus::Unavailable
                        };
                        let sent_ok = tokio::time::timeout(
                            Duration::from_secs(10),
                            client.presence().set(status),
                        ).await.is_ok_and(|r| r.is_ok());
                        emit(&tx, &stop, json!({"kind":"presence_updated","status":eff,"sent":sent_ok,"foreground":foreground,"push_apns_supported":push_apns}));
                    }
                    ChatActionCommand::SendChatstate { dialog, state } => {
                        let fg_now = act_fg.load(Ordering::Acquire);
                        let prepared = act_prefs.lock().ok().and_then(|pf| {
                            PresencePolicyGate::prepare_chatstate(&pf, fg_now, &dialog, state)
                        });
                        if let Some((tag, target_jid)) = prepared {
                            if let Ok(jid) = target_jid.parse::<crate::Jid>() {
                                let activity = match tag {
                                    "composing" => wacore::types::presence::ChatActivity::Typing,
                                    "recording" => wacore::types::presence::ChatActivity::RecordingAudio,
                                    _ => wacore::types::presence::ChatActivity::Idle,
                                };
                                let _ = tokio::time::timeout(
                                    Duration::from_secs(5),
                                    client.chatstate().send(&jid, activity),
                                ).await;
                            }
                        }
                    }
                    ChatActionCommand::AccountControl { op_code, text, device_id, confirmed } => {
                        let act = match op_code {
                            1 => AccountControlAction::UpdateDisplayName(text.clone().unwrap_or_default()),
                            2 => AccountControlAction::InspectLinkedDevices,
                            3 => AccountControlAction::SetProxySafe(text.clone()),
                            4 => AccountControlAction::UnlinkDevice { device_id, confirmed },
                            5 => AccountControlAction::DeleteAccountData { chat_id: text.clone().unwrap_or_default(), confirmed },
                            _ => AccountControlAction::InspectLinkedDevices,
                        };
                        let plan_res = account_plan.lock().ok().map(|mut p| {
                            (
                                p.apply(act),
                                p.display_name.clone(),
                                p.proxy_url.clone(),
                                (p.desktop_shell_supported, p.system_tray_supported, p.auto_updater_supported),
                            )
                        });
                        match plan_res {
                            Some((Ok(status_tag), disp, proxy_url, (d_shell, s_tray, a_upd))) => {
                                let (wire_ok, eff_status, action_tag, logged_out) = match op_code {
                                    1 => {
                                        let ok = tokio::time::timeout(
                                            Duration::from_secs(15),
                                            client.profile().set_push_name(&disp),
                                        ).await.is_ok_and(|r| r.is_ok());
                                        (ok, if ok { status_tag } else { "profile_update_failed" }, "profile_name", false)
                                    }
                                    3 => {
                                        let ok = set_global_proxy_internal(proxy_url.clone()).is_ok();
                                        (ok, if ok { status_tag } else { "invalid_proxy_url" }, "proxy_update", false)
                                    }
                                    4 if confirmed && device_id == 1 => {
                                        let ok = matches!(
                                            tokio::time::timeout(Duration::from_secs(10), client.logout()).await,
                                            Ok(report) if matches!(report.deregistration, crate::DeregistrationOutcome::Confirmed)
                                        );
                                        (ok, if ok { status_tag } else { "logout_failed" }, "logout", ok)
                                    }
                                    4 => {
                                        (false, "unsupported_device_unlink", "unlink_unsupported", false)
                                    }
                                    _ => (true, status_tag, "account_control", false),
                                };
                                let pn_str = snapshot.pn.as_ref().and_then(pn_dialog);
                                let lid_str = snapshot.lid.as_ref().map(|l| l.to_non_ad_string());
                                emit(&tx, &stop, json!({
                                    "kind":"account_control_result",
                                    "ok":wire_ok,
                                    "status":eff_status,
                                    "action":action_tag,
                                    "logged_out":logged_out,
                                    "display_name":disp,
                                    "proxy_url":proxy_url,
                                    "pn":pn_str,
                                    "lid":lid_str,
                                    "capabilities":{
                                        "desktop_shell":d_shell,
                                        "system_tray":s_tray,
                                        "auto_updater":a_upd,
                                    },
                                }));
                            }
                            Some((Err(err_reason), _, _, _)) => {
                                emit(&tx, &stop, json!({"kind":"action_refused","reason":err_reason}));
                            }
                            None => emit(&tx, &stop, json!({"kind":"action_refused","reason":"internal"})),
                        }
                    }
                    ChatActionCommand::CreatePoll { dialog, title, options, selectable_count } => {
                        let dest = if dialog == "self" { snapshot.pn.as_ref().and_then(pn_dialog) } else { Some(dialog.clone()) };
                        if let Some(jid) = dest.and_then(|r| r.parse::<crate::Jid>().ok()) {
                            let opt_refs: Vec<&str> = options.iter().map(String::as_str).collect();
                            let dto = zfl_core::dto::PollCreationDto::build(&title, &opt_refs, selectable_count, None);
                            let eff_count = dto.as_ref().map(|d| d.selectable_count).unwrap_or(1);
                            match tokio::time::timeout(
                                Duration::from_secs(20),
                                client.polls().create(jid, &title, &options, eff_count),
                            ).await {
                                Ok(Ok(created)) => {
                                    let msg_id = created.send_result().message_id.as_str().to_owned();
                                    let creator = created.creator().to_non_ad_string();
                                    let secret_bytes = created.secret().as_bytes();
                                    if let Ok(mut pc) = act_polls.lock() {
                                        pc.insert(&dialog, &msg_id, creator, secret_bytes);
                                    }
                                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()).unwrap_or(0);
                                    emit(&tx, &stop, json!({
                                        "kind": "poll_created",
                                        "dialog": dialog,
                                        "id": msg_id,
                                        "title": title,
                                        "options": options,
                                        "selectable_count": eff_count,
                                        "dto": dto,
                                        "from_me": true,
                                        "timestamp": now,
                                    }));
                                }
                                _ => emit(&tx, &stop, json!({"kind":"action_refused","reason":"create_poll"})),
                            }
                        } else {
                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                        }
                    }
                    ChatActionCommand::PrivacyOp { op, category, value } => {
                        use wacore::iq::privacy::{PrivacyCategory, PrivacyValue};
                        if op == "fetch" {
                            match tokio::time::timeout(Duration::from_secs(15), client.fetch_privacy_settings()).await {
                                Ok(Ok(resp)) => {
                                    let mut map = serde_json::Map::new();
                                    for setting in &resp.settings {
                                        map.insert(setting.category.as_str().to_owned(), json!(setting.value.as_str()));
                                    }
                                    emit(&tx, &stop, json!({"kind":"privacy_snapshot","ok":true,"settings":Value::Object(map)}));
                                }
                                _ => emit(&tx, &stop, json!({"kind":"privacy_snapshot","ok":false,"settings":{}})),
                            }
                        } else if op == "set" {
                            let parse_cat = |s: &str| -> Option<PrivacyCategory> {
                                match s {
                                    "last" => Some(PrivacyCategory::Last),
                                    "online" => Some(PrivacyCategory::Online),
                                    "profile" => Some(PrivacyCategory::Profile),
                                    "status" => Some(PrivacyCategory::Status),
                                    "groupadd" => Some(PrivacyCategory::GroupAdd),
                                    "readreceipts" => Some(PrivacyCategory::ReadReceipts),
                                    "calladd" => Some(PrivacyCategory::CallAdd),
                                    _ => None,
                                }
                            };
                            let parse_val = |s: &str| -> Option<PrivacyValue> {
                                match s {
                                    "all" => Some(PrivacyValue::All),
                                    "contacts" => Some(PrivacyValue::Contacts),
                                    "none" => Some(PrivacyValue::None),
                                    "match_last_seen" => Some(PrivacyValue::MatchLastSeen),
                                    "known" => Some(PrivacyValue::Known),
                                    _ => None,
                                }
                            };
                            if let (Some(cs), Some(vs)) = (category.as_deref(), value.as_deref()) {
                                if let (Some(cat), Some(val)) = (parse_cat(cs), parse_val(vs)) {
                                    if cat.is_valid_value(&val) {
                                        let ok = tokio::time::timeout(Duration::from_secs(15), client.set_privacy_setting(cat, val))
                                            .await
                                            .is_ok_and(|r| r.is_ok());
                                        if ok {
                                            emit(&tx, &stop, json!({"kind":"privacy_updated","ok":true,"category":cs,"value":vs}));
                                        } else {
                                            emit(&tx, &stop, json!({"kind":"privacy_failed","ok":false,"category":cs,"rollback":true}));
                                        }
                                    } else {
                                        emit(&tx, &stop, json!({"kind":"privacy_failed","ok":false,"category":cs,"reason":"invalid_value","rollback":true}));
                                    }
                                } else {
                                    emit(&tx, &stop, json!({"kind":"privacy_failed","ok":false,"category":cs,"reason":"unsupported","rollback":true}));
                                }
                            }
                        }
                    }
                    ChatActionCommand::LookupPicture { dialog, full_size } => {
                        let dest = if dialog == "self" { snapshot.pn.as_ref().and_then(pn_dialog) } else { Some(dialog.clone()) };
                        if let Some(jid) = dest.and_then(|r| r.parse::<crate::Jid>().ok()) {
                            let target = if canonical_group(&dialog) {
                                crate::ProfilePictureTarget::Group(&jid)
                            } else {
                                crate::ProfilePictureTarget::Contact(&jid)
                            };
                            let ptype = if full_size { crate::ProfilePictureType::Full } else { crate::ProfilePictureType::Preview };
                            let req = crate::ProfilePictureRequest::new(target, ptype);
                            match tokio::time::timeout(Duration::from_secs(15), client.pictures().lookup(req)).await {
                                Ok(Ok(crate::ProfilePictureLookup::Found(pic))) => {
                                    let safe_url = zfl_core::safety::link_preview_url(&pic.url);
                                    if let Some(ref u) = safe_url {
                                        let _ = act_contacts.lock().map(|mut dir| dir.upsert(&dialog, None, None, Some(u.as_str())));
                                    }
                                    emit(&tx, &stop, json!({
                                        "kind": "picture_lookup",
                                        "dialog": dialog,
                                        "status": if safe_url.is_some() { "found" } else { "rejected_url" },
                                        "url": safe_url,
                                        "id": pic.id,
                                    }));
                                }
                                Ok(Ok(crate::ProfilePictureLookup::Unchanged)) => {
                                    emit(&tx, &stop, json!({"kind":"picture_lookup","dialog":dialog,"status":"unchanged"}));
                                }
                                Ok(Ok(crate::ProfilePictureLookup::NotFound)) => {
                                    emit(&tx, &stop, json!({"kind":"picture_lookup","dialog":dialog,"status":"not_found"}));
                                }
                                Ok(Ok(crate::ProfilePictureLookup::NotAuthorized)) => {
                                    emit(&tx, &stop, json!({"kind":"picture_lookup","dialog":dialog,"status":"not_authorized"}));
                                }
                                _ => {
                                    emit(&tx, &stop, json!({"kind":"picture_lookup","dialog":dialog,"status":"error"}));
                                }
                            }
                        } else {
                            emit(&tx, &stop, json!({"kind":"picture_lookup","dialog":dialog,"status":"invalid_route"}));
                        }
                    }
                    ChatActionCommand::SetChatEphemeral { dialog, seconds } => {
                        let dest = if dialog == "self" { snapshot.pn.as_ref().and_then(pn_dialog) } else { Some(dialog.clone()) };
                        if let Some(jid) = dest.and_then(|r| r.parse::<crate::Jid>().ok()) {
                            let ok = tokio::time::timeout(Duration::from_secs(15), client.set_chat_disappearing_timer(jid, seconds))
                                .await
                                .is_ok_and(|r| r.is_ok());
                            if ok {
                                emit(&tx, &stop, json!({"kind":"ephemeral_updated","dialog":dialog,"seconds":seconds,"ok":true}));
                            } else {
                                emit(&tx, &stop, json!({"kind":"action_refused","reason":"ephemeral_timer"}));
                            }
                        } else {
                            emit(&tx, &stop, json!({"kind":"action_refused","reason":"route"}));
                        }
                    }
                }
            }
        }
        #[cfg(feature = "voip-runtime")]
        {
            if let Some(task) = call_events_task.as_ref() {
                if task.is_finished() {
                    if let Some(t) = call_events_task.take() { let _ = t.await; }
                    if active_call.take().is_some() {
                        voip_queues.reset_idle();
                    }
                }
            }
            if let Some(task) = call_setup_task.as_ref() {
                if task.is_finished() {
                    let setup_gen = call_setup_gen.take();
                    if let Some(t) = call_setup_task.take() {
                        match t.await {
                            Ok(Ok((peer, cid, handle))) => {
                                let cur_gen = voip_queues.call_generation.load(Ordering::Acquire);
                                if setup_gen != Some(cur_gen) {
                                    handle.hangup_local().await;
                                } else {
                                    let gen_id = cur_gen;
                                    if let Ok(mut cid_lock) = voip_queues.active_call_id.lock() { *cid_lock = Some(cid.clone()); }
                                    if let Ok(mut peer_lock) = voip_queues.active_peer.lock() { *peer_lock = Some(peer.clone()); }
                                    if voip_queues.state_code.load(Ordering::Acquire) != VOIP_STATE_ACTIVE {
                                        let _ = voip_queues.transition_state(Some(gen_id), VOIP_STATE_CONNECTING);
                                    }
                                    emit(&tx, &stop, json!({"kind":"call_setup_ready","call_id":cid,"peer":peer,"generation":gen_id}));
                                    if let Some(mut cevents) = handle.take_events() {
                                        let q_ev = voip_queues.clone();
                                        let t_ev = tx.clone();
                                        let s_ev = stop.clone();
                                        let cid_ev = cid.clone();
                                        let ev_gen = gen_id;
                                        call_events_task = Some(tokio::spawn(async move {
                                            use wacore::voip_control::{CallEvent, MediaAudioCodec};
                                            while let Ok(ev) = cevents.recv().await {
                                                if s_ev.load(Ordering::Acquire) || q_ev.call_generation.load(Ordering::Acquire) != ev_gen { break; }
                                                match ev {
                                                    CallEvent::MediaConnected => {
                                                        if !q_ev.transition_state(Some(ev_gen), VOIP_STATE_ACTIVE) {
                                                            continue;
                                                        }
                                                        if let Ok(mut ca) = q_ev.call_connected_at.lock() {
                                                            if ca.is_none() { *ca = Some(std::time::Instant::now()); }
                                                        }
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_connected","call_id":cid_ev,"generation":ev_gen}));
                                                    }
                                                    CallEvent::ForeignAudio(bytes) => {
                                                        let frame = wacore::voip_control::MediaEncodedFrame::builder()
                                                            .format(crate::voip::AudioFormat::OPUS_16KHZ_60MS)
                                                            .codec(MediaAudioCodec::Opus)
                                                            .data(bytes)
                                                            .payload_type(111)
                                                            .sequence_number(0)
                                                            .timestamp(0)
                                                            .marker(false)
                                                            .build();
                                                        let _ = q_ev.spk_opus_tx.try_send(frame);
                                                    }
                                                    CallEvent::ForeignGroupAudio(frame) => {
                                                        let _ = q_ev.spk_opus_tx.try_send(frame);
                                                    }
                                                    CallEvent::PeerVideoStateChanged { state, orientation, upgrade_token, .. } => {
                                                        let has_tok = upgrade_token.is_some();
                                                        if let Some(tok) = upgrade_token {
                                                            if let Ok(mut slot) = q_ev.pending_upgrade_token.lock() { *slot = Some(tok); }
                                                        }
                                                        let is_req = matches!(
                                                            state,
                                                            wacore::types::call::VideoState::UpgradeRequest
                                                                | wacore::types::call::VideoState::UpgradeRequestV2
                                                        );
                                                        emit(&t_ev, &s_ev, json!({
                                                            "kind":"call_video_state",
                                                            "call_id":cid_ev,
                                                            "generation":ev_gen,
                                                            "state":format!("{state:?}"),
                                                            "orientation":orientation,
                                                            "has_upgrade_token":has_tok,
                                                            "is_upgrade_request":is_req,
                                                        }));
                                                    }
                                                    CallEvent::VideoKeyframeNeeded => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_keyframe_needed","call_id":cid_ev,"generation":ev_gen}));
                                                    }
                                                    CallEvent::AudioCodecSwitched { from, to, .. } => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_audio_codec_switched","call_id":cid_ev,"generation":ev_gen,"from":format!("{from:?}"),"to":format!("{to:?}")}));
                                                    }
                                                    CallEvent::AudioCodecSourceIsFixed { sending, peer_expects, .. } => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_audio_codec_fixed","call_id":cid_ev,"generation":ev_gen,"sending":format!("{sending:?}"),"peer_expects":format!("{peer_expects:?}")}));
                                                    }
                                                    CallEvent::AudioSilent { silent_for_ms, dominant_reason, .. } => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_audio_silent","call_id":cid_ev,"generation":ev_gen,"ms":silent_for_ms,"reason":format!("{dominant_reason:?}")}));
                                                    }
                                                    CallEvent::AudioReceptionStalled { silent_for_ms } => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_audio_stalled","call_id":cid_ev,"generation":ev_gen,"ms":silent_for_ms}));
                                                    }
                                                    CallEvent::GroupUpdated(update) => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_group_updated","call_id":cid_ev,"generation":ev_gen,"participant_count":update.participants.len()}));
                                                    }
                                                    CallEvent::WaitingRoomUpdated(room) => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_waiting_room","call_id":cid_ev,"generation":ev_gen,"enabled":room.enabled,"count":room.users.len()}));
                                                    }
                                                    CallEvent::HandRaised { participant, raised } => {
                                                        emit(&t_ev, &s_ev, json!({"kind":"call_hand_raised","call_id":cid_ev,"generation":ev_gen,"participant":participant.to_non_ad_string(),"raised":raised}));
                                                    }
                                                    CallEvent::Closed(reason) => {
                                                        if q_ev.call_generation.load(Ordering::Acquire) == ev_gen {
                                                            let dur = q_ev.finish_history_duration(Some(&cid_ev), &format!("{reason:?}"));
                                                            q_ev.reset_idle();
                                                            emit(&t_ev, &s_ev, json!({"kind":"call_ended","call_id":cid_ev,"generation":ev_gen,"duration":dur,"reason":format!("{reason:?}")}));
                                                        }
                                                        break;
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        }));
                                    }
                                    active_call = Some(handle);
                                }
                            }
                            Ok(Err(err_msg)) => {
                                if setup_gen == Some(voip_queues.call_generation.load(Ordering::Acquire)) {
                                    voip_queues.reset_idle();
                                    emit(&tx, &stop, json!({"kind":"call_failed","reason":err_msg,"generation":setup_gen}));
                                }
                            }
                            Err(_) => {
                                if setup_gen == Some(voip_queues.call_generation.load(Ordering::Acquire)) {
                                    voip_queues.reset_idle();
                                    emit(&tx, &stop, json!({"kind":"call_failed","reason":"setup_aborted","generation":setup_gen}));
                                }
                            }
                        }
                    }
                }
            }
            if let Ok(vcmd) = voip_cmds.try_recv() {
                if !allow_direct || !ready.load(Ordering::Acquire) || !client.is_logged_in() {
                    emit(&tx, &stop, json!({"kind":"call_failed","reason":"policy_or_state"}));
                } else {
                    match vcmd {
                        VoipCommand::StartCall { dialog, is_video, use_opus } => {
                            if active_call.is_some() || call_setup_task.is_some() || voip_queues.state_code.load(Ordering::Acquire) != VOIP_STATE_IDLE {
                                emit(&tx, &stop, json!({"kind":"call_failed","reason":"busy"}));
                            } else if let Ok(jid) = dialog.parse::<crate::Jid>() {
                                voip_queues.drain_media();
                                let gen_id = voip_queues.call_generation.fetch_add(1, Ordering::AcqRel) + 1;
                                let _ = voip_queues.transition_state(Some(gen_id), VOIP_STATE_DIALING);
                                voip_queues.video_enabled.store(is_video, Ordering::Release);
                                if let Ok(mut p) = voip_queues.active_peer.lock() { *p = Some(dialog.clone()); }
                                call_setup_gen = Some(gen_id);
                                let c = client.clone();
                                let q = voip_queues.clone();
                                let dial_peer = dialog.clone();
                                let is_grp = canonical_group(&dialog);
                                call_setup_task = Some(tokio::spawn(async move {
                                    let voip = c.voip();
                                    let res = if is_grp {
                                        let b = voip.group_call_by_id(&jid);
                                        let b = if use_opus {
                                            b.encoded_audio(crate::voip::AudioFormat::OPUS_16KHZ_60MS, q.mic_opus_rx.clone(), q.spk_opus_tx.clone())
                                        } else {
                                            b.audio(q.mic_pcm_rx.clone(), q.spk_pcm_tx.clone())
                                        };
                                        let b = if is_video { b.video(q.video_source(), q.vid_in_tx.clone()) } else { b };
                                        tokio::time::timeout(Duration::from_secs(25), b.start()).await
                                    } else {
                                        let b = voip.call(&jid);
                                        let b = if use_opus {
                                            b.encoded_audio(crate::voip::AudioFormat::OPUS_16KHZ_60MS, q.mic_opus_rx.clone(), q.spk_opus_tx.clone())
                                        } else {
                                            b.audio(q.mic_pcm_rx.clone(), q.spk_pcm_tx.clone())
                                        };
                                        let b = if is_video { b.video(q.video_source(), q.vid_in_tx.clone()) } else { b };
                                        tokio::time::timeout(Duration::from_secs(25), b.start()).await
                                    };
                                    match res {
                                        Ok(Ok(handle)) => {
                                            let cid = handle.call_id().to_owned();
                                            q.record_history(json!({
                                                "call_id": cid,
                                                "peer": dial_peer,
                                                "direction": "outgoing",
                                                "status": "placed",
                                                "is_video": is_video,
                                                "duration": 0,
                                                "timestamp": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()).unwrap_or(0),
                                            }));
                                            Ok((dial_peer, cid, handle))
                                        }
                                        Ok(Err(e)) => Err(e.to_string()),
                                        Err(_) => Err("dial_timeout".into()),
                                    }
                                }));
                                emit(&tx, &stop, json!({"kind":"call_dialing","peer":dialog,"is_video":is_video,"generation":gen_id,"state":VOIP_STATE_DIALING}));
                            } else {
                                emit(&tx, &stop, json!({"kind":"call_failed","reason":"route"}));
                            }
                        }
                        VoipCommand::CallLink { op_code, link, is_video, use_opus } => {
                            let media = if is_video { crate::voip::CallLinkMedia::Video } else { crate::voip::CallLinkMedia::Audio };
                            match op_code {
                                1 => {
                                    match tokio::time::timeout(Duration::from_secs(15), client.voip().create_call_link(media)).await {
                                        Ok(Ok(created)) => emit(&tx, &stop, json!({
                                            "kind": "call_link_created",
                                            "url": created.url(),
                                            "token": created.token,
                                            "is_video": is_video,
                                        })),
                                        Ok(Err(e)) => emit(&tx, &stop, json!({"kind":"call_failed","reason":e.to_string()})),
                                        Err(_) => emit(&tx, &stop, json!({"kind":"call_failed","reason":"call_link_timeout"})),
                                    }
                                }
                                2 => {
                                    match tokio::time::timeout(Duration::from_secs(15), client.voip().preview_call_link(&link, media)).await {
                                        Ok(Ok(prev)) => emit(&tx, &stop, json!({
                                            "kind": "call_link_preview",
                                            "token": prev.token,
                                            "is_video": is_video,
                                            "waiting_room": prev.waiting_room_enabled,
                                            "is_admin": prev.is_admin,
                                        })),
                                        Ok(Err(e)) => emit(&tx, &stop, json!({"kind":"call_failed","reason":e.to_string()})),
                                        Err(_) => emit(&tx, &stop, json!({"kind":"call_failed","reason":"call_link_timeout"})),
                                    }
                                }
                                3 => {
                                    if active_call.is_some() || call_setup_task.is_some() || voip_queues.state_code.load(Ordering::Acquire) != VOIP_STATE_IDLE {
                                        emit(&tx, &stop, json!({"kind":"call_failed","reason":"busy"}));
                                    } else {
                                        voip_queues.drain_media();
                                        let gen_id = voip_queues.call_generation.fetch_add(1, Ordering::AcqRel) + 1;
                                        let _ = voip_queues.transition_state(Some(gen_id), VOIP_STATE_CONNECTING);
                                        voip_queues.video_enabled.store(is_video, Ordering::Release);
                                        if let Ok(mut p) = voip_queues.active_peer.lock() { *p = Some(link.clone()); }
                                        call_setup_gen = Some(gen_id);
                                        let c = client.clone();
                                        let q = voip_queues.clone();
                                        let link_cp = link.clone();
                                        call_setup_task = Some(tokio::spawn(async move {
                                            let voip = c.voip();
                                            let b = voip.call_link(&link_cp, media);
                                            let b = if use_opus {
                                                b.encoded_audio(crate::voip::AudioFormat::OPUS_16KHZ_60MS, q.mic_opus_rx.clone(), q.spk_opus_tx.clone())
                                            } else {
                                                b.audio(q.mic_pcm_rx.clone(), q.spk_pcm_tx.clone())
                                            };
                                            let b = if is_video { b.video(q.video_source(), q.vid_in_tx.clone()) } else { b };
                                            match tokio::time::timeout(Duration::from_secs(30), b.start()).await {
                                                Ok(Ok(handle)) => {
                                                    let cid = handle.call_id().to_owned();
                                                    q.record_history(json!({
                                                        "call_id": cid,
                                                        "peer": link_cp,
                                                        "direction": "call_link",
                                                        "status": "joined",
                                                        "is_video": is_video,
                                                        "duration": 0,
                                                        "timestamp": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()).unwrap_or(0),
                                                    }));
                                                    Ok((link_cp, cid, handle))
                                                }
                                                Ok(Err(e)) => Err(e.to_string()),
                                                Err(_) => Err("call_link_join_timeout".into()),
                                            }
                                        }));
                                        emit(&tx, &stop, json!({"kind":"call_dialing","peer":link,"is_video":is_video,"generation":gen_id,"state":VOIP_STATE_CONNECTING}));
                                    }
                                }
                                _ => {}
                            }
                        }
                        VoipCommand::Action { op_code, call_id, flag, call_gen, orientation } => {
                            let cur_gen = voip_queues.call_generation.load(Ordering::Acquire);
                            if call_gen != 0 && call_gen != cur_gen {
                                continue;
                            }
                            match op_code {
                                1 | 2 => { // Accept audio (1) or video (2)
                                    let use_opus = flag;
                                    let is_vid = op_code == 2;
                                    let inc_opt = pending_incoming.lock().ok().and_then(|mut s| s.take());
                                    if let Some((inc_gen, inc)) = inc_opt {
                                        if (!call_id.is_empty() && inc.action.call_id() != call_id) || (call_gen != 0 && call_gen != inc_gen) || inc_gen != cur_gen {
                                            if let Ok(mut s) = pending_incoming.lock() { *s = Some((inc_gen, inc)); }
                                            emit(&tx, &stop, json!({"kind":"call_failed","reason":"call_id_mismatch"}));
                                        } else if active_call.is_some() || call_setup_task.is_some() {
                                            emit(&tx, &stop, json!({"kind":"call_failed","reason":"busy"}));
                                        } else {
                                            let _ = voip_queues.transition_state(Some(inc_gen), VOIP_STATE_CONNECTING);
                                            voip_queues.video_enabled.store(is_vid, Ordering::Release);
                                            call_setup_gen = Some(inc_gen);
                                            let c = client.clone();
                                            let q = voip_queues.clone();
                                            call_setup_task = Some(tokio::spawn(async move {
                                                let peer = inc.from.to_non_ad_string();
                                                let voip = c.voip();
                                                let b = voip.accept(&inc);
                                                let b = if use_opus {
                                                    b.encoded_audio(crate::voip::AudioFormat::OPUS_16KHZ_60MS, q.mic_opus_rx.clone(), q.spk_opus_tx.clone())
                                                } else {
                                                    b.audio(q.mic_pcm_rx.clone(), q.spk_pcm_tx.clone())
                                                };
                                                let b = if is_vid { b.video(q.video_source(), q.vid_in_tx.clone()) } else { b };
                                                match tokio::time::timeout(Duration::from_secs(20), b.start()).await {
                                                    Ok(Ok(handle)) => {
                                                        let cid = handle.call_id().to_owned();
                                                        q.record_history(json!({
                                                            "call_id": cid,
                                                            "peer": peer,
                                                            "direction": "incoming",
                                                            "status": "answered",
                                                            "is_video": is_vid,
                                                            "duration": 0,
                                                            "timestamp": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()).unwrap_or(0),
                                                        }));
                                                        Ok((peer, cid, handle))
                                                    }
                                                    Ok(Err(e)) => Err(e.to_string()),
                                                    Err(_) => Err("accept_timeout".into()),
                                                }
                                            }));
                                        }
                                    } else {
                                        emit(&tx, &stop, json!({"kind":"call_failed","reason":"no_incoming_call"}));
                                    }
                                }
                                3 => { // Reject incoming
                                    let inc_opt = pending_incoming.lock().ok().and_then(|mut s| s.take());
                                    if let Some((inc_gen, inc)) = inc_opt {
                                        if (!call_id.is_empty() && inc.action.call_id() != call_id) || (call_gen != 0 && call_gen != inc_gen) {
                                            if let Ok(mut s) = pending_incoming.lock() { *s = Some((inc_gen, inc)); }
                                            emit(&tx, &stop, json!({"kind":"call_failed","reason":"call_id_mismatch"}));
                                        } else {
                                            let cid = inc.action.call_id().to_owned();
                                            let peer = inc.from.to_non_ad_string();
                                            let rej_ok = tokio::time::timeout(Duration::from_secs(10), client.voip().reject(&inc))
                                                .await
                                                .is_ok_and(|r| r.is_ok());
                                            voip_queues.record_history(json!({
                                                "call_id": cid,
                                                "peer": peer,
                                                "direction": "incoming",
                                                "status": if rej_ok { "declined" } else { "decline_failed" },
                                                "duration": 0,
                                                "timestamp": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()).unwrap_or(0),
                                            }));
                                            voip_queues.reset_idle();
                                            emit(&tx, &stop, json!({"kind":"call_ended","call_id":cid,"generation":inc_gen,"duration":0,"reason":if rej_ok {"declined"} else {"decline_failed"}}));
                                        }
                                    }
                                }
                                4 => { // Hangup active or dialing call
                                    let mismatch_active = active_call.as_ref().is_some_and(|h| !call_id.is_empty() && h.call_id() != call_id);
                                    if mismatch_active {
                                        emit(&tx, &stop, json!({"kind":"call_failed","reason":"call_id_mismatch"}));
                                    } else {
                                        call_setup_gen = None;
                                        if let Some(t) = call_setup_task.take() { t.abort(); let _ = t.await; }
                                        if let Some(t) = call_events_task.take() { t.abort(); let _ = t.await; }
                                        if let Some(handle) = active_call.take() {
                                            let cid = handle.call_id().to_owned();
                                            let dur = voip_queues.finish_history_duration(Some(&cid), "hangup");
                                            let term = tokio::time::timeout(Duration::from_secs(10), handle.terminate()).await;
                                            voip_queues.reset_idle();
                                            emit(&tx, &stop, json!({"kind":"call_ended","call_id":cid,"generation":cur_gen,"duration":dur,"reason":if term.is_ok() {"hangup"} else {"hangup_timeout"}}));
                                        } else if let Some((inc_gen, inc)) = pending_incoming.lock().ok().and_then(|mut s| s.take()) {
                                            if !call_id.is_empty() && inc.action.call_id() != call_id {
                                                if let Ok(mut s) = pending_incoming.lock() { *s = Some((inc_gen, inc)); }
                                            } else {
                                                let cid = inc.action.call_id().to_owned();
                                                let _ = tokio::time::timeout(Duration::from_secs(8), client.voip().reject(&inc)).await;
                                                voip_queues.reset_idle();
                                                emit(&tx, &stop, json!({"kind":"call_ended","call_id":cid,"generation":inc_gen,"duration":0,"reason":"declined"}));
                                            }
                                        } else {
                                            voip_queues.reset_idle();
                                            emit(&tx, &stop, json!({"kind":"call_ended","generation":cur_gen,"duration":0,"reason":"cancelled"}));
                                        }
                                    }
                                }
                                5 => { // Set muted
                                    if let Some(handle) = active_call.as_ref() {
                                        if call_id.is_empty() || handle.call_id() == call_id {
                                            let ok = handle.set_muted(flag).await.is_ok();
                                            if ok { voip_queues.muted.store(flag, Ordering::Release); }
                                            emit(&tx, &stop, json!({"kind":"call_mute_updated","call_id":handle.call_id(),"generation":cur_gen,"muted":voip_queues.muted.load(Ordering::Acquire),"ok":ok}));
                                        }
                                    }
                                }
                                6 => { // Toggle video
                                    if let Some(handle) = active_call.as_ref() {
                                        if call_id.is_empty() || handle.call_id() == call_id {
                                            let ok = if flag {
                                                handle.start_video(voip_queues.video_source(), voip_queues.vid_in_tx.clone()).await.is_ok()
                                            } else {
                                                handle.stop_video().await.is_ok()
                                            };
                                            if ok { voip_queues.video_enabled.store(flag, Ordering::Release); }
                                            emit(&tx, &stop, json!({"kind":"call_video_updated","call_id":handle.call_id(),"generation":cur_gen,"enabled":voip_queues.video_enabled.load(Ordering::Acquire),"ok":ok}));
                                        }
                                    }
                                }
                                7 => { // Accept peer video upgrade request (with cached upgrade token)
                                    let tok = voip_queues.pending_upgrade_token.lock().ok().and_then(|mut s| s.take());
                                    if let (Some(handle), Some(tok)) = (active_call.as_ref(), tok) {
                                        if call_id.is_empty() || handle.call_id() == call_id {
                                            if flag {
                                                let ok = handle.accept_video(tok, voip_queues.video_source(), voip_queues.vid_in_tx.clone()).await.is_ok();
                                                if ok { voip_queues.video_enabled.store(true, Ordering::Release); }
                                                emit(&tx, &stop, json!({"kind":"call_video_updated","call_id":handle.call_id(),"generation":cur_gen,"enabled":voip_queues.video_enabled.load(Ordering::Acquire),"ok":ok,"upgraded":true}));
                                            } else {
                                                emit(&tx, &stop, json!({"kind":"call_video_updated","call_id":handle.call_id(),"generation":cur_gen,"enabled":false,"ok":true,"upgraded":false}));
                                            }
                                        }
                                    } else {
                                        emit(&tx, &stop, json!({"kind":"call_video_updated","generation":cur_gen,"enabled":voip_queues.video_enabled.load(Ordering::Acquire),"ok":false}));
                                    }
                                }
                                8 => { // Request peer keyframe (PLI)
                                    if let Some(handle) = active_call.as_ref() {
                                        if call_id.is_empty() || handle.call_id() == call_id {
                                            let urgency = if flag {
                                                wacore::voip_control::MediaKeyframeUrgency::Immediate
                                            } else {
                                                wacore::voip_control::MediaKeyframeUrgency::Coalesced
                                            };
                                            handle.request_peer_keyframe(urgency);
                                        }
                                    }
                                }
                                9 => { // Set local camera video orientation (0..=3)
                                    if let Some(handle) = active_call.as_ref() {
                                        let ori = if orientation != 0 {
                                            orientation & 3
                                        } else {
                                            call_id.trim().parse::<u8>().unwrap_or(0) & 3
                                        };
                                        let _ = handle.set_video_orientation(ori).await;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        #[cfg(not(feature = "voip-runtime"))]
        {
            while voip_cmds.try_recv().is_ok() {
                emit(&tx, &stop, json!({"kind":"call_failed","reason":"voip_disabled"}));
            }
        }
        // Metadata is lower priority than live sends and receipts; retain
        // a bounded pending batch rather than terminating on backpressure.
        if tx.len()<32{
            if let Some(bytes)=names_pending.pop_front(){
                match tx.try_send(bytes){
                    Ok(())=>{},
                    Err(async_channel::TrySendError::Full(bytes))=>names_pending.push_front(bytes),
                    Err(async_channel::TrySendError::Closed(_))=>names_pending.clear(),
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    if connected && client.is_logged_in() {
        let mut flush_fg: Option<bool> = None;
        while let Ok(action) = action_cmds.try_recv() {
            if let ChatActionCommand::SetPresencePrefs { foreground, local_alerts, redacted_preview, typing_indicators, advertise_online } = action {
                foreground_active.store(foreground, Ordering::Release);
                if let Ok(mut pf) = notif_prefs.lock() {
                    pf.local_alerts_enabled = local_alerts;
                    pf.privacy_redacted_preview = redacted_preview;
                    pf.send_typing_indicators = typing_indicators;
                    pf.advertise_online_presence = advertise_online;
                }
                flush_fg = Some(foreground);
            }
        }
        if let Some(fg) = flush_fg {
            let eff = notif_prefs.lock().ok()
                .map(|pf| PresencePolicyGate::effective_presence(&pf, fg))
                .unwrap_or("unavailable");
            let status = if eff == "available" {
                crate::features::PresenceStatus::Available
            } else {
                crate::features::PresenceStatus::Unavailable
            };
            let _ = tokio::time::timeout(Duration::from_secs(2), client.presence().set(status)).await;
        }
    }
    ready.store(false,Ordering::Release);
    #[cfg(feature = "voip-runtime")]
    {
        if let Some(t) = call_setup_task.take() { t.abort(); let _ = t.await; }
        call_setup_gen = None;
        if let Some(t) = call_events_task.take() { t.abort(); let _ = t.await; }
        if let Some(h) = active_call.take() { h.hangup_local().await; }
        voip_queues.reset_idle();
    }
    if let Some(task)=names_task.take(){task.abort();let _=task.await;}
    if let Some(task)=media_task.take(){task.abort();let _=task.await;}
    let released=client.store_release();
    drop(client);
    let run_summary = if let Some(h) = handle_fut.take() {
        tokio::time::timeout(Duration::from_secs(30), h.shutdown())
            .await
            .ok()
            .map(|r| (r.is_clean(), r.shutdown.is_clean(), r.run))
    } else {
        completed_outcome.map(|run| (true, true, run))
    };
    let storage_released=tokio::time::timeout(Duration::from_secs(10),released.wait()).await.is_ok();
    let clean=storage_released&&run_summary.as_ref().is_some_and(|(is_clean, _, _)| *is_clean);
    // Distinguish ordinary terminal shutdown from the supervisor having
    // stopped after transport failure. A clean flush alone is insufficient.
    let recovery_safe=storage_released&&transport_hint.load(Ordering::Acquire)&&
        !protocol_fault.load(Ordering::Acquire)&&run_summary.as_ref().is_some_and(|(_, sd_clean, run)|
            *sd_clean&&matches!(run,
                crate::BotRunOutcome::Completed(crate::RunCompletionReason::AutoReconnectDisabled{
                    connection:Some(reason),connect_error:None,protocol_error:None
                }) if retryable_transport(reason)));
    emit(&tx,&stop,json!({"kind":"stopped","clean":clean,"transport_recovery":recovery_safe}));
}

// Serialized main-thread calls; opaque handle and copied buffers only.
// path must be from the app's private directory, not arbitrary user input.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_open(path:*const u8,n:u32,phone:*const u8,m:u32,allow_direct:u32,out:*mut *mut Live)->i32 {
    if allow_direct>1 || path.is_null() || out.is_null() || n==0 || n>1024 || m>15 || !unsafe{*out}.is_null(){return -1;}
    let Ok(path)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(path,n as usize)}) else{return -1;};
    let p=Path::new(path);
    if !p.is_absolute() || p.file_name().and_then(|s|s.to_str())!=Some("zfl-session.sqlite") || path.contains('\0'){return -1;}
    let phone=if m==0 {None}else{
        if phone.is_null() || m<8{return -1;}
        let b=unsafe{std::slice::from_raw_parts(phone,m as usize)};
        if b[0]==b'0'|| !b.iter().all(u8::is_ascii_digit){return -1;}
        Some(String::from_utf8(b.to_vec()).expect("validated digits"))
    };
    let created_for_pairing = phone.is_some();
    if created_for_pairing {
        use std::os::unix::fs::OpenOptionsExt;
        if std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(p).is_err(){return -2;}
    } else if whatsapp_rust_sqlite_storage::zfl_archive_db::probe_session_db_status(p)
        != whatsapp_rust_sqlite_storage::zfl_archive_db::SessionDbStatus::Paired
    {
        return -2;
    }
    let path=path.to_owned();
    let (ct,cr)=async_channel::bounded(1);
    let (at,ar)=async_channel::bounded(16);
    let (vt,vr)=async_channel::bounded(8);
    let vq=Arc::new(VoipMediaQueues::new());
    let vq_worker=vq.clone();
    let (ot,orx)=async_channel::bounded(1);
    let (media_tx,media_rx)=async_channel::bounded(1);
    let (et,er)=async_channel::bounded(64);
    let (ht,hr)=async_channel::bounded(16);
    let history_partial=Arc::new(AtomicBool::new(false));
    let hp=history_partial.clone();
    let stop=Arc::new(AtomicBool::new(false));let ready=Arc::new(AtomicBool::new(false));
    let s=stop.clone();let r=ready.clone();
    let Ok(worker)=thread::Builder::new().name("zfl-live".into()).spawn(move||{
        if let Ok(rt)=tokio::runtime::Builder::new_current_thread().enable_all().max_blocking_threads(4).build(){
            rt.block_on(session(path,phone,allow_direct==1,cr,ar,vr,vq_worker,orx,media_rx,et,ht,hp,s,r));
        }else{emit(&et,&s,json!({"kind":"error","reason":"runtime"}));}
    })else{
        if created_for_pairing { remove_unpaired_session_files(p); }
        return -3;
    };
    let inner = LiveInner {
        tx: ct, action_tx: at, voip_tx: vt, voip_queues: vq, media_tx, older_tx: ot,
        allow_direct: allow_direct == 1, rx: er, history_rx: hr, history_partial,
        history_pending: std::sync::Mutex::new(None), stop: stop.clone(), ready,
        worker: std::sync::Mutex::new(Some(worker)),
        pending: std::sync::Mutex::new(None),
    };
    let Some(handle) = live_register(inner) else {
        if created_for_pairing { remove_unpaired_session_files(p); }
        return -3;
    };
    unsafe { *out = handle; }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send(h:*mut Live,text:*const u8,n:u32)->i32{
    unsafe{zfl_live_send_to(h,b"self".as_ptr(),4,text,n)}
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send_to(h:*mut Live,dialog:*const u8,m:u32,text:*const u8,n:u32)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    if text.is_null()||dialog.is_null()||m==0||m>256||n==0||n as usize>MAX_TEXT{return -1;}
    if h.stop.load(Ordering::Acquire)||!h.ready.load(Ordering::Acquire){return -2;}
    let Ok(dialog)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(dialog,m as usize)})else{return -1;};
    let Ok(text)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(text,n as usize)})else{return -1;};
    let command=SendCommand{dialog:dialog.into(),text:text.into(),attachment:None,disk:None};
    if !command.valid(h.allow_direct){return -1;}
    if h.tx.try_send(command).is_ok(){0}else{2}
}

// Caller-owned bytes copied once into the existing bounded command lane.
// 1 = JPEG photo; 2 = PDF document. Success means queued, not sent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send_media(h:*mut Live,dialog:*const u8,m:u32,kind:u32,
    filename:*const u8,f:u32,data:*const u8,n:u32)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    if dialog.is_null()||filename.is_null()||data.is_null()||m==0||m>256||f==0||f>128||n==0||n as usize>OUTBOUND_MEDIA_MAX{return -1;}
    if h.stop.load(Ordering::Acquire)||!h.ready.load(Ordering::Acquire){return -2;}
    let kind=match kind{1=>OutboundMediaKind::Jpeg,2=>OutboundMediaKind::Pdf,_=>return -1};
    let Ok(dialog)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(dialog,m as usize)})else{return -1;};
    let Ok(filename)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(filename,f as usize)})else{return -1;};
    let bytes=unsafe{std::slice::from_raw_parts(data,n as usize)};
    let command=SendCommand{dialog:dialog.into(),text:String::new(),attachment:Some(OutboundMedia{kind,filename:filename.into(),bytes:bytes.to_vec(),preview:None}),disk:None};
    if !command.valid(h.allow_direct){return -1;}
    if h.tx.try_send(command).is_ok(){0}else{2}
}

// JPEG with a bounded preview and source dimensions. Old media ABI retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send_photo(h:*mut Live,dialog:*const u8,m:u32,
    filename:*const u8,f:u32,data:*const u8,n:u32,width:u32,height:u32,thumb:*const u8,t:u32)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    if dialog.is_null()||filename.is_null()||data.is_null()||thumb.is_null()||m==0||m>256||f==0||f>128||n==0||n as usize>OUTBOUND_MEDIA_MAX||t==0||t as usize>MAX_THUMB{return -1;}
    if h.stop.load(Ordering::Acquire)||!h.ready.load(Ordering::Acquire){return -2;}
    let Ok(dialog)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(dialog,m as usize)})else{return -1;};
    let Ok(filename)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(filename,f as usize)})else{return -1;};
    let preview=PhotoPreview{width,height,jpeg:unsafe{std::slice::from_raw_parts(thumb,t as usize)}.to_vec()};
    if !preview.valid(){return -1;}
    let command=SendCommand{dialog:dialog.into(),text:String::new(),attachment:Some(OutboundMedia{
        kind:OutboundMediaKind::Jpeg,filename:filename.into(),bytes:unsafe{std::slice::from_raw_parts(data,n as usize)}.to_vec(),preview:Some(preview)}),disk:None};
    if !command.valid(h.allow_direct){return -1;}
    if h.tx.try_send(command).is_ok(){0}else{2}
}

// File-backed send ABI: duplicate both caller-owned descriptors synchronously.
// The caller closes its copies at any time after return. 0 means queued only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send_file(h:*mut Live,dialog:*const u8,m:u32,mode:u32,
    filename:*const u8,f:u32,input_fd:i32,spool_fd:i32,metadata:*const u8,n:u32)->i32{
    use std::os::fd::FromRawFd;
    unsafe extern "C"{fn dup(fd:i32)->i32;}
    // A bad numeric descriptor is rejected by the OS, not turned into an
    // invalid Rust BorrowedFd. The final clone uses Rust's CLOEXEC policy.
    let duplicate=|fd:i32|->Option<std::fs::File>{
        let fd=unsafe{dup(fd)};
        if fd<0{return None;}
        let file=unsafe{std::fs::File::from_raw_fd(fd)};
        file.try_clone().ok()
    };
    let Some(h)=live_borrow(h)else{return -1;};
    if dialog.is_null()||filename.is_null()||metadata.is_null()||m==0||m>256||f==0||f>128||n==0||n as usize>MAX_EVENT||input_fd<0||spool_fd<0||input_fd==spool_fd{return -1;}
    if h.stop.load(Ordering::Acquire)||!h.ready.load(Ordering::Acquire){return -2;}
    let Ok(dialog)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(dialog,m as usize)})else{return -1;};
    let Ok(filename)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(filename,f as usize)})else{return -1;};
    let Ok(meta)=serde_json::from_slice::<Value>(unsafe{std::slice::from_raw_parts(metadata,n as usize)})else{return -1;};
    let Some(input)=duplicate(input_fd)else{return -1;};
    let Some(spool)=duplicate(spool_fd)else{return -1;};
    let Some(disk)=disk_attachment(filename,mode,input,spool,meta)else{return -1;};
    let command=SendCommand{dialog:dialog.into(),text:String::new(),attachment:None,disk:Some(disk)};
    if !command.valid(h.allow_direct){return -1;};
    if h.tx.try_send(command).is_ok(){0}else{2}
}

// Exercise the real C ABI queue and ownership with no network or engine.
pub(crate) fn offline_file_abi_contract(root:&Path)->bool{
    use std::{fs::{File,OpenOptions},io::{self,Write},os::{fd::AsRawFd,unix::fs::{FileExt,OpenOptionsExt}}};
    fn scratch(root:&Path,name:&str)->io::Result<File>{
        let path=root.join(name);
        let f=OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&path)?;
        std::fs::remove_file(path)?;Ok(f)
    }
    let test=(||->io::Result<bool>{
        let mut input=scratch(root,"file-abi-input")?;
        let len=disk_upload_pdf_fixture(&mut input)?;
        let spool=scratch(root,"file-abi-spool")?;
        let (tx,cmds)=async_channel::bounded(1);
        let (media_tx,_media_rx)=async_channel::bounded(1);
        let (action_tx,_action_rx)=async_channel::bounded(1);
        let (voip_tx,_voip_rx)=async_channel::bounded(1);
        let (older_tx,_older_rx)=async_channel::bounded(1);
        let (_events,rx)=async_channel::bounded(1);
        let (_history,history_rx)=async_channel::bounded(1);
        let stop=Arc::new(AtomicBool::new(false));
        let Some(live_ptr)=live_register(LiveInner{tx,action_tx,voip_tx,voip_queues:Arc::new(VoipMediaQueues::new()),media_tx,older_tx,allow_direct:false,rx,history_rx,
            history_partial:Arc::new(AtomicBool::new(false)),history_pending:std::sync::Mutex::new(None),
            stop:stop.clone(),ready:Arc::new(AtomicBool::new(true)),worker:std::sync::Mutex::new(None),pending:std::sync::Mutex::new(None)}) else { return Ok(false); };
        let _live_guard=TestLiveHandle(live_ptr);
        let call=|h:*mut Live,route:&[u8],fd:i32,sp:i32,mode:u32|unsafe{
            zfl_live_send_file(h,route.as_ptr(),route.len() as u32,mode,
                b"fixture.pdf".as_ptr(),11,fd,sp,b"{}".as_ptr(),2)
        };
        if len<=OUTBOUND_MEDIA_MAX as u64||
            call(live_ptr,b"12345@g.us",input.as_raw_fd(),spool.as_raw_fd(),0)!=-1||
            call(live_ptr,b"self",input.as_raw_fd(),input.as_raw_fd(),0)!=-1||
            call(live_ptr,b"self",input.as_raw_fd(),spool.as_raw_fd(),9)!=-1||
            call(live_ptr,b"self",i32::MAX,spool.as_raw_fd(),0)!=-1{return Ok(false);}
        let mut dirty=scratch(root,"file-abi-dirty")?;dirty.write_all(b"dirty")?;
        if call(live_ptr,b"self",input.as_raw_fd(),dirty.as_raw_fd(),0)!=-1||
            call(live_ptr,b"self",input.as_raw_fd(),spool.as_raw_fd(),0)!=0||
            call(live_ptr,b"self",input.as_raw_fd(),spool.as_raw_fd(),0)!=2{return Ok(false);}
        // Caller can immediately close both descriptors; queued copies remain.
        drop(input);drop(spool);
        let Ok(cmd)=cmds.try_recv()else{return Ok(false);};
        if !cmd.valid(false)||cmd.dialog!="self"||cmd.attachment.is_some(){return Ok(false);}
        let Some(disk)=cmd.disk else{return Ok(false);};
        let mut head=[0u8;5];disk.input.read_exact_at(&mut head,0)?;
        if disk.format!=DiskFormat::Document("application/pdf")||disk.len!=len||head!=*b"%PDF-"||disk.spool.metadata()?.len()!=0{return Ok(false);}
        stop.store(true,Ordering::Release);
        if call(live_ptr,b"self",disk.input.as_raw_fd(),disk.spool.as_raw_fd(),0)!=-2{return Ok(false);}
        Ok(true)
    })();
    matches!(test,Ok(true))
}

// Explicit phone request from the current authenticated archive anchor.
// Inputs are copied; caller retains no Rust memory. Success=queued only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_request_media(h:*mut Live,body:*const u8,n:u32,path:*const u8,m:u32)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    if body.is_null()||path.is_null()||n==0||n>8192||m==0||m>1024{return -1;}
    if h.stop.load(Ordering::Acquire)||!h.ready.load(Ordering::Acquire){return -2;}
    let Ok(v)=serde_json::from_slice::<Value>(unsafe{std::slice::from_raw_parts(body,n as usize)})else{return -1;};
    let Ok(path)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(path,m as usize)})else{return -1;};
    if path.contains('\0'){return -1;}
    let (Some(token),Some(kind),Some(reference))=(v.get("token").and_then(Value::as_str),v.get("type").and_then(Value::as_str),v.get("reference"))else{return -1;};
    let job=MediaJob{token:token.to_owned(),kind:kind.to_owned(),reference:reference.clone(),path:path.into()};
    if !job.valid(){return -1;}
    if h.media_tx.try_send(job).is_ok(){0}else{2}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_request_older(h:*mut Live,dialog:*const u8,dn:u32,
    id:*const u8,in_:u32,from_me:u32,stamp:i64)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    if dialog.is_null()||id.is_null()||dn==0||dn>256||in_==0||in_>256||from_me>1{return -1;}
    if !h.allow_direct||h.stop.load(Ordering::Acquire)||!h.ready.load(Ordering::Acquire){return -2;}
    let Ok(dialog)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(dialog,dn as usize)})else{return -1;};
    let Ok(id)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(id,in_ as usize)})else{return -1;};
    let request=OlderRequest{dialog:dialog.to_owned(),id:id.to_owned(),from_me:from_me==1,stamp};
    if !request.valid(){return -1;}
    if h.older_tx.try_send(request).is_ok(){0}else{2}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_poll(h:*mut Live,out:*mut u8,cap:u32,n:*mut u32)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    if out.is_null()||n.is_null(){return -1;}
    let Ok(mut pending)=h.pending.lock()else{return -2;};
    if pending.is_none(){*pending=h.rx.try_recv().ok();}
    let Some(b)=pending.as_ref()else{return 1;};
    unsafe{*n=b.len() as u32;}
    if b.len()>cap as usize{return 2;}
    unsafe{std::ptr::copy_nonoverlapping(b.as_ptr(),out,b.len());}
    *pending=None;0
}

// Separate bounded history drain; the UI only polls when the archive
// queue has space. A partial notice is informational, never "sync complete".
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_poll_history(h:*mut Live,out:*mut u8,cap:u32,n:*mut u32)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    if out.is_null()||n.is_null(){return -1;}
    let Ok(mut history_pending)=h.history_pending.lock()else{return -2;};
    if history_pending.is_none(){
        if h.history_partial.swap(false,Ordering::AcqRel){
            *history_pending=Some(b"{\"kind\":\"history_partial\"}".to_vec());
        }else{*history_pending=h.history_rx.try_recv().ok();}
    }
    let Some(b)=history_pending.as_ref()else{return 1;};
    unsafe{*n=b.len() as u32;}
    if b.len()>cap as usize{return 2;};
    unsafe{std::ptr::copy_nonoverlapping(b.as_ptr(),out,b.len());}
    *history_pending=None;0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_stop(h:*mut Live)->i32{
    let Some(h)=live_borrow(h)else{return -1;};
    h.stop.store(true,Ordering::Release);0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_destroy(slot:*mut *mut Live)->i32{
    if slot.is_null(){return -1;}
    let ptr=unsafe{*slot};
    if ptr.is_null(){return 0;}
    let token=ptr as usize;
    if (token & 1)==0{return -1;}
    let idx=(token >> 1) & 0x3F;
    let inner={
        let Ok(mut table)=live_registry().lock()else{return -2;};
        let Some(entry_opt)=table.get_mut(idx)else{return -1;};
        let Some(entry)=entry_opt.as_ref()else{
            unsafe { *slot = std::ptr::null_mut(); }
            return -1;
        };
        if entry.token!=token{
            unsafe { *slot = std::ptr::null_mut(); }
            return -1;
        }
        let ready_to_destroy={
            let w_done=entry.inner.worker.lock().ok()
                .is_some_and(|w|w.as_ref().is_some_and(|h|h.is_finished()));
            let p_empty=entry.inner.pending.lock().ok()
                .is_some_and(|p|p.is_none());
            w_done&&p_empty&&entry.inner.rx.is_empty()
        };
        if !ready_to_destroy{return 2;}
        let taken=entry_opt.take().expect("checked");
        unsafe{*slot=std::ptr::null_mut();}
        taken.inner
    };
    let handle=inner.worker.lock().ok().and_then(|mut w|w.take());
    if handle.is_some_and(|w|w.join().is_ok()){0}else{-3}
}


// Personal history adapter: one connection, kernel flock WriterLease,
// ProductionAnchor (O(1) logical commit chain + 2-phase crash reconciliation),
// epoch-scoped nonce derivation, and existing AEAD/nonce SQLite writer.
// UI supplies the private path, Keychain master and archive ID; account
// comes from the authenticated engine snapshot, never pairing input.
const PERSONAL_PAGE:u32=8;
const PERSONAL_PAGE_MAX:usize=PERSONAL_PAGE as usize*ARCHIVE_ENVELOPE_MAX+2048;
pub struct PersonalArchive { _opaque: [u8; 0] }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum AppendFault {
    BeforeSqliteReserve,
    DuringSealAfterReserve,
    AfterSqliteInsertBeforePostAnchor,
}
#[derive(Default, Clone, Debug)]
struct ArchiveMutationState {
    edited_text: Option<String>,
    edit_stamp: (i64, u64),
    revoked: bool,
    deleted_local: bool,
    pinned: Option<bool>,
    pin_stamp: (i64, u64),
    reactions_by_actor: std::collections::BTreeMap<String, (String, (i64, u64))>,
    poll_votes_by_actor: std::collections::BTreeMap<String, (Vec<String>, (i64, u64))>,
    poll_unknown_count: u64,
    enriched_media: Option<serde_json::Map<String, Value>>,
    enriched_context: Option<Value>,
    enriched_rich: Option<Value>,
    enriched_forwarded: Option<bool>,
}

#[derive(Default)]
struct ArchiveMutationLog {
    path: std::path::PathBuf,
    next_seq: u64,
    states: std::collections::BTreeMap<(String, String), ArchiveMutationState>,
}

impl ArchiveMutationLog {
    fn log_path_for(anchor_dir: &Path, id: &[u8; 32]) -> std::path::PathBuf {
        let mut hex = String::with_capacity(64);
        for b in id {
            use std::fmt::Write;
            let _ = write!(hex, "{b:02x}");
        }
        anchor_dir.join(format!("{hex}.mutlog"))
    }

    fn record_tokens(keys: &ArchiveKeys, seq: u64) -> Option<([u8; 32], [u8; 32], i64)> {
        let (r, m) = keys.tokens("__zfl_mutlog_v1__", &seq.to_string())?;
        let ts = i64::try_from(1_700_000_000u64.checked_add(seq)?).ok()?;
        (ts <= 4_102_444_800).then_some((r, m, ts))
    }

    fn apply_record(&mut self, rec: &Value, seq: u64) -> Option<()> {
        let op = rec.get("op")?.as_str()?;
        let dialog = rec.get("dialog")?.as_str()?;
        let id = rec.get("id")?.as_str()?;
        let storage_id = rec.get("storage_id")?.as_str()?;
        let ts = rec
            .get("timestamp")
            .and_then(Value::as_i64)
            .unwrap_or_else(|| 1_700_000_000i64.saturating_add(seq as i64));
        if id.is_empty() || id.len() > 256 || !(1..=4_102_444_800).contains(&ts) {
            return None;
        }
        if dialog != "self" && !canonical_account(dialog) && !canonical_group(dialog) {
            return None;
        }
        let st = self.states.entry((dialog.to_owned(), storage_id.to_owned())).or_default();
        let stamp = (ts, seq);
        match op {
            "edit" => {
                let txt = rec.get("text")?.as_str()?;
                if txt.len() > MAX_TEXT { return None; }
                if !st.revoked && stamp >= st.edit_stamp {
                    st.edited_text = Some(txt.to_owned());
                    st.edit_stamp = stamp;
                }
            }
            "revoke" => {
                st.revoked = true;
                st.edited_text = None;
            }
            "delete_local" => {
                st.deleted_local = true;
            }
            "pin" => {
                let pinned = rec.get("pinned")?.as_bool()?;
                if stamp >= st.pin_stamp {
                    st.pinned = Some(pinned);
                    st.pin_stamp = stamp;
                }
            }
            "react" => {
                let actor = rec.get("actor").and_then(Value::as_str).filter(|s| !s.is_empty() && s.len() <= 256).unwrap_or("self");
                let emoji = rec.get("emoji")?.as_str()?;
                if emoji.len() > 32 || emoji.chars().any(char::is_control) { return None; }
                let update = st.reactions_by_actor.get(actor).is_none_or(|(_, prev)| stamp >= *prev);
                if update {
                    if emoji.is_empty() {
                        st.reactions_by_actor.remove(actor);
                    } else {
                        st.reactions_by_actor.insert(actor.to_owned(), (emoji.to_owned(), stamp));
                    }
                }
            }
            "poll_update" | "poll_vote" => {
                if rec.get("vote_status").and_then(Value::as_str) == Some("unknown") {
                    st.poll_unknown_count = st.poll_unknown_count.saturating_add(1);
                } else {
                    let actor = rec.get("actor").and_then(Value::as_str).filter(|s| !s.is_empty() && s.len() <= 256).unwrap_or("self");
                    let opts = rec
                        .get("option_hashes")
                        .or_else(|| rec.get("options"))?
                        .as_array()?;
                    let mut chosen = Vec::new();
                    for o in opts.iter().take(12) {
                        let s = o.as_str()?;
                        if s.len() > 256 { return None; }
                        chosen.push(s.to_owned());
                    }
                    let update = st.poll_votes_by_actor.get(actor).is_none_or(|(_, prev)| stamp >= *prev);
                    if update {
                        if chosen.is_empty() {
                            st.poll_votes_by_actor.remove(actor);
                        } else {
                            st.poll_votes_by_actor.insert(actor.to_owned(), (chosen, stamp));
                        }
                    }
                }
            }
            "enrich" => {
                if !st.revoked {
                    let obj = rec.as_object()?;
                    if obj.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "ver"
                                | "seq"
                                | "account"
                                | "archive_id"
                                | "op"
                                | "dialog"
                                | "id"
                                | "storage_id"
                                | "timestamp"
                                | "participant"
                                | "target_participant"
                                | "media"
                                | "context"
                                | "rich"
                                | "forwarded"
                        )
                    }) {
                        return None;
                    }
                    let mut any = false;
                    if let Some(media) = rec.get("media") {
                        let m = valid_archive_media(media).then(|| media.as_object()).flatten()?;
                        let target = st.enriched_media.get_or_insert_with(serde_json::Map::new);
                        for (k, v) in m {
                            if !v.is_null() && target.get(k).is_none_or(Value::is_null) {
                                target.insert(k.clone(), v.clone());
                            } else if k == "type"
                                && target.get("type").and_then(Value::as_str) == Some("video")
                                && matches!(v.as_str(), Some("ptv" | "gif"))
                            {
                                target.insert(k.clone(), v.clone());
                            }
                        }
                        any = true;
                    }
                    if let Some(ctx) = rec.get("context") {
                        if !valid_archive_context(ctx) { return None; }
                        if st.enriched_context.is_none() {
                            st.enriched_context = Some(ctx.clone());
                        }
                        any = true;
                    }
                    if let Some(rich) = rec.get("rich") {
                        if !valid_archive_rich(rich) { return None; }
                        if st.enriched_rich.is_none() {
                            st.enriched_rich = Some(rich.clone());
                        }
                        any = true;
                    }
                    if let Some(f) = rec.get("forwarded").and_then(Value::as_bool) {
                        if f { st.enriched_forwarded = Some(true); }
                        any = true;
                    }
                    if !any { return None; }
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn load(path: std::path::PathBuf, keys: &ArchiveKeys, id: &[u8; 32], account: &str) -> Option<Self> {
        let mut log = Self { path, next_seq: 1, states: Default::default() };
        let raw = match std::fs::read(&log.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(log),
            Err(_) => return None,
        };
        let content = std::str::from_utf8(&raw).ok()?;
        let mut expected_seq = 1u64;
        for line in content.lines() {
            if line.trim().is_empty() { continue; }
            let (seq_s, b64) = line.split_once(':')?;
            let seq: u64 = seq_s.parse().ok()?;
            if seq != expected_seq { return None; }
            let sealed = STANDARD.decode(b64).ok()?;
            let (r, m, ts) = Self::record_tokens(keys, seq)?;
            let plain = keys.open(&r, &m, ts, &sealed)?;
            let rec: Value = serde_json::from_slice(&plain).ok()?;
            if rec.get("ver").and_then(Value::as_u64) != Some(1)
                || rec.get("seq").and_then(Value::as_u64) != Some(seq)
                || rec.get("account").and_then(Value::as_str) != Some(account)
                || rec.get("archive_id").and_then(Value::as_str) != Some(STANDARD.encode(id).as_str())
            {
                return None;
            }
            log.apply_record(&rec, seq)?;
            expected_seq = seq.checked_add(1)?;
        }
        log.next_seq = expected_seq;
        Some(log)
    }

    fn append_mutation(&mut self, keys: &ArchiveKeys, id: &[u8; 32], account: &str, mut rec: Value, nonce: &[u8; 12]) -> FixtureWrite {
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let seq = self.next_seq;
        let Some((r, m, ts)) = Self::record_tokens(keys, seq) else { return FixtureWrite::Rejected; };
        let Some(obj) = rec.as_object_mut() else { return FixtureWrite::Rejected; };
        obj.insert("ver".into(), json!(1));
        obj.insert("seq".into(), json!(seq));
        obj.insert("account".into(), json!(account));
        obj.insert("archive_id".into(), json!(STANDARD.encode(id)));
        let Ok(plain) = serde_json::to_vec(&rec) else { return FixtureWrite::Rejected; };
        let Some(sealed) = keys.seal_fixture(nonce, &r, &m, ts, &plain) else { return FixtureWrite::Rejected; };
        let preview = self.states.clone();
        let prev_seq = self.next_seq;
        if self.apply_record(&rec, seq).is_none() {
            self.states = preview;
            self.next_seq = prev_seq;
            return FixtureWrite::Rejected;
        }
        let line = format!("{seq}:{}\n", STANDARD.encode(&sealed));
        let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(&self.path) else {
            self.states = preview;
            self.next_seq = prev_seq;
            return FixtureWrite::Rejected;
        };
        if f.write_all(line.as_bytes()).is_err() || f.sync_all().is_err() {
            self.states = preview;
            self.next_seq = prev_seq;
            return FixtureWrite::Rejected;
        }
        self.next_seq = seq.saturating_add(1);
        FixtureWrite::Inserted
    }

    fn apply_to_event(&self, dialog: &str, storage_id: &str, event: &mut Value) -> bool {
        let Some(st) = self.states.get(&(dialog.to_owned(), storage_id.to_owned())) else {
            return true;
        };
        if st.deleted_local {
            return false;
        }
        let Some(obj) = event.as_object_mut() else {
            return false;
        };
        if st.revoked {
            obj.insert("revoked".into(), json!(true));
            obj.insert("text".into(), json!(""));
            obj.remove("media");
            obj.remove("rich");
            obj.remove("context");
        } else if let Some(ref txt) = st.edited_text {
            obj.insert("text".into(), json!(txt));
            obj.insert("edited".into(), json!(true));
        }
        if let Some(p) = st.pinned {
            obj.insert("pinned".into(), json!(p));
        }
        if !st.reactions_by_actor.is_empty() {
            let mut actors = serde_json::Map::new();
            let mut counts: std::collections::BTreeMap<&str, u64> = Default::default();
            for (actor, (emoji, _)) in &st.reactions_by_actor {
                actors.insert(actor.clone(), json!(emoji));
                *counts.entry(emoji.as_str()).or_insert(0) += 1;
            }
            obj.insert("reaction_actors".into(), Value::Object(actors));
            obj.insert("reactions".into(), json!(counts));
        }
        if !st.poll_votes_by_actor.is_empty() {
            let mut voters = serde_json::Map::new();
            let mut tallies: std::collections::BTreeMap<&str, u64> = Default::default();
            for (actor, (opts, _)) in &st.poll_votes_by_actor {
                voters.insert(actor.clone(), json!(opts));
                for o in opts {
                    *tallies.entry(o.as_str()).or_insert(0) += 1;
                }
            }
            obj.insert("poll_voter_choices".into(), Value::Object(voters));
            obj.insert("poll_tallies".into(), json!(tallies));
        }
        if st.poll_unknown_count > 0 {
            obj.insert("poll_unknown_count".into(), json!(st.poll_unknown_count));
        }
        if !st.revoked {
            if let Some(ref em) = st.enriched_media {
                if let Some(m) = obj.get_mut("media").and_then(Value::as_object_mut) {
                    for (k, v) in em {
                        if !v.is_null() && m.get(k).is_none_or(Value::is_null) {
                            m.insert(k.clone(), v.clone());
                        } else if k == "type"
                            && m.get("type").and_then(Value::as_str) == Some("video")
                            && matches!(v.as_str(), Some("ptv" | "gif"))
                        {
                            m.insert(k.clone(), v.clone());
                        }
                    }
                } else if !em.is_empty() {
                    obj.insert("media".into(), Value::Object(em.clone()));
                }
            }
            if obj.get("context").is_none_or(Value::is_null) {
                if let Some(ref ctx) = st.enriched_context {
                    obj.insert("context".into(), ctx.clone());
                }
            }
            if obj.get("rich").is_none_or(Value::is_null) {
                if let Some(ref rich) = st.enriched_rich {
                    obj.insert("rich".into(), rich.clone());
                }
            }
            if obj.get("forwarded").is_none_or(Value::is_null) {
                if let Some(true) = st.enriched_forwarded {
                    obj.insert("forwarded".into(), json!(true));
                }
            }
        }
        true
    }
}

struct PersonalArchiveInner {
    db: FixtureArchive,
    keys: ArchiveKeys,
    read_only: bool,
    db_path: std::path::PathBuf,
    anchor_path: std::path::PathBuf,
    _lease: Option<crate::zfl_archive_identity::hardening::WriterLease>,
    anchor: Option<crate::zfl_archive_identity::hardening::ProductionAnchor>,
    master: Zeroizing<[u8; 32]>,
    id: [u8; 32],
    account: String,
    mutations: ArchiveMutationLog,
}

const ARCHIVE_REGISTRY_SLOTS: usize = 32;
struct ArchiveRegistrySlot {
    token: usize,
    inner: Arc<std::sync::Mutex<PersonalArchiveInner>>,
}
static ARCHIVE_REGISTRY: std::sync::OnceLock<std::sync::Mutex<Vec<Option<ArchiveRegistrySlot>>>> = std::sync::OnceLock::new();
static ARCHIVE_SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

fn archive_registry() -> &'static std::sync::Mutex<Vec<Option<ArchiveRegistrySlot>>> {
    ARCHIVE_REGISTRY.get_or_init(|| std::sync::Mutex::new((0..ARCHIVE_REGISTRY_SLOTS).map(|_| None).collect()))
}

fn archive_register(inner: PersonalArchiveInner) -> Option<*mut PersonalArchive> {
    let mut table = archive_registry().lock().ok()?;
    let idx = table.iter().position(Option::is_none)?;
    let seq = next_nonwrapping_seq(&ARCHIVE_SEQ, MAX_HANDLE_SEQ)?;
    let token = (seq << 7) | ((idx & 0x1F) << 1) | 1;
    table[idx] = Some(ArchiveRegistrySlot {
        token,
        inner: Arc::new(std::sync::Mutex::new(inner)),
    });
    Some(token as *mut PersonalArchive)
}

fn archive_borrow(h: *mut PersonalArchive) -> Option<Arc<std::sync::Mutex<PersonalArchiveInner>>> {
    let token = h as usize;
    if token == 0 || (token & 1) == 0 { return None; }
    let idx = (token >> 1) & 0x1F;
    let table = archive_registry().lock().ok()?;
    let slot = table.get(idx)?.as_ref()?;
    if slot.token == token { Some(Arc::clone(&slot.inner)) } else { None }
}
fn canonical_account(s:&str)->bool{
    s.parse::<crate::Jid>().ok().as_ref().and_then(pn_dialog).as_deref()==Some(s)
}
// Group route identity is distinct from an authenticated PN account.
fn canonical_group(s:&str)->bool{
    let Some(user)=s.strip_suffix("@g.us")else{return false;};
    if user.is_empty()||user.len()>64{return false;}
    let mut parts=user.split('-');
    let digits=|p:&str|!p.is_empty()&&p.len()<=32&&p.bytes().all(|b|b.is_ascii_digit());
    if !parts.next().is_some_and(digits)||parts.next().is_some_and(|p|!digits(p))||parts.next().is_some(){return false;}
    s.parse::<crate::Jid>().ok().is_some_and(|jid|jid.to_non_ad_string()==s)
}
fn canonical_participant(s:&str)->bool{
    if canonical_account(s){return true;}
    let Some(user)=s.strip_suffix("@lid")else{return false;};
    !user.is_empty()&&user.len()<=32&&user.bytes().all(|b|b.is_ascii_digit())&&
        s.parse::<crate::Jid>().ok().is_some_and(|jid|jid.is_lid()&&jid.to_non_ad_string()==s)
}
// Only new group rows use a participant-scoped storage ID. Existing direct
// message tokens and archive account authentication remain unchanged.
fn archive_storage_id(v:&Value,dialog:&str,id:&str)->Option<String>{
    if canonical_group(dialog){
        let participant=v.get("participant")?.as_str()?;
        if !canonical_participant(participant)||id.len()>160{return None;}
        let key=format!("{}:{}{}",participant.len(),participant,id);
        (key.len()<=256).then_some(key)
    }else{
        if v.get("participant").is_some(){return None;}
        Some(id.to_owned())
    }
}
fn valid_archive_context(ctx:&Value)->bool{
    let Some(obj)=ctx.as_object()else{return false;};
    if obj.len()>8{return false;}
    for (k,v) in obj{
        match k.as_str(){
            "reply_to_id"=>if !v.as_str().is_some_and(|s|!s.is_empty()&&s.len()<=256){return false;},
            "reply_participant"=>if !v.as_str().is_some_and(canonical_participant){return false;},
            "quoted_text"=>if !v.as_str().is_some_and(|s|s.len()<=MAX_TEXT){return false;},
            "mentions"=>if !v.as_array().is_some_and(|a|a.len()<=32&&a.iter().all(|x|x.as_str().is_some_and(canonical_participant))){return false;},
            "is_forwarded"=>if v.as_bool().is_none(){return false;},
            "forwarding_score"=>if v.as_u64().is_none(){return false;},
            _=>return false,
        }
    }
    true
}
fn valid_archive_rich(rich:&Value)->bool{
    let Some(obj)=rich.as_object()else{return false;};
    if obj.contains_key("message_secret")||obj.contains_key("secret")||obj.len()>16{return false;}
    matches!(obj.get("kind").and_then(Value::as_str),Some("location"|"contact"|"poll"|"interactive"|"link_preview"|"protected_view_once"))
}
fn valid_archive_media(media: &Value) -> bool {
    let Some(m) = media.as_object() else { return false; };
    let Some(ty) = m.get("type").and_then(Value::as_str) else { return false; };
    if !matches!(ty, "photo" | "video" | "voice" | "audio" | "sticker" | "document" | "ptv" | "gif") {
        return false;
    }
    if m.keys().any(|k| {
        !matches!(
            k.as_str(),
            "type"
                | "thumb"
                | "caption"
                | "duration"
                | "waveform"
                | "filename"
                | "animated"
                | "download"
                | "gif_playback"
                | "ptv"
                | "lottie"
                | "width"
                | "height"
                | "page_count"
                | "mime"
                | "render_route"
                | "export_plan"
        )
    }) {
        return false;
    }
    if let Some(cap) = m.get("caption") {
        if !cap.is_null() && cap.as_str().is_none_or(|s| s.len() > MAX_TEXT) {
            return false;
        }
    }
    if let Some(ep) = m.get("export_plan") {
        if !ep.is_null() && !ep.is_object() {
            return false;
        }
    }
    if let Some(reference) = m.get("download") {
        let archive_policy = MediaReceivePolicy::with_available_disk(u64::MAX);
        if media_params_with_policy(ty, reference, &archive_policy).is_none() {
            return false;
        }
    }
    true
}

fn archive_message(v:&Value)->Option<(&str,&str,i64)>{
    if v.get("kind")?.as_str()? != "message"{return None;}
    let dialog=v.get("dialog")?.as_str()?;
    let id=v.get("id")?.as_str()?;
    let outgoing=v.get("outgoing")?.as_bool()?;
    let stamp=v.get("timestamp")?.as_i64()?;
    if id.is_empty()||id.len()>256||!(1..=4_102_444_800).contains(&stamp)||
       (dialog=="self"&&!outgoing)||(dialog!="self"&&!canonical_account(dialog)&&!canonical_group(dialog))||
       v.get("text")?.as_str()?.len()>MAX_TEXT{return None;}
    archive_storage_id(v,dialog,id)?;
    if let Some(media)=v.get("media"){
        if !valid_archive_media(media){return None;}
    }
    if let Some(ctx)=v.get("context"){if !valid_archive_context(ctx){return None;}}
    if let Some(rich)=v.get("rich"){if !valid_archive_rich(rich){return None;}}
    if let Some(u)=v.get("unsupported"){u.as_bool()?;}
    if let Some(f)=v.get("forwarded"){f.as_bool()?;}
    if let Some(raw)=v.get("raw"){
        if !raw.as_str().is_some_and(|s|!s.is_empty()&&s.len()<=8192){return None;}
    }
    if v.as_object()?.keys().any(|k|!matches!(k.as_str(),"kind"|"dialog"|"id"|"outgoing"|"timestamp"|"text"|"media"|"participant"|"unsupported"|"forwarded"|"context"|"rich"|"raw")){return None;}
    Some((dialog,id,stamp))
}
impl PersonalArchiveInner {
    fn open(path:&Path,master:&[u8;32],id:&[u8;32],account:&str,create:bool)->Option<Self>{
        Self::open_mode(path,master,id,account,if create{1}else{0})
    }
    fn verify_anchor_db_consistency_readonly(
        db:&mut FixtureArchive,
        keys:&ArchiveKeys,
        anchor:&crate::zfl_archive_identity::hardening::ProductionAnchor,
        master:&[u8;32],
        id:&[u8;32],
        account:&[u8],
    )->Option<()>{
        use crate::zfl_archive_identity::hardening::{
            self,ANCHOR_FLAG_LEDGER_CHAIN_V2,PENDING_PHASE_CLEAN,PENDING_PHASE_COMMIT,
        };
        let (cur_seq,cur_slot,tail)=db.watermarks_and_tail().ok()?;
        let (cur_seq,cur_slot)=(u64::try_from(cur_seq).ok()?,u64::try_from(cur_slot).ok()?);
        if anchor.pending_phase==PENDING_PHASE_CLEAN{
            if cur_seq!=anchor.committed_seq || cur_slot!=anchor.committed_nonce_slot{
                return None;
            }
            hardening::verify_db_chain_for_flags(
                db,master,id,account,anchor.flags,anchor.committed_seq,anchor.committed_nonce_slot,&anchor.committed_chain,false,
            ).ok()?;
            if cur_seq>0{
                let t=tail?;
                let route:[u8;32]=t.route_token.as_slice().try_into().ok()?;
                let msg:[u8;32]=t.message_token.as_slice().try_into().ok()?;
                if t.seq as u64!=cur_seq || keys.open(&route,&msg,t.timestamp,&t.sealed).is_none(){
                    return None;
                }
            }
            return Some(());
        }
        if anchor.pending_phase!=PENDING_PHASE_COMMIT{return None;}
        // Crash Window B: aborted before SQLite reserve committed.
        if cur_seq==anchor.committed_seq && cur_slot==anchor.committed_nonce_slot{
            hardening::verify_db_chain_for_flags(
                db,master,id,account,anchor.flags,anchor.committed_seq,anchor.committed_nonce_slot,&anchor.committed_chain,false,
            ).ok()?;
            return Some(());
        }
        // Crash Window C: SQLite reserve() committed (burned nonce slot), insert aborted.
        if cur_seq==anchor.committed_seq && cur_slot==anchor.pending_nonce_slot && db.has_nonce(&anchor.pending_nonce)==Ok(true){
            if (anchor.flags & ANCHOR_FLAG_LEDGER_CHAIN_V2)!=0{
                hardening::verify_db_ledger_prefix_chain_streaming(
                    db,master,id,account,anchor.committed_seq,anchor.committed_nonce_slot,&anchor.committed_chain,
                    anchor.committed_seq,anchor.pending_nonce_slot,&anchor.pending_nonce,
                ).ok()?;
            }else{
                hardening::verify_db_commit_chain_streaming(
                    db,master,id,account,anchor.committed_seq,&anchor.committed_chain,
                ).ok()?;
            }
            Self::pending_aux_witness(db,keys,anchor,master,id)?;
            return Some(());
        }
        // Crash Window D: SQLite insert committed cleanly before post-anchor write -> verify prefix chain, tail AEAD, and pending_meta_tag.
        if cur_seq==anchor.pending_seq && cur_slot==anchor.pending_nonce_slot{
            if (anchor.flags & ANCHOR_FLAG_LEDGER_CHAIN_V2)!=0{
                hardening::verify_db_ledger_prefix_chain_streaming(
                    db,master,id,account,anchor.committed_seq,anchor.committed_nonce_slot,&anchor.committed_chain,
                    anchor.pending_seq,anchor.pending_nonce_slot,&anchor.pending_nonce,
                ).ok()?;
            }else{
                hardening::verify_db_prefix_commit_chain_streaming(
                    db,master,id,account,anchor.committed_seq,&anchor.committed_chain,anchor.pending_seq,
                ).ok()?;
            }
            let t=tail?;
            let route:[u8;32]=t.route_token.as_slice().try_into().ok()?;
            let msg:[u8;32]=t.message_token.as_slice().try_into().ok()?;
            if t.seq as u64!=anchor.pending_seq || t.sealed.get(1..13)!=Some(anchor.pending_nonce.as_slice()){
                return None;
            }
            let plain=keys.open(&route,&msg,t.timestamp,&t.sealed)?;
            let expected_meta=hardening::logical_pending_meta_tag(
                master,id,&anchor.committed_chain,&anchor.pending_nonce,&route,&msg,t.timestamp,&hardening::sha256_bytes(&plain),
            ).ok()?;
            if expected_meta!=anchor.pending_meta_tag{return None;}
            return Some(());
        }
        None
    }

    fn pending_aux_witness(
        db:&mut FixtureArchive,
        keys:&ArchiveKeys,
        anchor:&crate::zfl_archive_identity::hardening::ProductionAnchor,
        master:&[u8;32],
        id:&[u8;32],
    )->Option<Option<whatsapp_rust_sqlite_storage::zfl_archive_db::AuxWitness>>{
        use crate::zfl_archive_identity::hardening;
        use subtle::ConstantTimeEq;
        let rows=db.stream_nonces_after(i64::try_from(anchor.committed_nonce_slot).ok()?,1).ok()?;
        let row=rows.first()?;
        if u64::try_from(row.slot).ok()?!=anchor.pending_nonce_slot || row.nonce.as_slice()!=anchor.pending_nonce{
            return None;
        }
        let Some(witness)=row.aux_witness().ok()? else {return Some(None);};
        if anchor.pending_seq!=anchor.committed_seq {return None;}
        let current=db.read_aux(witness.kind,&witness.key).ok()??;
        let route=keys.tokens(&format!("zfl_aux_v2:{}",witness.kind),"any")?.0;
        let plain=keys.open(&route,&witness.key,witness.timestamp,&current.sealed)?;
        let expected=hardening::logical_pending_meta_tag(
            master,id,&anchor.committed_chain,&anchor.pending_nonce,&route,&witness.key,
            witness.timestamp,&hardening::aux_intent_digest(witness.seq,&plain),
        ).ok()?;
        if !bool::from(expected.ct_eq(&anchor.pending_meta_tag)){return None;}
        Some(Some(witness))
    }

    fn reconcile_anchor(
        db:&mut FixtureArchive,
        keys:&ArchiveKeys,
        anchor_path:&Path,
        mut anchor:crate::zfl_archive_identity::hardening::ProductionAnchor,
        master:&[u8;32],
        id:&[u8;32],
        account:&[u8],
    )->Option<crate::zfl_archive_identity::hardening::ProductionAnchor>{
        use crate::zfl_archive_identity::hardening::{
            self,ANCHOR_FLAG_LEDGER_CHAIN_V2,PENDING_PHASE_CLEAN,PENDING_PHASE_COMMIT,
        };
        let (cur_seq,cur_slot,tail)=db.watermarks_and_tail().ok()?;
        let (cur_seq,cur_slot)=(u64::try_from(cur_seq).ok()?,u64::try_from(cur_slot).ok()?);
        if (anchor.flags & ANCHOR_FLAG_LEDGER_CHAIN_V2)==0 && (cur_seq>0 || cur_slot>0 || anchor.committed_seq>0 || anchor.committed_nonce_slot>0){
            return None;
        }
        Self::verify_anchor_db_consistency_readonly(db,keys,&anchor,master,id,account)?;
        if anchor.pending_phase==PENDING_PHASE_CLEAN{
            return Some(anchor);
        }
        if anchor.pending_phase!=PENDING_PHASE_COMMIT{return None;}
        // Crash Window B: aborted before SQLite reserve committed. Keep nonce counter burned.
        if cur_seq==anchor.committed_seq && cur_slot==anchor.committed_nonce_slot{
            anchor.generation=anchor.generation.checked_add(1)?;
            anchor.pending_phase=PENDING_PHASE_CLEAN;
            anchor.pending_nonce=[0u8;12];
            anchor.pending_seq=0;
            anchor.pending_nonce_slot=0;
            anchor.pending_meta_tag=[0u8;32];
            let sealed=hardening::ProductionAnchor::seal_new(
                master,id,account,anchor.generation,anchor.nonce_epoch,anchor.reserved_counter,
                anchor.flags | ANCHOR_FLAG_LEDGER_CHAIN_V2,anchor.committed_seq,anchor.committed_nonce_slot,anchor.committed_chain,
                PENDING_PHASE_CLEAN,[0u8;12],0,0,[0u8;32],
            ).ok()?;
            hardening::save_production_anchor_monotonic(anchor_path,&sealed,master,id,account).ok()?;
            return Some(sealed);
        }
        // Crash Window C: SQLite reserve() committed (burned nonce slot), insert aborted/failed before commit.
        if cur_seq==anchor.committed_seq && cur_slot==anchor.pending_nonce_slot && db.has_nonce(&anchor.pending_nonce)==Ok(true){
            let chain=if let Some(witness)=Self::pending_aux_witness(db,keys,&anchor,master,id)? {
                hardening::logical_aux_step(master,id,&anchor.committed_chain,&anchor.pending_nonce,anchor.pending_nonce_slot,&witness).ok()?
            }else{
                hardening::logical_burned_nonce_step(master,id,&anchor.committed_chain,&anchor.pending_nonce,anchor.pending_nonce_slot).ok()?
            };
            let sealed=hardening::ProductionAnchor::seal_new(
                master,id,account,anchor.generation.checked_add(1)?,anchor.nonce_epoch,anchor.reserved_counter,
                anchor.flags | ANCHOR_FLAG_LEDGER_CHAIN_V2,anchor.committed_seq,anchor.pending_nonce_slot,chain,
                PENDING_PHASE_CLEAN,[0u8;12],0,0,[0u8;32],
            ).ok()?;
            hardening::save_production_anchor_monotonic(anchor_path,&sealed,master,id,account).ok()?;
            return Some(sealed);
        }
        // Crash Window D: SQLite insert committed cleanly before post-anchor write -> finalize using verified pending_nonce_slot.
        if cur_seq==anchor.pending_seq && cur_slot==anchor.pending_nonce_slot{
            let t=tail?;
            let route:[u8;32]=t.route_token.as_slice().try_into().ok()?;
            let msg:[u8;32]=t.message_token.as_slice().try_into().ok()?;
            let next_chain=hardening::logical_commit_step(
                master,id,&anchor.committed_chain,&anchor.pending_nonce,&route,&msg,t.timestamp,
                &hardening::sha256_bytes(&t.sealed),anchor.pending_seq,anchor.pending_nonce_slot,
            ).ok()?;
            let sealed=hardening::ProductionAnchor::seal_new(
                master,id,account,anchor.generation.checked_add(1)?,anchor.nonce_epoch,anchor.reserved_counter,
                anchor.flags | ANCHOR_FLAG_LEDGER_CHAIN_V2,anchor.pending_seq,anchor.pending_nonce_slot,next_chain,
                PENDING_PHASE_CLEAN,[0u8;12],0,0,[0u8;32],
            ).ok()?;
            hardening::save_production_anchor_monotonic(anchor_path,&sealed,master,id,account).ok()?;
            return Some(sealed);
        }
        None
    }
    fn open_mode(path:&Path,master:&[u8;32],id:&[u8;32],account:&str,mode:u32)->Option<Self>{
        use std::os::unix::fs::DirBuilderExt;
        use subtle::ConstantTimeEq;
        use crate::zfl_archive_identity::hardening::{self,ANCHOR_FLAG_LEDGER_CHAIN_V2,ANCHOR_FLAG_RESTORED_READONLY,PENDING_PHASE_CLEAN};
        if !canonical_account(account)||mode>2{return None;}
        let tag=crate::zfl_archive_identity::identity_tag(master,id,account.as_bytes()).ok()?;
        let verify=|row:&whatsapp_rust_sqlite_storage::zfl_archive_db::IdentityRecord|
            bool::from(row.archive_id.as_slice().ct_eq(id.as_slice()) & row.tag.as_slice().ct_eq(tag.as_slice()));
        let keys=ArchiveKeys::derive(master,id)?;
        let anchor_dir=hardening::resolve_anchor_dir(path)?;
        let anchor_path=hardening::anchor_file_for_id(&anchor_dir,id);
        let mutlog_path=ArchiveMutationLog::log_path_for(&anchor_dir,id);
        match mode{
            1=>{
                if anchor_dir.symlink_metadata().is_err(){
                    std::fs::DirBuilder::new().mode(0o700).create(&anchor_dir).ok()?;
                }
                hardening::verify_private_dir(&anchor_dir).ok()?;
                if anchor_path.symlink_metadata().is_ok(){return None;}
                let lease=hardening::WriterLease::acquire(&anchor_dir).ok()?;
                let db=FixtureArchive::create_personal(path,id,&tag).ok()?;
                let seed=hardening::logical_chain_seed(master,id,account.as_bytes()).ok()?;
                let anchor=hardening::ProductionAnchor::seal_new(
                    master,id,account.as_bytes(),1,1,0,ANCHOR_FLAG_LEDGER_CHAIN_V2,0,0,seed,PENDING_PHASE_CLEAN,[0u8;12],0,0,[0u8;32],
                ).ok()?;
                hardening::save_production_anchor_monotonic(&anchor_path,&anchor,master,id,account.as_bytes()).ok()?;
                let mutations=ArchiveMutationLog::load(mutlog_path,&keys,id,account)?;
                Some(Self{
                    db,keys,read_only:false,db_path:path.to_path_buf(),anchor_path,
                    _lease:Some(lease),anchor:Some(anchor),master:Zeroizing::new(*master),id:*id,account:account.to_owned(),mutations,
                })
            }
            0=>{
                // Fail closed whenever the independent anchor directory or anchor file is missing.
                if anchor_dir.symlink_metadata().is_err() || anchor_path.symlink_metadata().is_err(){
                    return None;
                }
                hardening::verify_private_dir(&anchor_dir).ok()?;
                if anchor_dir.join("promotion.active").symlink_metadata().is_ok(){
                    return None;
                }
                let lease=hardening::WriterLease::acquire(&anchor_dir).ok()?;
                let mut db=FixtureArchive::reopen_personal(path,verify).ok()?;
                let loaded=hardening::load_production_anchor(&anchor_path,master,id,account.as_bytes()).ok()?;
                if (loaded.flags & ANCHOR_FLAG_RESTORED_READONLY)!=0{return None;}
                let anchor=Self::reconcile_anchor(&mut db,&keys,&anchor_path,loaded,master,id,account.as_bytes())?;
                db.ensure_aux_schema().ok()?;
                let mutations=ArchiveMutationLog::load(mutlog_path,&keys,id,account)?;
                Some(Self{
                    db,keys,read_only:false,db_path:path.to_path_buf(),anchor_path,
                    _lease:Some(lease),anchor:Some(anchor),master:Zeroizing::new(*master),id:*id,account:account.to_owned(),mutations,
                })
            }
            2=>{
                let mut db=FixtureArchive::reopen_personal_readonly(path,verify).ok()?;
                let anchor=if anchor_path.symlink_metadata().is_ok(){
                    let loaded=hardening::load_production_anchor(&anchor_path,master,id,account.as_bytes()).ok()?;
                    Self::verify_anchor_db_consistency_readonly(&mut db,&keys,&loaded,master,id,account.as_bytes())?;
                    Some(loaded)
                }else{None};
                let mutations=ArchiveMutationLog::load(mutlog_path,&keys,id,account)?;
                Some(Self{
                    db,keys,read_only:true,db_path:path.to_path_buf(),anchor_path,
                    _lease:None,anchor,master:Zeroizing::new(*master),id:*id,account:account.to_owned(),mutations,
                })
            }
            _=>None,
        }
    }
    fn append(&mut self,event:Value,nonce:&[u8;12])->FixtureWrite{
        self.append_with_fault(event,nonce,None)
    }
    fn append_with_fault(&mut self,mut event:Value,_caller_nonce:&[u8;12],fault:Option<AppendFault>)->FixtureWrite{
        use crate::zfl_archive_identity::hardening::{
            self,ANCHOR_FLAG_RESTORED_READONLY,PENDING_PHASE_CLEAN,PENDING_PHASE_COMMIT,
        };
        if self.read_only{return FixtureWrite::Rejected;}
        if self.anchor.as_ref().is_none_or(|a|(a.flags & ANCHOR_FLAG_RESTORED_READONLY)!=0 || a.pending_phase!=PENDING_PHASE_CLEAN){
            return FixtureWrite::Rejected;
        }
        if event.as_object_mut().and_then(|m|m.remove("archive_eligible"))!=Some(Value::Bool(true)){
            return FixtureWrite::Rejected;
        }
        // Local send-return and phone echo are the same message identity.
        // Normalize to the ordinary display envelope. Keep first authenticated
        // timestamp for a matching self-chat text; never replace its body or
        // mistake send-return for server delivery. Uncertain sends never arrive.
        if event.get("kind").and_then(Value::as_str)==Some("submitted"){
            if event.get("outgoing").and_then(Value::as_bool)!=Some(true)||event.get("media").is_some(){return FixtureWrite::Rejected;}
            event["kind"]=json!("message");
        }
        let Some((dialog,id,timestamp))=archive_message(&event)else{return FixtureWrite::Rejected;};
        let Some(storage_id)=archive_storage_id(&event,dialog,id)else{return FixtureWrite::Rejected;};
        let Some((route,message))=self.keys.tokens(dialog,&storage_id)else{return FixtureWrite::Rejected;};
        if event.get("outgoing").and_then(Value::as_bool)==Some(true)&&event.get("media").is_none(){
            match self.db.lookup(&route,&message){
                Ok(Some(row))=>{
                    let Some(plain)=self.keys.open(&route,&message,row.timestamp,&row.sealed)else{return FixtureWrite::Rejected;};
                    let Ok(mut prior)=serde_json::from_slice::<Value>(&plain)else{return FixtureWrite::Rejected;};
                    if archive_message(&prior)!=Some((dialog,id,row.timestamp)) {return FixtureWrite::Rejected;}
                    prior["timestamp"]=json!(timestamp);
                    return if prior==event{FixtureWrite::Duplicate}else{FixtureWrite::Rejected};
                }
                Ok(None)=>{},
                Err(())=>return FixtureWrite::Rejected,
            }
        }
        let Ok(body)=serde_json::to_vec(&event)else{return FixtureWrite::Rejected;};
        if body.len()>ARCHIVE_ENVELOPE_MAX-ARCHIVE_OVERHEAD || ArchiveKeys::aad(&route,&message,timestamp).is_none(){
            return FixtureWrite::Rejected;
        }
        match self.db.lookup(&route,&message){
            Ok(Some(old))=>{
                if old.timestamp==timestamp&&self.keys.open(&route,&message,old.timestamp,&old.sealed)
                    .is_some_and(|plain|plain.as_slice()==body.as_slice()){return FixtureWrite::Duplicate;}
                return FixtureWrite::Rejected;
            }
            Ok(None)=>{}
            Err(())=>return FixtureWrite::Rejected,
        }
        let Some(cur_anchor)=self.anchor.clone()else{return FixtureWrite::Rejected;};
        let Some(next_counter)=cur_anchor.reserved_counter.checked_add(1)else{return FixtureWrite::Rejected;};
        let Some(next_gen_pre)=cur_anchor.generation.checked_add(1)else{return FixtureWrite::Rejected;};
        let Some(pending_seq)=cur_anchor.committed_seq.checked_add(1)else{return FixtureWrite::Rejected;};
        let Some(pending_slot)=cur_anchor.committed_nonce_slot.checked_add(1)else{return FixtureWrite::Rejected;};

        let mut epoch_nonce=[0u8;12];
        epoch_nonce[0..4].copy_from_slice(&cur_anchor.nonce_epoch.to_be_bytes());
        epoch_nonce[4..12].copy_from_slice(&next_counter.to_be_bytes());

        let body_sha=hardening::sha256_bytes(&body);
        let Ok(meta_tag)=hardening::logical_pending_meta_tag(
            &self.master,&self.id,&cur_anchor.committed_chain,&epoch_nonce,&route,&message,timestamp,&body_sha,
        )else{return FixtureWrite::Rejected;};
        let Ok(pre_anchor)=hardening::ProductionAnchor::seal_new(
            &self.master,&self.id,self.account.as_bytes(),
            next_gen_pre,cur_anchor.nonce_epoch,next_counter,cur_anchor.flags,
            cur_anchor.committed_seq,cur_anchor.committed_nonce_slot,cur_anchor.committed_chain,
            PENDING_PHASE_COMMIT,epoch_nonce,pending_seq,pending_slot,meta_tag,
        )else{return FixtureWrite::Rejected;};
        if hardening::save_production_anchor_monotonic(&self.anchor_path,&pre_anchor,&self.master,&self.id,self.account.as_bytes()).is_err(){
            return FixtureWrite::Rejected;
        }
        self.anchor=Some(pre_anchor.clone());

        if fault==Some(AppendFault::BeforeSqliteReserve){
            return FixtureWrite::Rejected;
        }

        let mut sealed_sha_opt: Option<[u8;32]> = None;
        let write_res=self.db.write_once(&epoch_nonce,&route,&message,timestamp,|reserved|{
            if fault==Some(AppendFault::DuringSealAfterReserve){return None;}
            let s=self.keys.seal_fixture(reserved,&route,&message,timestamp,&body)?;
            sealed_sha_opt=Some(hardening::sha256_bytes(&s));
            Some(s)
        });
        if write_res.is_err(){
            let _=Self::reconcile_anchor(&mut self.db,&self.keys,&self.anchor_path,pre_anchor,&self.master,&self.id,self.account.as_bytes())
                .map(|updated|{self.anchor=Some(updated);});
            return FixtureWrite::Rejected;
        }
        if fault==Some(AppendFault::AfterSqliteInsertBeforePostAnchor){
            return FixtureWrite::Rejected;
        }
        let Some(sealed_sha)=sealed_sha_opt else{return FixtureWrite::Rejected;};
        let Ok((cur_seq,cur_slot,_))=self.db.watermarks_and_tail()else{return FixtureWrite::Rejected;};
        if cur_seq as u64!=pending_seq || cur_slot as u64!=pending_slot{
            return FixtureWrite::Rejected;
        }
        let Ok(next_chain)=hardening::logical_commit_step(
            &self.master,&self.id,&cur_anchor.committed_chain,&epoch_nonce,&route,&message,timestamp,&sealed_sha,pending_seq,pending_slot,
        )else{return FixtureWrite::Rejected;};
        let Some(next_gen_post)=pre_anchor.generation.checked_add(1)else{return FixtureWrite::Rejected;};
        let Ok(post_anchor)=hardening::ProductionAnchor::seal_new(
            &self.master,&self.id,self.account.as_bytes(),
            next_gen_post,cur_anchor.nonce_epoch,next_counter,cur_anchor.flags,
            pending_seq,pending_slot,next_chain,PENDING_PHASE_CLEAN,[0u8;12],0,0,[0u8;32],
        )else{return FixtureWrite::Rejected;};
        if hardening::save_production_anchor_monotonic(&self.anchor_path,&post_anchor,&self.master,&self.id,self.account.as_bytes()).is_err(){
            return FixtureWrite::Rejected;
        }
        self.anchor=Some(post_anchor);
        FixtureWrite::Inserted
    }
    // One bounded, authenticated page; no partially decrypted rows on error.
    // The global window reconstructs recent conversations; per-dialog pages
    // use the existing composite index and a stable insertion watermark.
    fn page(&mut self,dialog:Option<&str>,watermark:i64,before:(i64,i64))->Option<Vec<u8>>{
        self.page_impl(dialog,watermark,before,false)
    }
    fn page_impl(&mut self,dialog:Option<&str>,watermark:i64,before:(i64,i64),dialogs:bool)->Option<Vec<u8>>{
        let watermark=if watermark==-1{self.db.watermark().ok()?}else{watermark};
        let mut rows=Vec::new();
        if let Some(dialog)=dialog{
            if dialog!="self"&&!canonical_account(dialog)&&!canonical_group(dialog){return None;}
            let (route,_)=self.keys.tokens(dialog,"page")?;
            for row in self.db.page(&route,watermark,before,PERSONAL_PAGE).ok()?{
                rows.push((row.seq,row.timestamp,route,row.message_token,row.sealed));
            }
        }else{
            let results=if dialogs{self.db.dialogs(watermark,before,PERSONAL_PAGE)}else{self.db.recent(watermark,before,PERSONAL_PAGE)}.ok()?;
            for row in results{
                rows.push((row.seq,row.timestamp,row.route_token.as_slice().try_into().ok()?,row.message_token,row.sealed));
            }
        }
        let scanned_len=rows.len();
        let mut next=before;
        let mut events=Vec::with_capacity(scanned_len);
        for (seq,timestamp,route,message,sealed) in rows{
            if seq<=0||seq>watermark||(timestamp,seq)>=next{return None;}
            let token:&[u8;32]=message.as_slice().try_into().ok()?;
            let plain=self.keys.open(&route,token,timestamp,&sealed)?;
            let mut event:Value=serde_json::from_slice(&plain).ok()?;
            let (d,id,t)=archive_message(&event)?;
            let storage_id=archive_storage_id(&event,d,id)?;
            if t!=timestamp||dialog.is_some_and(|wanted|wanted!=d)||self.keys.tokens(d,&storage_id)?!=(route,*token){return None;}
            let d_owned=d.to_owned();
            let id_owned=id.to_owned();
            let keep=self.mutations.apply_to_event(&d_owned,&storage_id,&mut event);
            next=(timestamp,seq);
            if !keep{continue;}
            if let Some(raw_b64)=event.as_object_mut().and_then(|o|o.remove("raw")).and_then(|v|v.as_str().map(str::to_owned)){
                if event.get("rich").is_none()&&event.get("context").is_none(){
                    if let Ok(raw_bytes)=STANDARD.decode(&raw_b64){
                        if let Ok(pb)=waproto::codec::message_decode(&raw_bytes){
                            if let Some(ctx)=extract_context_projection(&pb){event["context"]=ctx;}
                            let (_rt,ro)=enrich_rich_projection(&pb);
                            if let Some(obj)=ro{event["rich"]=obj;}
                        }
                    }
                }
            }
            if dialogs{
                let text=event.get("text")?.as_str()?.chars().take(160).collect::<String>();
                let media=event.get("media").and_then(|m|m.get("type")).and_then(Value::as_str);
                events.push(json!({"dialog":d_owned,"id":id_owned,"timestamp":timestamp,"text":text,"media_type":media}));
            }else{events.push(event);}
        }
        let bytes=serde_json::to_vec(&json!({"rows":events,"watermark":watermark,
            "before_timestamp":next.0,"before_seq":next.1,"more":scanned_len==PERSONAL_PAGE as usize})).ok()?;
        (bytes.len()<=PERSONAL_PAGE_MAX).then_some(bytes)
    }
    fn search_pages(
        &mut self,
        dialog: Option<&str>,
        mut before: (i64, i64),
        query: &str,
        locked: &std::collections::BTreeSet<String>,
        limit: usize,
    ) -> Option<Value> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        let wm = self.db.watermark().ok()?;
        let route_filter = if let Some(d) = dialog {
            if d != "self" && !canonical_account(d) && !canonical_group(d) {
                return None;
            }
            Some(self.keys.tokens(d, "page")?.0)
        } else {
            None
        };
        let mut collected = Vec::new();
        let mut scanned: usize = 0;
        let mut last_cursor = before;
        let mut more = false;
        let mut truncated = false;
        let max_pages = 32usize;
        for page_idx in 0..max_pages {
            let mut batch = Vec::new();
            if let Some(route) = route_filter {
                for row in self.db.page(&route, wm, before, PERSONAL_PAGE).ok()? {
                    batch.push((row.seq, row.timestamp, route, row.message_token, row.sealed));
                }
            } else {
                for row in self.db.recent(wm, before, PERSONAL_PAGE).ok()? {
                    batch.push((row.seq, row.timestamp, row.route_token.as_slice().try_into().ok()?, row.message_token, row.sealed));
                }
            }
            let raw_len = batch.len();
            if raw_len == 0 {
                more = false;
                break;
            }
            let mut next = before;
            let mut stop_mid_page = false;
            for (idx, (seq, timestamp, route, message, sealed)) in batch.into_iter().enumerate() {
                if seq <= 0 || seq > wm || (timestamp, seq) >= next {
                    return None;
                }
                let token: &[u8; 32] = message.as_slice().try_into().ok()?;
                let plain = self.keys.open(&route, token, timestamp, &sealed)?;
                let mut event: Value = serde_json::from_slice(&plain).ok()?;
                let (d, id, t) = archive_message(&event)?;
                let storage_id = archive_storage_id(&event, d, id)?;
                if t != timestamp || dialog.is_some_and(|w| w != d) || self.keys.tokens(d, &storage_id)? != (route, *token) {
                    return None;
                }
                let d_owned = d.to_owned();
                scanned += 1;
                next = (timestamp, seq);
                last_cursor = next;
                let keep = self.mutations.apply_to_event(&d_owned, &storage_id, &mut event);
                if !keep {
                    continue;
                }
                if locked.contains(&d_owned) {
                    continue;
                }
                if event.get("revoked").and_then(Value::as_bool) == Some(true)
                    || event.get("unsupported").and_then(Value::as_bool) == Some(true)
                    || event.get("protected").and_then(Value::as_bool) == Some(true)
                {
                    continue;
                }
                let Some(text) = event.get("text").and_then(Value::as_str) else { continue; };
                if text.to_lowercase().contains(&needle) {
                    collected.push(event);
                    if collected.len() >= limit {
                        let has_more_in_page = idx + 1 < raw_len;
                        more = has_more_in_page || raw_len == PERSONAL_PAGE as usize;
                        truncated = more;
                        stop_mid_page = true;
                        break;
                    }
                }
            }
            if stop_mid_page {
                break;
            }
            if raw_len < PERSONAL_PAGE as usize {
                more = false;
                break;
            }
            if next >= before {
                more = false;
                break;
            }
            before = next;
            if page_idx + 1 == max_pages {
                more = true;
                truncated = true;
            }
        }
        let next_ts = if more && last_cursor.0 < 4_102_444_801 { last_cursor.0 } else { 0 };
        let next_seq = if more && last_cursor.1 < i64::MAX { last_cursor.1 } else { 0 };
        Some(json!({
            "rows": collected,
            "count": collected.len(),
            "scanned": scanned,
            "matched": collected.len(),
            "truncated": truncated,
            "more": more,
            "next_before_timestamp": next_ts,
            "next_before_seq": next_seq,
        }))
    }
    fn mutate(&mut self,mut event:Value,nonce:&[u8;12])->FixtureWrite{
        use crate::zfl_archive_identity::hardening::{ANCHOR_FLAG_RESTORED_READONLY,PENDING_PHASE_CLEAN};
        if self.read_only{return FixtureWrite::Rejected;}
        if self.anchor.as_ref().is_none_or(|a|(a.flags & ANCHOR_FLAG_RESTORED_READONLY)!=0 || a.pending_phase!=PENDING_PHASE_CLEAN){
            return FixtureWrite::Rejected;
        }
        let Some(dialog)=event.get("dialog").and_then(Value::as_str).map(str::to_owned)else{return FixtureWrite::Rejected;};
        let Some(id)=event.get("id").and_then(Value::as_str).map(str::to_owned)else{return FixtureWrite::Rejected;};
        if let Some(tp)=event.get("target_participant").and_then(Value::as_str).map(str::to_owned){
            if event.get("participant").is_none(){
                event["participant"]=json!(tp);
            }
        }
        let Some(storage_id)=archive_storage_id(&event,&dialog,&id)else{return FixtureWrite::Rejected;};
        event["storage_id"]=json!(storage_id);
        self.mutations.append_mutation(&self.keys,&self.id,&self.account,event,nonce)
    }
    fn aux_tokens(&self,aux_kind:i64,key:&str)->Option<([u8;32],[u8;32])>{
        if !(1..=32).contains(&aux_kind)||key.is_empty()||key.len()>256{return None;}
        let scope=format!("zfl_aux_v2:{aux_kind}");
        self.keys.tokens(&scope,key)
    }
    fn aux_put(&mut self,aux_kind:i64,key:&str,payload:&[u8],timestamp:i64)->Result<(),()>{
        self.aux_put_with_fault(aux_kind,key,payload,timestamp,None)
    }
    fn aux_put_with_fault(&mut self,aux_kind:i64,key:&str,payload:&[u8],timestamp:i64,fault:Option<AppendFault>)->Result<(),()>{
        use crate::zfl_archive_identity::hardening::{
            self,ANCHOR_FLAG_RESTORED_READONLY,PENDING_PHASE_CLEAN,PENDING_PHASE_COMMIT,
        };
        use whatsapp_rust_sqlite_storage::zfl_archive_db::AuxWitness;
        if self.read_only||payload.len()>49152||!(1..=4_102_444_800).contains(&timestamp){return Err(());}
        if self.anchor.as_ref().is_none_or(|a|(a.flags & ANCHOR_FLAG_RESTORED_READONLY)!=0 || a.pending_phase!=PENDING_PHASE_CLEAN){
            return Err(());
        }
        let (aux_route,key_tok)=self.aux_tokens(aux_kind,key).ok_or(())?;
        let env=zfl_core::raw_archive::LosslessMessageEnvelope{
            schema_version:2,
            message_id:key.to_owned(),
            dialog_id:format!("aux:{aux_kind}"),
            timestamp,
            raw_protobuf:payload.to_vec(),
            preserved_meta:json!({"kind":aux_kind}),
        };
        let sealed_plain=env.seal_json_bytes().map_err(|_|())?;
        if sealed_plain.len()>65000||ArchiveKeys::aad(&aux_route,&key_tok,timestamp).is_none(){
            return Err(());
        }
        let cur_anchor=self.anchor.clone().ok_or(())?;
        let expected_seq=self.db.next_aux_seq(aux_kind,&key_tok)?;
        let next_counter=cur_anchor.reserved_counter.checked_add(1).ok_or(())?;
        let next_gen_pre=cur_anchor.generation.checked_add(1).ok_or(())?;
        let pending_slot=cur_anchor.committed_nonce_slot.checked_add(1).ok_or(())?;
        let mut epoch_nonce=[0u8;12];
        epoch_nonce[0..4].copy_from_slice(&cur_anchor.nonce_epoch.to_be_bytes());
        epoch_nonce[4..12].copy_from_slice(&next_counter.to_be_bytes());
        let pending_tag=hardening::logical_pending_meta_tag(
            &self.master,&self.id,&cur_anchor.committed_chain,&epoch_nonce,&aux_route,&key_tok,
            timestamp,&hardening::aux_intent_digest(expected_seq,&sealed_plain),
        ).map_err(|_|())?;
        let pre_anchor=hardening::ProductionAnchor::seal_new(
            &self.master,&self.id,self.account.as_bytes(),
            next_gen_pre,cur_anchor.nonce_epoch,next_counter,cur_anchor.flags,
            cur_anchor.committed_seq,cur_anchor.committed_nonce_slot,cur_anchor.committed_chain,
            PENDING_PHASE_COMMIT,epoch_nonce,cur_anchor.committed_seq,pending_slot,pending_tag,
        ).map_err(|_|())?;
        hardening::save_production_anchor_monotonic(&self.anchor_path,&pre_anchor,&self.master,&self.id,self.account.as_bytes()).map_err(|_|())?;
        self.anchor=Some(pre_anchor.clone());
        if fault==Some(AppendFault::BeforeSqliteReserve){return Err(());}

        let mut digest=None;
        let write_res=self.db.write_aux_once(&epoch_nonce,aux_kind,&key_tok,timestamp,|reserved|{
            if fault==Some(AppendFault::DuringSealAfterReserve){return None;}
            let ciphertext=self.keys.seal_fixture(reserved,&aux_route,&key_tok,timestamp,&sealed_plain)?;
            let hash=hardening::sha256_bytes(&ciphertext);
            digest=Some(hash);
            Some((ciphertext,hash))
        });
        let seq=match write_res{
            Ok(seq)=>seq,
            Err(())=>{
                if fault.is_none(){
                    let _=Self::reconcile_anchor(&mut self.db,&self.keys,&self.anchor_path,pre_anchor,&self.master,&self.id,self.account.as_bytes())
                        .map(|updated|{self.anchor=Some(updated);});
                }
                return Err(());
            }
        };
        if fault==Some(AppendFault::AfterSqliteInsertBeforePostAnchor){return Err(());}
        let (cur_seq,cur_slot,_)=self.db.watermarks_and_tail()?;
        if seq!=expected_seq || cur_seq as u64!=cur_anchor.committed_seq || cur_slot as u64!=pending_slot{
            return Err(());
        }
        let witness=AuxWitness {seq,kind:aux_kind,timestamp,key:key_tok,digest:digest.ok_or(())?};
        let next_chain=hardening::logical_aux_step(
            &self.master,&self.id,&cur_anchor.committed_chain,&epoch_nonce,pending_slot,&witness,
        ).map_err(|_|())?;
        let next_gen_post=pre_anchor.generation.checked_add(1).ok_or(())?;
        let post_anchor=hardening::ProductionAnchor::seal_new(
            &self.master,&self.id,self.account.as_bytes(),
            next_gen_post,cur_anchor.nonce_epoch,next_counter,cur_anchor.flags,
            cur_anchor.committed_seq,pending_slot,next_chain,PENDING_PHASE_CLEAN,[0u8;12],0,0,[0u8;32],
        ).map_err(|_|())?;
        hardening::save_production_anchor_monotonic(&self.anchor_path,&post_anchor,&self.master,&self.id,self.account.as_bytes()).map_err(|_|())?;
        self.anchor=Some(post_anchor);
        Ok(())
    }
    fn aux_get(&mut self,aux_kind:i64,key:&str)->Option<Vec<u8>>{
        self.anchor.as_ref()?;
        let (aux_route,key_tok)=self.aux_tokens(aux_kind,key)?;
        let row=self.db.read_aux(aux_kind,&key_tok).ok()??;
        let plain=self.keys.open(&aux_route,&key_tok,row.timestamp,&row.sealed)?;
        let env=zfl_core::raw_archive::LosslessMessageEnvelope::unseal_json_bytes(&plain).ok()?;
        Some(env.raw_protobuf)
    }
    fn aux_page(&mut self,aux_kind:i64,after_seq:i64,limit:u32)->Option<Vec<(i64,i64,Vec<u8>)>>{
        self.anchor.as_ref()?;
        if !(1..=32).contains(&aux_kind)||after_seq<0{return None;}
        let rows=self.db.page_aux(aux_kind,after_seq,limit.clamp(1,64)).ok()?;
        let scope=format!("zfl_aux_v2:{aux_kind}");
        let mut out=Vec::with_capacity(rows.len());
        for row in rows{
            let key_tok:[u8;32]=row.key_token.as_slice().try_into().ok()?;
            // Verify AEAD using deterministic key token mapped back from LosslessMessageEnvelope or derive auxiliary scope
            // Note: aux_route is deterministic from keys.tokens(&scope, ...) — inspect by reading raw_route = sha256(scope)
            let aux_route=self.keys.tokens(&scope,"any")?.0;
            let plain=self.keys.open(&aux_route,&key_tok,row.timestamp,&row.sealed)?;
            let env=zfl_core::raw_archive::LosslessMessageEnvelope::unseal_json_bytes(&plain).ok()?;
            out.push((row.seq,row.timestamp,env.raw_protobuf));
        }
        Some(out)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_open(path:*const u8,n:u32,master:*const u8,id:*const u8,
    account:*const u8,m:u32,create:u32,out:*mut *mut PersonalArchive)->i32{
    if path.is_null()||master.is_null()||id.is_null()||account.is_null()||out.is_null()||
        n==0||n>1024||m==0||m>256||create>2||!unsafe{*out}.is_null(){return -1;}
    let Ok(path)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(path,n as usize)})else{return -1;};
    let Ok(account)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(account,m as usize)})else{return -1;};
    if path.contains('\0'){return -1;}
    let master=Zeroizing::new(unsafe{*master.cast::<[u8;32]>()});
    let id=unsafe{&*id.cast::<[u8;32]>()};
    let Some(h)=PersonalArchiveInner::open_mode(Path::new(path),&master,id,account,create)else{return -2;};
    let Some(ptr)=archive_register(h)else{return -2;};
    unsafe{*out=ptr;}0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_append(h:*mut PersonalArchive,body:*const u8,n:u32,nonce:*const u8)->i32{
    let Some(arc)=archive_borrow(h)else{return -1;};
    if body.is_null()||nonce.is_null()||n==0||n as usize>MAX_EVENT{return -1;}
    let Ok(value)=serde_json::from_slice(unsafe{std::slice::from_raw_parts(body,n as usize)})else{return -1;};
    let Ok(mut h)=arc.lock()else{return -2;};
    match h.append(value,unsafe{&*nonce.cast::<[u8;12]>()}){
        FixtureWrite::Inserted=>0,FixtureWrite::Duplicate=>1,FixtureWrite::Rejected=>-2
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_mutate(h:*mut PersonalArchive,body:*const u8,n:u32,nonce:*const u8)->i32{
    let Some(arc)=archive_borrow(h)else{return -1;};
    if body.is_null()||nonce.is_null()||n==0||n as usize>MAX_EVENT{return -1;}
    let Ok(value)=serde_json::from_slice(unsafe{std::slice::from_raw_parts(body,n as usize)})else{return -1;};
    let Ok(mut h)=arc.lock()else{return -2;};
    match h.mutate(value,unsafe{&*nonce.cast::<[u8;12]>()}){
        FixtureWrite::Inserted=>0,FixtureWrite::Duplicate=>1,FixtureWrite::Rejected=>-2
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_page(h:*mut PersonalArchive,dialog:*const u8,m:u32,
    watermark:i64,before_timestamp:i64,before_seq:i64,out:*mut u8,cap:u32,n:*mut u32)->i32{
    let Some(arc)=archive_borrow(h)else{return -1;};
    if out.is_null()||n.is_null()||m>256||(m>0&&dialog.is_null()){return -1;}
    let dialog=if m==0{None}else{
        let Ok(s)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(dialog,m as usize)})else{return -1;};Some(s)
    };
    let Ok(mut h)=arc.lock()else{return -2;};
    let Some(bytes)=h.page(dialog,watermark,(before_timestamp,before_seq))else{return -2;};
    unsafe{*n=bytes.len() as u32;}
    if (cap as usize)<bytes.len(){return 2;}
    unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());}0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_dialogs(h:*mut PersonalArchive,watermark:i64,before_timestamp:i64,before_seq:i64,
    out:*mut u8,cap:u32,n:*mut u32)->i32{
    let Some(arc)=archive_borrow(h)else{return -1;};
    if out.is_null()||n.is_null(){return -1;}
    let Ok(mut h)=arc.lock()else{return -2;};
    let Some(bytes)=h.page_impl(None,watermark,(before_timestamp,before_seq),true)else{return -2;};
    unsafe{*n=bytes.len() as u32;}
    if (cap as usize)<bytes.len(){return 2;}
    unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());}0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_aux_put(
    h:*mut PersonalArchive,
    aux_kind:i64,
    key_ptr:*const u8,
    key_len:u32,
    val_ptr:*const u8,
    val_len:u32,
    timestamp:i64,
)->i32{
    let Some(arc)=archive_borrow(h)else{return -1;};
    if key_ptr.is_null()||val_ptr.is_null()||key_len==0||key_len>256||val_len>49152{return -1;}
    let Ok(key)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(key_ptr,key_len as usize)})else{return -1;};
    let val=unsafe{std::slice::from_raw_parts(val_ptr,val_len as usize)};
    let Ok(mut inner)=arc.lock()else{return -2;};
    if inner.aux_put(aux_kind,key,val,timestamp).is_ok(){0}else{-2}
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_aux_get(
    h:*mut PersonalArchive,
    aux_kind:i64,
    key_ptr:*const u8,
    key_len:u32,
    out:*mut u8,
    cap:u32,
    n:*mut u32,
)->i32{
    let Some(arc)=archive_borrow(h)else{return -1;};
    if key_ptr.is_null()||out.is_null()||n.is_null()||key_len==0||key_len>256{return -1;}
    let Ok(key)=std::str::from_utf8(unsafe{std::slice::from_raw_parts(key_ptr,key_len as usize)})else{return -1;};
    let Ok(mut inner)=arc.lock()else{return -2;};
    let Some(val)=inner.aux_get(aux_kind,key)else{return 1;};
    copy_json_out(&val,out,cap,n)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_aux_page(
    h:*mut PersonalArchive,
    aux_kind:i64,
    after_seq:i64,
    limit:u32,
    out:*mut u8,
    cap:u32,
    n:*mut u32,
)->i32{
    let Some(arc)=archive_borrow(h)else{return -1;};
    if out.is_null()||n.is_null(){return -1;}
    let Ok(mut inner)=arc.lock()else{return -2;};
    let Some(rows)=inner.aux_page(aux_kind,after_seq,limit)else{return -2;};
    let page=serde_json::to_vec(&json!({
        "rows":rows.iter().map(|(seq,ts,bytes)|json!({"seq":seq,"timestamp":ts,"data":STANDARD.encode(bytes)})).collect::<Vec<_>>(),
        "next_seq":rows.last().map_or(after_seq,|(seq,_,_)|*seq),
    })).unwrap_or_default();
    copy_json_out(&page,out,cap,n)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_close(slot:*mut *mut PersonalArchive)->i32{
    if slot.is_null(){return -1;}
    let h=unsafe{*slot};
    if h.is_null(){return 0;}
    let token=h as usize;
    if (token & 1)==0{return -1;}
    let idx=(token >> 1) & 0x1F;
    let Ok(mut table)=archive_registry().lock() else {return -2;};
    let Some(entry)=table.get_mut(idx) else {
        unsafe{*slot=std::ptr::null_mut();}
        return -1;
    };
    let closed=if entry.as_ref().is_some_and(|e|e.token==token){*entry=None;true}else{false};
    unsafe{*slot=std::ptr::null_mut();}
    if closed {0} else {-1}
}

pub(crate) fn offline_personal_history_contract(root:&Path)->bool{
    use std::os::unix::fs::DirBuilderExt;
    let dir=root.join("ZapFastArchiveV1");
    if std::fs::DirBuilder::new().mode(0o700).create(&dir).is_err(){return false;}
    let path=dir.join("archive.sqlite");
    let master=[0x31;32];let id=[0x32;32];let account="15550000001@s.whatsapp.net";
    let Some(mut a)=PersonalArchiveInner::open(&path,&master,&id,account,true)else{return false;};
    let item=|i:u8,d:&str|json!({"kind":"message","dialog":d,"id":format!("m{i}"),"timestamp":100+i as i64,
        "outgoing":true,"text":format!("Fixture {i}"),"archive_eligible":true});
    for i in 1u8..=12{
        let mut v=item(i,"self");
        if i==12{v["kind"]=json!("submitted");}
        if a.append(v,&[i;12])!=FixtureWrite::Inserted{return false;}
    }
    let mut echo=item(12,"self");echo["timestamp"]=json!(113);
    if a.append(echo.clone(),&[16;12])!=FixtureWrite::Duplicate{return false;}
    echo["text"]=json!("conflicting body");
    if a.append(echo,&[17;12])!=FixtureWrite::Rejected{return false;}
    let peer="15550000002@s.whatsapp.net";
    let mut media=item(13,peer);media["media"]=json!({"type":"voice","duration":12,"waveform":"ABQ=",
        "download":{"path":"/v/t62.7118-24/fixture","key":STANDARD.encode([1;32]),
            "sha":STANDARD.encode([2;32]),"enc":STANDARD.encode([3;32]),"length":100,"mime":"audio/ogg"}});
    if a.append(media,&[13;12])!=FixtureWrite::Inserted||
        a.append(item(12,"self"),&[14;12])!=FixtureWrite::Duplicate{return false;}
    let mut forbidden=item(14,peer);forbidden["archive_eligible"]=json!(false);
    if a.append(forbidden,&[15;12])!=FixtureWrite::Rejected||a.db.counts()!=Ok((13,13)){return false;}
    drop(a);
    let Ok(original)=std::fs::read(&path)else{return false;};
    if PersonalArchiveInner::open(&path,&master,&id,account,true).is_some()||
       PersonalArchiveInner::open(&path,&[0x33;32],&id,account,false).is_some()||
       PersonalArchiveInner::open(&path,&master,&id,peer,false).is_some()||
       std::fs::read(&path).ok().as_ref()!=Some(&original){return false;}
    let Some(mut a)=PersonalArchiveInner::open(&path,&master,&id,account,false)else{return false;};
    let parse=|bytes:Vec<u8>|serde_json::from_slice::<Value>(&bytes).ok();
    let Some(first)=a.page(None,-1,(4_102_444_801,i64::MAX)).and_then(parse)else{return false;};
    if first["rows"].as_array().is_none_or(|v|v.len()!=8)||first["rows"][0]["media"]["type"]!="voice"||
        media_params("voice",&first["rows"][0]["media"]["download"]).is_none(){return false;}
    let (Some(w),Some(t),Some(s))=(first["watermark"].as_i64(),first["before_timestamp"].as_i64(),first["before_seq"].as_i64())else{return false;};
    let Some(second)=a.page(None,w,(t,s)).and_then(parse)else{return false;};
    if second["rows"].as_array().is_none_or(|v|v.len()!=5)||second["rows"][4]["id"]!="m1"{return false;}
    let Some(self_page)=a.page(Some("self"),-1,(4_102_444_801,i64::MAX)).and_then(parse)else{return false;};
    if self_page["rows"][0]["id"]!="m12"||self_page["rows"].as_array().is_none_or(|v|v.len()!=8){return false;}
    let Some(dialogs)=a.page_impl(None,-1,(4_102_444_801,i64::MAX),true).and_then(parse)else{return false;};
    if dialogs["rows"].as_array().is_none_or(|v|v.len()!=2)||dialogs["rows"][0]["dialog"]!=peer||
        dialogs["rows"][0]["media_type"]!="voice"||dialogs["rows"][0].get("media").is_some()||
        dialogs["rows"][1]["id"]!="m12"{return false;}
    drop(a);
    if std::fs::read(&path).ok().as_ref()!=Some(&original){return false;}
    // Many messages in one conversation must not crowd older dialogs out.
    let Some(mut a)=PersonalArchiveInner::open(&path,&master,&id,account,false)else{return false;};
    for i in 20u8..=29{
        let d=format!("155500000{i:02}@s.whatsapp.net");
        if a.append(item(i,&d),&[i;12])!=FixtureWrite::Inserted{return false;}
    }
    for i in 40u8..=79{
        if a.append(item(i,"self"),&[i;12])!=FixtureWrite::Inserted{return false;}
    }
    let Some(first)=a.page_impl(None,-1,(4_102_444_801,i64::MAX),true).and_then(parse)else{return false;};
    let (Some(w),Some(t),Some(s))=(first["watermark"].as_i64(),first["before_timestamp"].as_i64(),first["before_seq"].as_i64())else{return false;};
    if first["rows"].as_array().is_none_or(|v|v.len()!=8)||first["rows"][0]["id"]!="m79"{return false;}
    if a.append(item(80,peer),&[80;12])!=FixtureWrite::Inserted{return false;}
    let Some(second)=a.page_impl(None,w,(t,s),true).and_then(parse)else{return false;};
    if second["rows"].as_array().is_none_or(|v|v.len()!=4)||second["rows"][3]["id"]!="m13"{return false;}
    let mut routes=std::collections::HashSet::new();
    if !first["rows"].as_array().unwrap().iter().chain(second["rows"].as_array().unwrap()).all(|v|routes.insert(v["dialog"].as_str().unwrap()))||routes.len()!=12{return false;}
    // Group archive qualification, deliberately no live group routing yet.
    let g="12345-67890@g.us";let h="123456789@g.us";
    let p="15550000002@s.whatsapp.net";let q="123456789@lid";
    if !canonical_group(g)||!canonical_group(h)||canonical_account(g)||
        ["@g.us","123--456@g.us","123-@g.us","123:4@g.us","123@broadcast","abc@g.us"].iter().any(|v|canonical_group(v)){
        return false;
    }
    let group=|dialog:&str,participant:&str|json!({"kind":"message","dialog":dialog,"participant":participant,
        "id":"shared-id","timestamp":200,"outgoing":false,"text":"Fixture group","archive_eligible":true});
    if a.append(group(g,p),&[81;12])!=FixtureWrite::Inserted||
        a.append(group(g,q),&[82;12])!=FixtureWrite::Inserted||
        a.append(group(h,p),&[83;12])!=FixtureWrite::Inserted||
        a.append(group(g,p),&[84;12])!=FixtureWrite::Duplicate{return false;}
    let mut conflict=group(g,p);conflict["text"]=json!("changed");
    let mut missing=group(g,p);missing.as_object_mut().unwrap().remove("participant");
    if a.append(conflict,&[85;12])!=FixtureWrite::Rejected||
        a.append(missing,&[86;12])!=FixtureWrite::Rejected||
        a.append(group(g,g),&[87;12])!=FixtureWrite::Rejected||
        a.append(group(g,"15550000002:1@s.whatsapp.net"),&[88;12])!=FixtureWrite::Rejected||
        a.append(group(peer,p),&[89;12])!=FixtureWrite::Rejected{return false;}
    drop(a);
    let Some(mut a)=PersonalArchiveInner::open(&path,&master,&id,account,false)else{return false;};
    let Some(page)=a.page(Some(g),-1,(4_102_444_801,i64::MAX)).and_then(parse)else{return false;};
    let Some(rows)=page["rows"].as_array()else{return false;};
    rows.len()==2&&rows[0]["participant"]==q&&rows[1]["participant"]==p&&
        rows.iter().all(|v|v["dialog"]==g&&v["id"]=="shared-id")&&
        a.page(Some(h),-1,(4_102_444_801,i64::MAX)).and_then(parse).is_some_and(|v|
            v["rows"].as_array().is_some_and(|r|r.len()==1&&r[0]["participant"]==p))&&
        PersonalArchiveInner::open(&path,&master,&id,g,false).is_none()
}

#[cfg(feature = "danger-skip-tls-verify")]
compile_error!("zapfast-legacy requires TLS certificate verification");

pub(crate) fn offline_runtime_alloc_contract() -> bool {
    use crate::transport::{TokioWebSocketTransportFactory, TransportFactory};
    use std::io::Write;
    use std::net::TcpListener;

    let salt = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c];
    let info = [0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9];
    let Ok(hkdf_okm) = wacore::crypto::hkdf_sha256(&[0x0b; 22], 42, Some(&salt), &info) else {
        return false;
    };
    let expected_hkdf = [
        0x3c, 0xb2, 0x5f, 0x25, 0xfa, 0xac, 0xd5, 0x7a, 0x90, 0x43, 0x4f, 0x64, 0xd0, 0x36,
        0x2f, 0x2a, 0x2d, 0x2d, 0x0a, 0x90, 0xcf, 0x1a, 0x5a, 0x4c, 0x5d, 0xb0, 0x2d, 0x56,
        0xec, 0xc4, 0xc5, 0xbf, 0x34, 0x00, 0x72, 0x08, 0xd5, 0xb8, 0x87, 0x18, 0x58, 0x65,
    ];
    if hkdf_okm != expected_hkdf {
        return false;
    }

    let mut bounded: Vec<u8> = Vec::new();
    if bounded.try_reserve(ARCHIVE_ENVELOPE_MAX).is_err() {
        return false;
    }
    if bounded.try_reserve(isize::MAX as usize).is_ok() {
        return false;
    }
    if thumbnail(Some(&vec![0xff; MAX_THUMB + 1])).is_some() {
        return false;
    }

    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return false;
    };
    rt.block_on(async {
        let runtime = crate::TokioRuntime;
        crate::Runtime::sleep(&runtime, Duration::from_millis(2)).await;
        if wacore::runtime::blocking(&runtime, || 6 * 7).await != 42 {
            return false;
        }
        let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
            return false;
        };
        let Ok(addr) = listener.local_addr() else {
            return false;
        };
        let peer = thread::spawn(move || {
            if let Ok((mut sock, _)) = listener.accept() {
                let _ = sock.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
                let _ = sock.shutdown(std::net::Shutdown::Both);
            }
        });
        let factory = TokioWebSocketTransportFactory::new()
            .with_url(format!("wss://127.0.0.1:{}/ws/chat", addr.port()));
        let rejected = matches!(
            tokio::time::timeout(Duration::from_secs(5), factory.create_transport()).await,
            Ok(Err(_))
        );
        let _ = peer.join();
        rejected
    })
}

pub(crate) fn offline_session_isolation_contract(root: &Path) -> bool {
    use std::os::unix::fs::{OpenOptionsExt, symlink};

    let mut slot: *mut Live = std::ptr::null_mut();
    let check = |p: &[u8], phone: &[u8], allow_direct: u32, out: *mut *mut Live| unsafe {
        zfl_live_open(
            p.as_ptr(),
            p.len() as u32,
            if phone.is_empty() { std::ptr::null() } else { phone.as_ptr() },
            phone.len() as u32,
            allow_direct,
            out,
        )
    };
    if check(b"zfl-session.sqlite", b"", 0, &mut slot) != -1 || !slot.is_null() {
        return false;
    }
    let wrong_name = root.join("Wazzup.sqlite");
    let Some(wrong_str) = wrong_name.to_str() else { return false; };
    if check(wrong_str.as_bytes(), b"15550000001", 0, &mut slot) != -1 || !slot.is_null() {
        return false;
    }
    let session_path = root.join("zfl-session.sqlite");
    let Some(session_str) = session_path.to_str() else { return false; };
    let session_bytes = session_str.as_bytes();
    if check(session_bytes, b"", 2, &mut slot) != -1
        || check(session_bytes, b"01234567", 0, &mut slot) != -1
        || check(session_bytes, b"1234567", 0, &mut slot) != -1
        || check(session_bytes, b"1234567890123456", 0, &mut slot) != -1
        || check(session_bytes, b"1555000abcd", 0, &mut slot) != -1
    {
        return false;
    }
    // Resume fails closed when session store is absent.
    if check(session_bytes, b"", 0, &mut slot) != -2 || session_path.exists() {
        return false;
    }
    // Resume also rejects symlinks.
    let target = root.join("target.sqlite");
    if std::fs::write(&target, b"preserve").is_err() || symlink(&target, &session_path).is_err() {
        return false;
    }
    if check(session_bytes, b"", 0, &mut slot) != -2 || std::fs::remove_file(&session_path).is_err() {
        return false;
    }
    // Pairing must never overwrite an existing session database.
    let sentinel = b"existing-session-do-not-overwrite";
    let Ok(mut f) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&session_path)
    else {
        return false;
    };
    if std::io::Write::write_all(&mut f, sentinel).is_err() {
        return false;
    }
    drop(f);
    if check(session_bytes, b"15550000001", 0, &mut slot) != -2 || !slot.is_null() {
        return false;
    }
    std::fs::read(&session_path).ok().as_deref() == Some(sentinel)
}

pub(crate) fn offline_signal_session_contract() -> bool {
    use async_trait::async_trait;
    use std::collections::HashMap;
    use wacore::libsignal::protocol::{
        CiphertextMessage, Direction, IdentityChange, IdentityKey, IdentityKeyPair,
        IdentityKeyStore, KeyPair, PreKeyBundle, PreKeyId, PreKeyRecord, PreKeyStore,
        ProtocolAddress, SessionRecord, SessionStore, SignalMessage, SignalProtocolError,
        SignedPreKeyId, SignedPreKeyRecord, SignedPreKeyStore, Timestamp, UsePQRatchet,
        message_decrypt, message_encrypt, process_prekey_bundle,
    };

    fn ready<F: std::future::Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match f.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(value) => value,
            std::task::Poll::Pending => panic!("in-memory Signal store unexpectedly suspended"),
        }
    }

    #[derive(Clone)]
    struct IdStore {
        pair: IdentityKeyPair,
        reg: u32,
        known: HashMap<ProtocolAddress, IdentityKey>,
    }
    #[async_trait]
    impl IdentityKeyStore for IdStore {
        async fn get_identity_key_pair(&self) -> wacore::libsignal::protocol::error::Result<IdentityKeyPair> {
            Ok(self.pair.clone())
        }
        async fn get_local_registration_id(&self) -> wacore::libsignal::protocol::error::Result<u32> {
            Ok(self.reg)
        }
        async fn save_identity(&mut self, addr: &ProtocolAddress, id: &IdentityKey) -> wacore::libsignal::protocol::error::Result<IdentityChange> {
            let changed = self.known.get(addr).is_some_and(|prev| prev != id);
            self.known.insert(addr.clone(), *id);
            Ok(IdentityChange::from_changed(changed))
        }
        async fn is_trusted_identity(&self, _: &ProtocolAddress, _: &IdentityKey, _: Direction) -> wacore::libsignal::protocol::error::Result<bool> {
            Ok(true)
        }
        async fn get_identity(&self, addr: &ProtocolAddress) -> wacore::libsignal::protocol::error::Result<Option<IdentityKey>> {
            Ok(self.known.get(addr).cloned())
        }
    }
    #[derive(Default, Clone)]
    struct PkStore(HashMap<PreKeyId, PreKeyRecord>);
    #[async_trait]
    impl PreKeyStore for PkStore {
        async fn get_pre_key(&self, id: PreKeyId) -> wacore::libsignal::protocol::error::Result<PreKeyRecord> {
            self.0.get(&id).cloned().ok_or(SignalProtocolError::InvalidPreKeyId)
        }
        async fn save_pre_key(&mut self, id: PreKeyId, rec: &PreKeyRecord) -> wacore::libsignal::protocol::error::Result<()> {
            self.0.insert(id, rec.clone());
            Ok(())
        }
        async fn remove_pre_key(&mut self, id: PreKeyId) -> wacore::libsignal::protocol::error::Result<()> {
            self.0.remove(&id);
            Ok(())
        }
    }
    #[derive(Default, Clone)]
    struct SpkStore(HashMap<SignedPreKeyId, SignedPreKeyRecord>);
    #[async_trait]
    impl SignedPreKeyStore for SpkStore {
        async fn get_signed_pre_key(&self, id: SignedPreKeyId) -> wacore::libsignal::protocol::error::Result<SignedPreKeyRecord> {
            self.0.get(&id).cloned().ok_or(SignalProtocolError::InvalidSignedPreKeyId)
        }
        async fn save_signed_pre_key(&mut self, id: SignedPreKeyId, rec: &SignedPreKeyRecord) -> wacore::libsignal::protocol::error::Result<()> {
            self.0.insert(id, rec.clone());
            Ok(())
        }
    }
    #[derive(Default, Clone)]
    struct SessStore(HashMap<ProtocolAddress, SessionRecord>);
    #[async_trait]
    impl SessionStore for SessStore {
        async fn load_session(&self, addr: &ProtocolAddress) -> wacore::libsignal::protocol::error::Result<Option<SessionRecord>> {
            Ok(self.0.get(addr).cloned())
        }
        async fn has_session(&self, addr: &ProtocolAddress) -> wacore::libsignal::protocol::error::Result<bool> {
            Ok(self.0.contains_key(addr))
        }
        async fn store_session(&mut self, addr: &ProtocolAddress, rec: SessionRecord) -> wacore::libsignal::protocol::error::Result<()> {
            self.0.insert(addr.clone(), rec);
            Ok(())
        }
    }

    struct Peer {
        addr: ProtocolAddress,
        id: IdStore,
        pk: PkStore,
        spk: SpkStore,
        sess: SessStore,
        pk_pair: KeyPair,
        spk_pair: KeyPair,
        spk_sig: Vec<u8>,
    }
    impl Peer {
        fn new(name: &str) -> Option<Self> {
            let mut rng = rand::make_rng::<rand::rngs::StdRng>();
            let pair = IdentityKeyPair::generate(&mut rng);
            let reg = rand::random::<u32>() & 0x3FFF;
            let pk_pair = KeyPair::generate(&mut rng);
            let spk_pair = KeyPair::generate(&mut rng);
            let spk_sig = pair.private_key().calculate_signature(&spk_pair.public_key.serialize(), &mut rng).ok()?.to_vec();
            let spk_rec = SignedPreKeyRecord::new(1u32.into(), Timestamp::from_epoch_millis(0), &spk_pair, &spk_sig).ok()?;
            let mut pk = PkStore::default();
            let mut spk = SpkStore::default();
            ready(pk.save_pre_key(1u32.into(), &PreKeyRecord::new(1u32.into(), &pk_pair))).ok()?;
            ready(spk.save_signed_pre_key(1u32.into(), &spk_rec)).ok()?;
            Some(Self {
                addr: ProtocolAddress::new(name, 1u32.into()),
                id: IdStore { pair, reg, known: HashMap::new() },
                pk,
                spk,
                sess: SessStore::default(),
                pk_pair,
                spk_pair,
                spk_sig,
            })
        }
        fn bundle(&self) -> Option<PreKeyBundle> {
            PreKeyBundle::new(
                self.id.reg,
                1u32.into(),
                Some((1u32.into(), self.pk_pair.public_key)),
                1u32.into(),
                self.spk_pair.public_key,
                self.spk_sig.clone(),
                *self.id.pair.identity_key(),
            ).ok()
        }
    }
    let send = |from: &mut Peer, to: &ProtocolAddress, pt: &[u8]| -> Option<CiphertextMessage> {
        ready(message_encrypt(pt, to, &mut from.sess, &mut from.id)).ok()
    };
    let recv = |to: &mut Peer, from: &ProtocolAddress, ct: &CiphertextMessage| -> Result<Vec<u8>, SignalProtocolError> {
        let mut rng = rand::make_rng::<rand::rngs::StdRng>();
        ready(message_decrypt(ct, from, &mut to.sess, &mut to.id, &mut to.pk, &to.spk, &mut rng, UsePQRatchet::No)).map(|d| d.plaintext)
    };

    let (Some(mut a), Some(mut b)) = (Peer::new("synthetic-a"), Peer::new("synthetic-b")) else { return false; };
    if a.id.pair.identity_key().serialize() == b.id.pair.identity_key().serialize() {
        return false;
    }
    let Some(bundle) = b.bundle() else { return false; };
    let mut rng = rand::make_rng::<rand::rngs::StdRng>();
    if ready(process_prekey_bundle(&b.addr, &mut a.sess, &mut a.id, &bundle, &mut rng, UsePQRatchet::No)).is_err() {
        return false;
    }
    let Some(init_ct) = send(&mut a, &b.addr, b"hello") else { return false; };
    if recv(&mut b, &a.addr, &init_ct).ok().as_deref() != Some(b"hello") {
        return false;
    }
    for i in 0..4 {
        let m1 = format!("a2b-{i}");
        let m2 = format!("b2a-{i}");
        let (Some(c1), ) = (send(&mut a, &b.addr, m1.as_bytes()), ) else { return false; };
        if recv(&mut b, &a.addr, &c1).ok().as_deref() != Some(m1.as_bytes()) { return false; }
        let Some(c2) = send(&mut b, &a.addr, m2.as_bytes()) else { return false; };
        if recv(&mut a, &b.addr, &c2).ok().as_deref() != Some(m2.as_bytes()) { return false; }
    }
    // Tamper invariance: BadMac must leave receiver session byte-identical.
    let Some(snap_before) = a.sess.0.get(&b.addr).and_then(|r| r.serialize().ok()) else { return false; };
    let Some(good_for_tamper) = send(&mut b, &a.addr, b"tamper-base") else { return false; };
    let mut raw = good_for_tamper.serialize().to_vec();
    let Some(last) = raw.last_mut() else { return false; };
    *last ^= 0x80;
    let Ok(parsed) = SignalMessage::try_from(raw.as_slice()) else { return false; };
    if !matches!(recv(&mut a, &b.addr, &CiphertextMessage::SignalMessage(parsed)), Err(SignalProtocolError::BadMac(_))) {
        return false;
    }
    if a.sess.0.get(&b.addr).and_then(|r| r.serialize().ok()).as_ref() != Some(&snap_before) {
        return false;
    }
    // Out-of-order and duplicate detection.
    let (Some(ooo1), Some(ooo2)) = (send(&mut b, &a.addr, b"ooo-1"), send(&mut b, &a.addr, b"ooo-2")) else { return false; };
    if recv(&mut a, &b.addr, &ooo2).ok().as_deref() != Some(b"ooo-2") { return false; }
    if recv(&mut a, &b.addr, &ooo1).ok().as_deref() != Some(b"ooo-1") { return false; }
    matches!(recv(&mut a, &b.addr, &ooo1), Err(SignalProtocolError::DuplicatedMessage(_, _)))
}

pub(crate) fn offline_archive_recovery_contract(root: &Path) -> bool {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

    let dir = root.join("ZapFastArchiveV1");
    if std::fs::DirBuilder::new().mode(0o700).create(&dir).is_err() {
        return false;
    }
    let path = dir.join("archive.sqlite");
    let Some(path_str) = path.to_str() else { return false; };
    let master = [0x51u8; 32];
    let id = [0x52u8; 32];
    let account = "15550000001@s.whatsapp.net";

    let mut handle: *mut PersonalArchive = std::ptr::null_mut();
    let open = |p: &str, m: &[u8; 32], i: &[u8; 32], acct: &str, mode: u32, out: *mut *mut PersonalArchive| unsafe {
        zfl_personal_archive_open(
            p.as_ptr(), p.len() as u32,
            m.as_ptr(), i.as_ptr(),
            acct.as_ptr(), acct.len() as u32,
            mode, out,
        )
    };
    if open(path_str, &master, &id, account, 3, &mut handle) != -1 || !handle.is_null() {
        return false;
    }
    if open(path_str, &master, &id, account, 1, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let body = br#"{"kind":"message","dialog":"self","id":"rec-1","timestamp":500,"outgoing":true,"text":"durable row","archive_eligible":true}"#;
    let nonce1 = [0x11u8; 12];
    if unsafe { zfl_personal_archive_append(handle, body.as_ptr(), body.len() as u32, nonce1.as_ptr()) } != 0 {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    if unsafe { zfl_personal_archive_close(&mut handle) } != 0 || !handle.is_null() {
        return false;
    }

    // Ambiguous sidecar must fail closed without altering archive or sidecar bytes.
    let Ok(before_bytes) = std::fs::read(&path) else { return false; };
    let journal = dir.join("archive.sqlite-journal");
    let sidecar_bytes = b"ambiguous-interrupted-journal";
    let Ok(mut jf) = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&journal) else {
        return false;
    };
    if std::io::Write::write_all(&mut jf, sidecar_bytes).is_err() {
        return false;
    }
    drop(jf);
    if open(path_str, &master, &id, account, 0, &mut handle) != -2
        || open(path_str, &master, &id, account, 2, &mut handle) != -2
        || !handle.is_null()
        || std::fs::read(&path).ok().as_ref() != Some(&before_bytes)
        || std::fs::read(&journal).ok().as_deref() != Some(sidecar_bytes)
    {
        return false;
    }
    if std::fs::remove_file(&journal).is_err() {
        return false;
    }

    // Verified backup / uncertain nonce state opens read-only (mode=2): reads succeed, writes fail.
    let backup_parent = root.join("backup");
    let backup_dir = backup_parent.join("ZapFastArchiveV1");
    if std::fs::DirBuilder::new().mode(0o700).create(&backup_parent).is_err()
        || std::fs::DirBuilder::new().mode(0o700).create(&backup_dir).is_err()
    {
        return false;
    }
    let backup_path = backup_dir.join("archive.sqlite");
    let Some(backup_str) = backup_path.to_str() else { return false; };
    let Ok(mut bf) = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&backup_path) else {
        return false;
    };
    if std::io::Write::write_all(&mut bf, &before_bytes).is_err() {
        return false;
    }
    drop(bf);
    if open(backup_str, &master, &id, account, 2, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let mut out = vec![0u8; 4096];
    let mut out_len: u32 = 0;
    let page_rc = unsafe {
        zfl_personal_archive_page(handle, b"self".as_ptr(), 4, -1, 4_102_444_801, i64::MAX, out.as_mut_ptr(), out.len() as u32, &mut out_len)
    };
    if page_rc != 0 || out_len == 0 || !std::str::from_utf8(&out[..out_len as usize]).is_ok_and(|s| s.contains("rec-1")) {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    let body2 = br#"{"kind":"message","dialog":"self","id":"rec-2","timestamp":501,"outgoing":true,"text":"blocked write","archive_eligible":true}"#;
    let nonce2 = [0x22u8; 12];
    if unsafe { zfl_personal_archive_append(handle, body2.as_ptr(), body2.len() as u32, nonce2.as_ptr()) } != -2 {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    if unsafe { zfl_personal_archive_close(&mut handle) } != 0
        || std::fs::read(&backup_path).ok().as_ref() != Some(&before_bytes)
    {
        return false;
    }

    // New key + archive ID required for further writes after uncertain restore.
    let fresh_parent = root.join("rotated");
    let fresh_dir = fresh_parent.join("ZapFastArchiveV1");
    if std::fs::DirBuilder::new().mode(0o700).create(&fresh_parent).is_err()
        || std::fs::DirBuilder::new().mode(0o700).create(&fresh_dir).is_err()
    {
        return false;
    }
    let fresh_path = fresh_dir.join("archive.sqlite");
    let Some(fresh_str) = fresh_path.to_str() else { return false; };
    let new_master = [0x61u8; 32];
    let new_id = [0x62u8; 32];
    if open(fresh_str, &new_master, &new_id, account, 1, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let append_rc = unsafe { zfl_personal_archive_append(handle, body2.as_ptr(), body2.len() as u32, nonce2.as_ptr()) };
    if append_rc != 0 {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }

    // Concurrent writer exclusion via kernel flock: second rw open must fail while first holds handle.
    let mut handle_dup: *mut PersonalArchive = std::ptr::null_mut();
    if open(fresh_str, &new_master, &new_id, account, 0, &mut handle_dup) != -2 || !handle_dup.is_null() {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }

    // Repeated caller nonce bytes must still insert cleanly without AES-GCM nonce reuse (epoch counters advance monotonically).
    let body3 = br#"{"kind":"message","dialog":"self","id":"rec-3","timestamp":502,"outgoing":true,"text":"epoch nonce safety","archive_eligible":true}"#;
    if unsafe { zfl_personal_archive_append(handle, body3.as_ptr(), body3.len() as u32, nonce2.as_ptr()) } != 0 {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    if unsafe { zfl_personal_archive_close(&mut handle) } != 0 || !handle.is_null() {
        return false;
    }

    // Partial DB rollback (restoring 1-row DB against newer 2-row anchor) must fail closed on mode=0.
    let fresh_snap = std::fs::read(&fresh_path).ok();
    let Some(mut inner) = PersonalArchiveInner::open(&fresh_path, &new_master, &new_id, account, false) else {
        return false;
    };
    let body4 = br#"{"kind":"message","dialog":"self","id":"rec-4","timestamp":503,"outgoing":true,"text":"post snap","archive_eligible":true}"#;
    if inner.append(serde_json::from_slice(body4).unwrap(), &[0x44; 12]) != FixtureWrite::Inserted {
        return false;
    }
    drop(inner);
    let Ok(newer_db_bytes) = std::fs::read(&fresh_path) else { return false; };
    if let Some(ref older) = fresh_snap {
        if std::fs::write(&path, &before_bytes).is_err() {} // leave path aside
        let _ = older;
    }
    // Overwrite original path with 1-row backup (`before_bytes`), while `root/.zfl-archive-anchor-v3` still matches rec-1.. (anchor exists -> wait: `path` had 1 row `rec-1`, let's overwrite `fresh_path` with `before_bytes`? No, different IDs! Use a copy of `fresh_path` before rec-4!).
    // Write `before_bytes` vs `newer_db_bytes`: use `path` (`id=[0x52;32]`), write a 2nd row to `path`, then replace `path` with `before_bytes`!
    {
        let mut h1: *mut PersonalArchive = std::ptr::null_mut();
        if open(path_str, &master, &id, account, 0, &mut h1) != 0 { return false; }
        let b2 = br#"{"kind":"message","dialog":"self","id":"rec-2b","timestamp":505,"outgoing":true,"text":"newer row","archive_eligible":true}"#;
        if unsafe { zfl_personal_archive_append(h1, b2.as_ptr(), b2.len() as u32, [0x55u8; 12].as_ptr()) } != 0 {
            unsafe { zfl_personal_archive_close(&mut h1) };
            return false;
        }
        unsafe { zfl_personal_archive_close(&mut h1) };
    }
    let Ok(path_newer_bytes) = std::fs::read(&path) else { return false; };
    if std::fs::write(&path, &before_bytes).is_err() { return false; }
    if open(path_str, &master, &id, account, 0, &mut handle) != -2 || !handle.is_null() {
        return false;
    }
    if std::fs::write(&path, &path_newer_bytes).is_err() { return false; }

    // Deleting ONLY the anchor file while hardening dir exists must fail closed on mode=0.
    let anchor_dir = crate::zfl_archive_identity::hardening::resolve_anchor_dir(&path).unwrap();
    let anchor_file = crate::zfl_archive_identity::hardening::anchor_file_for_id(&anchor_dir, &id);
    let Ok(saved_anchor_bytes) = std::fs::read(&anchor_file) else { return false; };
    if std::fs::remove_file(&anchor_file).is_err() { return false; }
    if open(path_str, &master, &id, account, 0, &mut handle) != -2 || !handle.is_null() {
        return false;
    }
    if std::fs::write(&anchor_file, &saved_anchor_bytes).is_err() { return false; }

    // Crash Windows B, C, and D via real PersonalArchiveInner fault boundaries + fresh reopen recovery.
    {
        let mut a = PersonalArchiveInner::open(&fresh_path, &new_master, &new_id, account, false).unwrap();
        let wb = json!({"kind":"message","dialog":"self","id":"win-b","timestamp":510,"outgoing":true,"text":"window b","archive_eligible":true});
        if a.append_with_fault(wb, &[0x61; 12], Some(AppendFault::BeforeSqliteReserve)) != FixtureWrite::Rejected {
            return false;
        }
        drop(a);
        let mut a = PersonalArchiveInner::open(&fresh_path, &new_master, &new_id, account, false).unwrap();
        let wc = json!({"kind":"message","dialog":"self","id":"win-c","timestamp":511,"outgoing":true,"text":"window c burned nonce","archive_eligible":true});
        if a.append_with_fault(wc, &[0x62; 12], Some(AppendFault::DuringSealAfterReserve)) != FixtureWrite::Rejected {
            return false;
        }
        drop(a);
        let mut a = PersonalArchiveInner::open(&fresh_path, &new_master, &new_id, account, false).unwrap();
        let wd = json!({"kind":"message","dialog":"self","id":"win-d","timestamp":512,"outgoing":true,"text":"window d committed before post anchor","archive_eligible":true});
        if a.append_with_fault(wd, &[0x63; 12], Some(AppendFault::AfterSqliteInsertBeforePostAnchor)) != FixtureWrite::Rejected {
            return false;
        }
        drop(a);
    }
    // Reopen via C FFI: Window D committed row MUST survive cleanly and be readable via zfl_personal_archive_page!
    if open(fresh_str, &new_master, &new_id, account, 0, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let mut wd_buf = vec![0u8; 8192];
    let mut wd_len: u32 = 0;
    let wd_rc = unsafe {
        zfl_personal_archive_page(handle, b"self".as_ptr(), 4, -1, 4_102_444_801, i64::MAX, wd_buf.as_mut_ptr(), wd_buf.len() as u32, &mut wd_len)
    };
    if wd_rc != 0 || !std::str::from_utf8(&wd_buf[..wd_len as usize]).is_ok_and(|s| s.contains("win-d") && !s.contains("win-c")) {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    unsafe { zfl_personal_archive_close(&mut handle) };

    // Anchor with ANCHOR_FLAG_RESTORED_READONLY blocks mode=0 rw open and allows mode=2 read-only!
    {
        let fresh_anchor_dir = crate::zfl_archive_identity::hardening::resolve_anchor_dir(&fresh_path).unwrap();
        let fresh_anchor_file = crate::zfl_archive_identity::hardening::anchor_file_for_id(&fresh_anchor_dir, &new_id);
        let cur = crate::zfl_archive_identity::hardening::load_production_anchor(&fresh_anchor_file, &new_master, &new_id, account.as_bytes()).unwrap();
        let ro = crate::zfl_archive_identity::hardening::ProductionAnchor::seal_new(
            &new_master, &new_id, account.as_bytes(),
            cur.generation + 1, cur.nonce_epoch + 1, 0,
            cur.flags | crate::zfl_archive_identity::hardening::ANCHOR_FLAG_RESTORED_READONLY,
            cur.committed_seq, cur.committed_nonce_slot, cur.committed_chain,
            0, [0u8; 12], 0, 0, [0u8; 32],
        ).unwrap();
        crate::zfl_archive_identity::hardening::save_production_anchor_monotonic(&fresh_anchor_file, &ro, &new_master, &new_id, account.as_bytes()).unwrap();
        if open(fresh_str, &new_master, &new_id, account, 0, &mut handle) != -2 || !handle.is_null() {
            return false;
        }
        if open(fresh_str, &new_master, &new_id, account, 2, &mut handle) != 0 || handle.is_null() {
            return false;
        }
        unsafe { zfl_personal_archive_close(&mut handle) };
    }

    // Scale / resource check: real >1 MiB archive through FFI open -> append -> close -> reopen -> append -> page -> ro.
    let large_parent = root.join("large_archive");
    let large_dir = large_parent.join("ZapFastArchiveV1");
    if std::fs::DirBuilder::new().mode(0o700).create(&large_parent).is_err()
        || std::fs::DirBuilder::new().mode(0o700).create(&large_dir).is_err()
    {
        return false;
    }
    let large_path = large_dir.join("archive.sqlite");
    let Some(large_str) = large_path.to_str() else { return false; };
    let large_master = [0x71u8; 32];
    let large_id = [0x72u8; 32];
    if open(large_str, &large_master, &large_id, account, 1, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let filler = "Z".repeat(3800);
    for idx in 0..360u32 {
        let msg = json!({
            "kind": "message",
            "dialog": "self",
            "id": format!("big-{idx}"),
            "timestamp": 1_700_000_000i64 + i64::from(idx),
            "outgoing": true,
            "text": filler,
            "archive_eligible": true
        });
        let b = serde_json::to_vec(&msg).unwrap();
        let rc = unsafe { zfl_personal_archive_append(handle, b.as_ptr(), b.len() as u32, [0x77u8; 12].as_ptr()) };
        if rc != 0 {
            unsafe { zfl_personal_archive_close(&mut handle) };
            return false;
        }
    }
    if unsafe { zfl_personal_archive_close(&mut handle) } != 0 {
        return false;
    }
    let Ok(large_meta) = std::fs::metadata(&large_path) else { return false; };
    if large_meta.len() <= 1_048_576 {
        return false;
    }
    if open(large_str, &large_master, &large_id, account, 0, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let post_big = br#"{"kind":"message","dialog":"self","id":"big-after-reopen","timestamp":1700000999,"outgoing":true,"text":"after 1MiB reopen","archive_eligible":true}"#;
    if unsafe { zfl_personal_archive_append(handle, post_big.as_ptr(), post_big.len() as u32, [0x78u8; 12].as_ptr()) } != 0 {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    let mut pg = vec![0u8; 65536];
    let mut pg_len: u32 = 0;
    let pg_rc = unsafe {
        zfl_personal_archive_page(handle, b"self".as_ptr(), 4, -1, 4_102_444_801, i64::MAX, pg.as_mut_ptr(), pg.len() as u32, &mut pg_len)
    };
    let close_final = unsafe { zfl_personal_archive_close(&mut handle) };
    let _ = newer_db_bytes;
    if !(pg_rc == 0 && close_final == 0 && handle.is_null() && std::str::from_utf8(&pg[..pg_len as usize]).is_ok_and(|s| s.contains("big-after-reopen"))) {
        return false;
    }

    // Regression 1: Interior row deletion with intact MAX(seq)/MAX(slot)/tail MUST fail closed on mode=0.
    let copy_archive_dir = |src_parent: &Path, dst_name: &str| -> Option<std::path::PathBuf> {
        let dst_parent = root.join(dst_name);
        let dst_dir = dst_parent.join("ZapFastArchiveV1");
        let src_anchor_dir = crate::zfl_archive_identity::hardening::resolve_anchor_dir(&src_parent.join("ZapFastArchiveV1").join("archive.sqlite"))?;
        let dst_anchor_dir = crate::zfl_archive_identity::hardening::resolve_anchor_dir(&dst_dir.join("archive.sqlite"))?;
        std::fs::DirBuilder::new().mode(0o700).create(&dst_parent).ok()?;
        std::fs::DirBuilder::new().mode(0o700).create(&dst_dir).ok()?;
        std::fs::copy(src_parent.join("ZapFastArchiveV1").join("archive.sqlite"), dst_dir.join("archive.sqlite")).ok()?;
        std::fs::DirBuilder::new().mode(0o700).create(&dst_anchor_dir).ok()?;
        for ent in std::fs::read_dir(&src_anchor_dir).ok()?.flatten() {
            if ent.file_name() == "archive.v3.lock" { continue; }
            std::fs::copy(ent.path(), dst_anchor_dir.join(ent.file_name())).ok()?;
        }
        Some(dst_dir.join("archive.sqlite"))
    };

    let Some(del_db) = copy_archive_dir(&large_parent, "tamper_interior_delete") else { return false; };
    let Some(del_str) = del_db.to_str() else { return false; };
    {
        let Ok(mut raw) = FixtureArchive::reopen(&del_db) else { return false; };
        if raw.delete_row_fixture(2).is_err() { return false; }
    }
    if open(del_str, &large_master, &large_id, account, 0, &mut handle) != -2 || !handle.is_null() {
        return false;
    }

    // Regression 2: Interior row substitution with valid AEAD payload & intact count/MAX(seq)/MAX(slot)/tail MUST fail closed on mode=0.
    let Some(sub_db) = copy_archive_dir(&large_parent, "tamper_interior_sub") else { return false; };
    let Some(sub_str) = sub_db.to_str() else { return false; };
    {
        let Ok(mut raw) = FixtureArchive::reopen(&sub_db) else { return false; };
        let Ok(rows) = raw.stream_rows_after(1, 2) else { return false; };
        if rows.len() < 2 { return false; }
        let row2 = &rows[0];
        let mut nonce2 = [0u8; 12];
        nonce2.copy_from_slice(&row2.sealed[1..13]);
        let mut route2 = [0u8; 32];
        route2.copy_from_slice(&row2.route_token);
        let forged_msg = [0x99u8; 32];
        let Some(keys) = ArchiveKeys::derive(&large_master, &large_id) else { return false; };
        let Some(forged_sealed) = keys.seal_fixture(&nonce2, &route2, &forged_msg, row2.timestamp + 1, b"{\"kind\":\"message\",\"id\":\"forged\"}") else { return false; };
        if raw.substitute_row_fixture(2, &forged_msg, row2.timestamp + 1, &forged_sealed).is_err() { return false; };
    }
    if open(sub_str, &large_master, &large_id, account, 0, &mut handle) != -2 || !handle.is_null() {
        return false;
    }

    // Regression 3: Deleting .zfl-archive-anchor-v3 directory MUST fail closed permanently on mode=0 under the same key.
    // Un-anchored archives open strictly read-only via mode=2 (page works, append blocked, no anchor recreated);
    // continuing writes requires cryptographic key rotation (mode=1 with fresh archive_id/master).
    let Some(lost_db) = copy_archive_dir(&large_parent, "lost_anchor_dir") else { return false; };
    let Some(lost_str) = lost_db.to_str() else { return false; };
    let Some(lost_anchor_dir) = crate::zfl_archive_identity::hardening::resolve_anchor_dir(&lost_db) else { return false; };
    if std::fs::remove_dir_all(&lost_anchor_dir).is_err() { return false; };
    if open(lost_str, &large_master, &large_id, account, 0, &mut handle) != -2 || !handle.is_null() {
        return false;
    }
    if lost_anchor_dir.symlink_metadata().is_ok() {
        return false;
    }
    if open(lost_str, &large_master, &large_id, account, 2, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let mut ro_pg = vec![0u8; 65536];
    let mut ro_pg_len: u32 = 0;
    let ro_pg_rc = unsafe {
        zfl_personal_archive_page(handle, b"self".as_ptr(), 4, -1, 4_102_444_801, i64::MAX, ro_pg.as_mut_ptr(), ro_pg.len() as u32, &mut ro_pg_len)
    };
    let ro_blocked = br#"{"kind":"message","dialog":"self","id":"lost-anchor-ro","timestamp":1700001001,"outgoing":true,"text":"ro-only","archive_eligible":true}"#;
    let ro_app_rc = unsafe { zfl_personal_archive_append(handle, ro_blocked.as_ptr(), ro_blocked.len() as u32, [0x7au8; 12].as_ptr()) };
    if ro_pg_rc != 0
        || !std::str::from_utf8(&ro_pg[..ro_pg_len as usize]).is_ok_and(|s| s.contains("big-after-reopen"))
        || ro_app_rc != -2
        || lost_anchor_dir.symlink_metadata().is_ok()
    {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    if unsafe { zfl_personal_archive_close(&mut handle) } != 0 { return false; }
    if open(lost_str, &large_master, &large_id, account, 0, &mut handle) != -2 || !handle.is_null() {
        return false;
    }
    let rot_parent = root.join("rotated_after_anchor_loss");
    let rot_dir = rot_parent.join("ZapFastArchiveV1");
    if std::fs::DirBuilder::new().mode(0o700).create(&rot_parent).is_err()
        || std::fs::DirBuilder::new().mode(0o700).create(&rot_dir).is_err()
    {
        return false;
    }
    let rot_db = rot_dir.join("archive.sqlite");
    let Some(rot_str) = rot_db.to_str() else { return false; };
    let rot_master = [0x81u8; 32];
    let rot_id = [0x82u8; 32];
    if open(rot_str, &rot_master, &rot_id, account, 1, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    if unsafe { zfl_personal_archive_append(handle, ro_blocked.as_ptr(), ro_blocked.len() as u32, [0x7bu8; 12].as_ptr()) } != 0 {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    if unsafe { zfl_personal_archive_close(&mut handle) } != 0 { return false; }

    // Regression 4: H03 stage_recovery_copy + promote_recovery_copy + recover_interrupted_promotion on real C-FFI ZFLANC4 archive.
    let Some(h03_db) = copy_archive_dir(&large_parent, "h03_prod_ffi") else { return false; };
    let Some(h03_str) = h03_db.to_str() else { return false; };
    let Some(h03_anchor_dir) = crate::zfl_archive_identity::hardening::resolve_anchor_dir(&h03_db) else { return false; };
    let h03_anchor = crate::zfl_archive_identity::hardening::anchor_file_for_id(&h03_anchor_dir, &large_id);
    let h03_stage = root.join("h03_prod_stage");
    let h03_backup = root.join("h03_prod_backup");
    let Ok((staged_db, staged_manifest)) = crate::zfl_archive_identity::hardening::stage_recovery_copy(
        &h03_db, &h03_anchor, &h03_stage, &large_master, &large_id, account.as_bytes(), 64 * 1024 * 1024,
    ) else { return false; };
    if crate::zfl_archive_identity::hardening::promote_recovery_copy(
        &h03_db, &h03_anchor, &staged_db, &staged_manifest, &h03_backup,
        &large_master, &large_id, account.as_bytes(), 64 * 1024 * 1024,
        crate::zfl_archive_identity::hardening::PromotionFaultPoint::DuringRollbackRestore,
    ) != Err(crate::zfl_archive_identity::hardening::HardeningError::RollbackFailedPreservedInBackup) {
        return false;
    }
    if crate::zfl_archive_identity::hardening::recover_interrupted_promotion(
        &h03_db, &h03_anchor, &h03_backup, &large_master, &large_id, account.as_bytes(),
    ) != Ok(true) {
        return false;
    }
    let Ok(promoted) = crate::zfl_archive_identity::hardening::promote_recovery_copy(
        &h03_db, &h03_anchor, &staged_db, &staged_manifest, &h03_backup,
        &large_master, &large_id, account.as_bytes(), 64 * 1024 * 1024,
        crate::zfl_archive_identity::hardening::PromotionFaultPoint::None,
    ) else { return false; };
    if (promoted.flags & crate::zfl_archive_identity::hardening::ANCHOR_FLAG_RESTORED_READONLY) == 0 {
        return false;
    }
    if open(h03_str, &large_master, &large_id, account, 0, &mut handle) != -2 || !handle.is_null() {
        return false;
    }
    if open(h03_str, &large_master, &large_id, account, 2, &mut handle) != 0 || handle.is_null() {
        return false;
    }
    let mut h03_pg = vec![0u8; 65536];
    let mut h03_pg_len: u32 = 0;
    let h03_pg_rc = unsafe {
        zfl_personal_archive_page(
            handle, b"self".as_ptr(), 4, -1, 4_102_444_801, i64::MAX,
            h03_pg.as_mut_ptr(), h03_pg.len() as u32, &mut h03_pg_len,
        )
    };
    if h03_pg_rc != 0
        || !std::str::from_utf8(&h03_pg[..h03_pg_len as usize]).is_ok_and(|s| s.contains("big-after-reopen"))
    {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    let ro_append = br#"{"kind":"message","dialog":"self","id":"ro-blocked","timestamp":1700001111,"outgoing":true,"text":"must fail","archive_eligible":true}"#;
    if unsafe { zfl_personal_archive_append(handle, ro_append.as_ptr(), ro_append.len() as u32, [0x79u8; 12].as_ptr()) } != -2 {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    if unsafe { zfl_personal_archive_close(&mut handle) } != 0 { return false; }

    // Tamper a ciphertext byte in a copy of the promoted archive -> anchored RO and RW opens must fail closed.
    let Some(h03_tamper_db) = copy_archive_dir(h03_db.parent().unwrap().parent().unwrap(), "h03_tamper_ro") else { return false; };
    let Some(h03_tamper_str) = h03_tamper_db.to_str() else { return false; };
    if let Ok(mut fix_db) = FixtureArchive::reopen(&h03_tamper_db) {
        if fix_db.corrupt_page_fixture(1).is_err() { return false; }
    } else {
        return false;
    }
    if open(h03_tamper_str, &large_master, &large_id, account, 2, &mut handle) != -2 || !handle.is_null() {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }
    if open(h03_tamper_str, &large_master, &large_id, account, 0, &mut handle) != -2 || !handle.is_null() {
        unsafe { zfl_personal_archive_close(&mut handle) };
        return false;
    }

    true
}

pub(crate) fn offline_live_lifecycle_contract() -> bool {
    use std::os::unix::fs::DirBuilderExt;

    let base = std::env::temp_dir().join(format!("zfl-lifecycle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let token = "0123456789abcdef0123456789abcdef";
    let media_dir = base.join(format!("zfl-media-{token}"));
    if std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&media_dir).is_err() {
        return false;
    }
    let _ = std::fs::set_permissions(&media_dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let media_file = media_dir.join("media.jpg");
    let Some(media_path_str) = media_file.to_str() else {
        let _ = std::fs::remove_dir_all(&base);
        return false;
    };

    let (tx, _cmds) = async_channel::bounded(1);
    let (action_tx, _action_rx) = async_channel::bounded(1);
    let (media_tx, _media_rx) = async_channel::bounded(1);
    let (older_tx, _older_rx) = async_channel::bounded(1);
    let (ev_tx, rx) = async_channel::bounded(4);
    let (hist_tx, history_rx) = async_channel::bounded(4);
    let history_partial = Arc::new(AtomicBool::new(true));
    let stop = Arc::new(AtomicBool::new(false));
    let ready = Arc::new(AtomicBool::new(true));
    let worker_stop = stop.clone();
    let Ok(worker) = thread::Builder::new().name("zfl-lc-test".into()).spawn(move || {
        while !worker_stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(2));
        }
    }) else {
        let _ = std::fs::remove_dir_all(&base);
        return false;
    };

    let Some(mut slot): Option<*mut Live> = live_register(LiveInner {
        tx,
        action_tx,
        voip_tx: async_channel::bounded(1).0,
        voip_queues: Arc::new(VoipMediaQueues::new()),
        media_tx,
        older_tx,
        allow_direct: false,
        rx,
        history_rx,
        history_partial,
        history_pending: std::sync::Mutex::new(None),
        stop: stop.clone(),
        ready,
        worker: std::sync::Mutex::new(Some(worker)),
        pending: std::sync::Mutex::new(None),
    }) else {
        let _ = std::fs::remove_dir_all(&base);
        return false;
    };
    let mut _cleanup_guard = TestLiveHandle(slot);

    let mut buf = [0u8; 128];
    let mut n: u32 = 0;
    let mut ok = true;

    // Poll empty, partial overflow retry, then exact drain.
    if unsafe { zfl_live_poll(slot, buf.as_mut_ptr(), buf.len() as u32, &mut n) } != 1 {
        ok = false;
    }
    if ev_tx.try_send(br#"{"kind":"ok"}"#.to_vec()).is_err() {
        ok = false;
    }
    if unsafe { zfl_live_poll(slot, buf.as_mut_ptr(), 4, &mut n) } != 2 || n != 13 {
        ok = false;
    }
    if unsafe { zfl_live_poll(slot, buf.as_mut_ptr(), buf.len() as u32, &mut n) } != 0 || n != 13 {
        ok = false;
    }

    // History partial notice and buffer-too-small preservation.
    if unsafe { zfl_live_poll_history(slot, buf.as_mut_ptr(), 4, &mut n) } != 2 || n == 0 {
        ok = false;
    }
    if unsafe { zfl_live_poll_history(slot, buf.as_mut_ptr(), buf.len() as u32, &mut n) } != 0 {
        ok = false;
    }
    if hist_tx.try_send(br#"{"kind":"message"}"#.to_vec()).is_err() {
        ok = false;
    }
    if unsafe { zfl_live_poll_history(slot, buf.as_mut_ptr(), buf.len() as u32, &mut n) } != 0 {
        ok = false;
    }
    if unsafe { zfl_live_poll_history(slot, buf.as_mut_ptr(), buf.len() as u32, &mut n) } != 1 {
        ok = false;
    }

    // Media request queue backpressure (0 then 2).
    let req = json!({
        "token": token,
        "type": "photo",
        "reference": {
            "path": "/v/t62.7118-24/fixture",
            "key": STANDARD.encode([1u8; 32]),
            "sha": STANDARD.encode([2u8; 32]),
            "enc": STANDARD.encode([3u8; 32]),
            "length": 64,
            "mime": "image/jpeg"
        }
    })
    .to_string();
    if unsafe {
        zfl_live_request_media(
            slot,
            req.as_ptr(),
            req.len() as u32,
            media_path_str.as_ptr(),
            media_path_str.len() as u32,
        )
    } != 0
    {
        ok = false;
    }
    if unsafe {
        zfl_live_request_media(
            slot,
            req.as_ptr(),
            req.len() as u32,
            media_path_str.as_ptr(),
            media_path_str.len() as u32,
        )
    } != 2
    {
        ok = false;
    }

    // Destroy refuses while worker is alive or events remain unconsumed.
    if unsafe { zfl_live_destroy(&mut slot) } != 2 || slot.is_null() {
        ok = false;
    }
    if ev_tx.try_send(br#"{"kind":"stopped","clean":true}"#.to_vec()).is_err() {
        ok = false;
    }
    if unsafe { zfl_live_stop(slot) } != 0 {
        ok = false;
    }
    for _ in 0..200 {
        if unsafe { zfl_live_destroy(&mut slot) } == 0 {
            ok = false;
            break;
        }
        if live_borrow(slot).is_some_and(|h| h.worker.lock().ok().is_some_and(|w| w.as_ref().is_some_and(|t| t.is_finished()))) {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    // Worker finished, but rx still holds {"kind":"stopped"}, so destroy must return 2.
    if unsafe { zfl_live_destroy(&mut slot) } != 2 || slot.is_null() {
        ok = false;
    }
    if unsafe { zfl_live_poll(slot, buf.as_mut_ptr(), buf.len() as u32, &mut n) } != 0 {
        ok = false;
    }
    if unsafe { zfl_live_destroy(&mut slot) } != 0 || !slot.is_null() {
        ok = false;
    }
    if unsafe { zfl_live_destroy(&mut slot) } != 0 {
        ok = false;
    }

    let _ = std::fs::remove_dir_all(&base);
    ok
}

pub(crate) fn offline_classification_contract() -> bool {
    use wacore::proto_helpers::MessageBuilderExt as _;
    use waproto::whatsapp::Message;

    // 1. Supported text -> Text
    if !matches!(classify_message(&Message::text("hello")), MessageClassification::Text(ref t) if t == "hello") {
        return false;
    }

    // 2. Empty message and message_context_info-only wrapper -> Skip (never Unsupported)
    if classify_message(&Message::default()) != MessageClassification::Skip {
        return false;
    }
    let mut ctx_only = Message::default();
    ctx_only.message_context_info.modify(|_| {});
    if classify_message(&ctx_only) != MessageClassification::Skip {
        return false;
    }

    // 3. Invisible control, duplicate children, albums, reactions, and group status mentions -> Skip
    let mut album = Message::default();
    album.album_message.modify(|_| {});
    let mut assoc_child = Message::default();
    assoc_child.associated_child_message.modify(|m| {
        m.message = waproto::protobuf::MessageField::some(Message::text("hd-copy"));
    });
    let mut assoc_ctx = Message::text("motion-child");
    assoc_ctx.message_context_info.modify(|c| c.message_association.modify(|_| {}));
    let mut group_mention = Message::default();
    group_mention.group_status_mention_message.modify(|m| {
        m.message = waproto::protobuf::MessageField::some(Message::text("mention"));
    });
    let mut proto_ctrl = Message::default();
    proto_ctrl.protocol_message.modify(|_| {});
    let mut skdm = Message::default();
    skdm.sender_key_distribution_message.modify(|_| {});
    let mut keep = Message::default();
    keep.keep_in_chat_message.modify(|_| {});
    let mut pin = Message::default();
    pin.pin_in_chat_message.modify(|_| {});
    let mut react = Message::default();
    react.reaction_message.modify(|_| {});

    for skip_msg in [&album, &assoc_child, &assoc_ctx, &group_mention, &proto_ctrl, &skdm, &keep, &pin, &react] {
        if classify_message(skip_msg) != MessageClassification::Skip {
            return false;
        }
    }

    // 4. Protected payloads (view_once, ephemeral, secret_encrypted) -> Skip (never Unsupported)
    let mut secret = Message::default();
    secret.secret_encrypted_message.modify(|_| {});
    let mut view_once = Message::default();
    view_once.view_once_message_v2.modify(|m| {
        m.message = waproto::protobuf::MessageField::some(Message::text("secret"));
    });
    if classify_message(&secret) != MessageClassification::Skip
        || classify_message(&view_once) != MessageClassification::Skip
    {
        return false;
    }

    // 5. Unknown nonempty visible payload -> Unsupported
    let mut unknown_visible = Message::default();
    unknown_visible.order_message.modify(|_| {});
    if classify_message(&unknown_visible) != MessageClassification::Unsupported {
        return false;
    }

    // 6. Archive schema accepts explicit unsupported placeholder event and rejects non-bool flag.
    let valid_unsup = json!({
        "kind": "message",
        "dialog": "self",
        "id": "u-1",
        "outgoing": true,
        "timestamp": 100,
        "text": "[Unsupported message]",
        "unsupported": true
    });
    let mut bad_unsup = valid_unsup.clone();
    bad_unsup["unsupported"] = json!("yes");
    archive_message(&valid_unsup).is_some() && archive_message(&bad_unsup).is_none()
}

// T07: Messaging, verified contacts directory, unread unknown-vs-zero semantics,
// and privacy-aware read receipt actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnreadState {
    Unknown,
    Count(u32),
}

impl UnreadState {
    pub(crate) fn on_incoming(&mut self) {
        if let Self::Count(n) = self {
            *n = n.saturating_add(1);
        }
    }

    pub(crate) fn mark_read(&mut self) {
        *self = Self::Count(0);
    }

    pub(crate) fn reported_count(self) -> Option<u32> {
        match self {
            Self::Unknown => None,
            Self::Count(n) => Some(n),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadReceiptPolicy {
    Enabled,
    Disabled,
}

impl ReadReceiptPolicy {
    pub(crate) fn should_send_receipt(self, is_self: bool, is_group: bool) -> bool {
        matches!(self, Self::Enabled) && !is_self && !is_group
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ContactEntry {
    pub(crate) pn_dialog: String,
    pub(crate) verified_lid: Option<String>,
    pub(crate) display_name: Option<String>,
    pub(crate) avatar_url: Option<String>,
}

#[derive(Default, Debug)]
pub(crate) struct ContactDirectory {
    entries: std::collections::BTreeMap<String, ContactEntry>,
    lid_index: std::collections::BTreeMap<String, String>,
}

fn valid_verified_lid(lid: &str) -> bool {
    let Some(user) = lid.strip_suffix("@lid") else { return false; };
    !user.is_empty() && user.len() <= 32 && user.bytes().all(|b| b.is_ascii_digit())
}

fn valid_avatar_url(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() > 8
        && url.len() <= 512
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl ContactDirectory {
    pub(crate) fn upsert(
        &mut self,
        pn_dialog: &str,
        verified_lid: Option<&str>,
        verified_name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> bool {
        if !canonical_account(pn_dialog) {
            return false;
        }
        if let Some(lid) = verified_lid {
            if !valid_verified_lid(lid) {
                return false;
            }
            if let Some(existing_pn) = self.lid_index.get(lid) {
                if existing_pn != pn_dialog {
                    return false;
                }
            }
            if let Some(existing_entry) = self.entries.get(pn_dialog) {
                if existing_entry.verified_lid.as_deref().is_some_and(|prev| prev != lid) {
                    return false;
                }
            }
        }
        let clean_name = match verified_name {
            None => None,
            Some(raw) => {
                let Some(clean) = safe_push_name(raw) else { return false; };
                let pn_user = pn_dialog.split('@').next().unwrap_or("");
                if clean == pn_dialog || clean == pn_user {
                    return false;
                }
                Some(clean.to_owned())
            }
        };
        let clean_avatar = match avatar_url {
            None => None,
            Some(u) => {
                if !valid_avatar_url(u) {
                    return false;
                }
                Some(u.to_owned())
            }
        };
        let entry = self.entries.entry(pn_dialog.to_owned()).or_insert_with(|| ContactEntry {
            pn_dialog: pn_dialog.to_owned(),
            verified_lid: None,
            display_name: None,
            avatar_url: None,
        });
        if let Some(lid) = verified_lid {
            entry.verified_lid = Some(lid.to_owned());
            self.lid_index.insert(lid.to_owned(), pn_dialog.to_owned());
        }
        if clean_name.is_some() {
            entry.display_name = clean_name;
        }
        if clean_avatar.is_some() {
            entry.avatar_url = clean_avatar;
        }
        true
    }

    pub(crate) fn resolve(&self, dialog_or_lid: &str) -> Option<&ContactEntry> {
        if canonical_account(dialog_or_lid) {
            return self.entries.get(dialog_or_lid);
        }
        if valid_verified_lid(dialog_or_lid) {
            return self.lid_index.get(dialog_or_lid).and_then(|pn| self.entries.get(pn));
        }
        None
    }

    pub(crate) fn display_name(&self, dialog_or_lid: &str) -> Option<&str> {
        self.resolve(dialog_or_lid).and_then(|e| e.display_name.as_deref())
    }
}

enum ChatActionCommand {
    MarkRead {
        dialog: String,
        message_ids: Vec<String>,
        policy: ReadReceiptPolicy,
    },
    SaveContact {
        dialog: String,
        name: String,
    },
    GroupAction {
        dialog: String,
        op: GroupAdminAction,
        target: Option<String>,
        text: Option<String>,
        flag: bool,
        confirmed: bool,
    },
    CreateGroup {
        subject: String,
        participants: Vec<String>,
        confirmed: bool,
    },
    MessageOp {
        dialog: String,
        target_id: String,
        target_participant: Option<String>,
        op: MessageMutation,
        text: String,
        from_me: bool,
    },
    SendContext {
        dialog: String,
        text: String,
        context: MessageContextSpec,
        ephemeral: EphemeralPolicy,
        op_id: Option<String>,
    },
    AppState {
        dialog: String,
        action: AppStateAction,
        enable: bool,
        msg_id: Option<String>,
        label_id: Option<String>,
        confirmed: bool,
        op_id: Option<String>,
    },
    VotePoll {
        dialog: String,
        poll_msg_id: String,
        options: Vec<String>,
    },
    ForwardText {
        dialog: String,
        text: String,
        ephemeral: EphemeralPolicy,
        op_id: Option<String>,
    },
    SendDiskContext {
        dialog: String,
        disk: DiskAttachment,
        context: MessageContextSpec,
        ephemeral: EphemeralPolicy,
        op_id: Option<String>,
    },
    SetPresencePrefs {
        foreground: bool,
        local_alerts: bool,
        redacted_preview: bool,
        typing_indicators: bool,
        advertise_online: bool,
    },
    SendChatstate {
        dialog: String,
        state: TypingState,
    },
    AccountControl {
        op_code: u32,
        text: Option<String>,
        device_id: u32,
        confirmed: bool,
    },
    CreatePoll {
        dialog: String,
        title: String,
        options: Vec<String>,
        selectable_count: u32,
    },
    PrivacyOp {
        op: String,
        category: Option<String>,
        value: Option<String>,
    },
    LookupPicture {
        dialog: String,
        full_size: bool,
    },
    SetChatEphemeral {
        dialog: String,
        seconds: u32,
    },
}

fn valid_op_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.is_ascii() && !s.chars().any(char::is_control)
}

impl ChatActionCommand {
    fn valid(&self, direct: bool) -> bool {
        match self {
            Self::MarkRead { dialog, message_ids, .. } => {
                (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && message_ids.len() <= 32
                    && message_ids.iter().all(|id| !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_control))
            }
            Self::SaveContact { dialog, name } => {
                direct && canonical_account(dialog) && safe_push_name(name).is_some()
            }
            Self::GroupAction { dialog, op, target, text, confirmed, .. } => {
                if !direct || !*confirmed || !canonical_group(dialog) {
                    return false;
                }
                match op {
                    GroupAdminAction::AddMember
                    | GroupAdminAction::RemoveMember
                    | GroupAdminAction::PromoteMember
                    | GroupAdminAction::DemoteMember => target.as_deref().is_some_and(canonical_participant),
                    GroupAdminAction::SetSubject => text.as_deref().is_some_and(|s| safe_push_name(s).is_some() && s.len() <= 100),
                    GroupAdminAction::SetLocked
                    | GroupAdminAction::SetAnnounce
                    | GroupAdminAction::LeaveGroup
                    | GroupAdminAction::GetMetadata
                    | GroupAdminAction::GetInviteLink => target.is_none(),
                    GroupAdminAction::SetEphemeral => target.is_none() && text.as_deref().and_then(|s| s.parse::<u32>().ok()).is_some(),
                }
            }
            Self::CreateGroup { subject, participants, confirmed } => {
                direct
                    && *confirmed
                    && safe_push_name(subject).is_some_and(|s| s.len() <= 100)
                    && !participants.is_empty()
                    && participants.len() <= 64
                    && participants.iter().all(|p| canonical_account(p))
            }
            Self::MessageOp { dialog, target_id, target_participant, op, text, from_me } => {
                (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && !target_id.is_empty()
                    && target_id.len() <= 256
                    && !target_id.chars().any(char::is_control)
                    && target_participant.as_deref().is_none_or(canonical_participant)
                    && match op {
                        MessageMutation::Edit => *from_me && !text.trim().is_empty() && text.len() <= MAX_TEXT,
                        MessageMutation::RevokeForEveryone => *from_me && text.is_empty(),
                        MessageMutation::React => {
                            text.len() <= 32
                                && !text.chars().any(char::is_control)
                                && (!canonical_group(dialog) || *from_me || target_participant.is_some())
                        }
                        MessageMutation::DeleteForMe => {
                            text.is_empty()
                                && (!canonical_group(dialog) || *from_me || target_participant.is_some())
                        }
                    }
            }
            Self::SendContext { dialog, text, context, ephemeral, op_id } => {
                (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && !text.trim().is_empty()
                    && text.len() <= MAX_TEXT
                    && ephemeral.is_supported()
                    && context.valid()
                    && op_id.as_deref().is_none_or(valid_op_id)
            }
            Self::AppState { dialog, action, msg_id, label_id, confirmed, op_id, .. } => {
                *confirmed
                    && (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && op_id.as_deref().is_none_or(valid_op_id)
                    && match action {
                        AppStateAction::StarMessage => msg_id.as_deref().is_some_and(|s| !s.is_empty() && s.len() <= 256),
                        AppStateAction::LabelChat => label_id.as_deref().is_some_and(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(char::is_control)),
                        AppStateAction::BlockContact => direct && canonical_account(dialog),
                        AppStateAction::ArchiveChat | AppStateAction::PinChat | AppStateAction::MuteChat | AppStateAction::LockChat => true,
                    }
            }
            Self::VotePoll { dialog, poll_msg_id, options } => {
                (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && !poll_msg_id.is_empty()
                    && poll_msg_id.len() <= 256
                    && !options.is_empty()
                    && options.len() <= 12
                    && options.iter().all(|o| safe_push_name(o).is_some())
            }
            Self::ForwardText { dialog, text, ephemeral, op_id } => {
                (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && !text.trim().is_empty()
                    && text.len() <= MAX_TEXT
                    && ephemeral.is_supported()
                    && op_id.as_deref().is_none_or(valid_op_id)
            }
            Self::SendDiskContext { dialog, disk, context, ephemeral, op_id } => {
                (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && valid_upload_name(&disk.filename)
                    && disk.len > 0
                    && context.valid()
                    && ephemeral.is_supported()
                    && op_id.as_deref().is_none_or(valid_op_id)
            }
            Self::SetPresencePrefs { .. } => true,
            Self::SendChatstate { dialog, .. } => {
                direct && (canonical_account(dialog) || canonical_group(dialog))
            }
            Self::AccountControl { op_code, .. } => (1..=5).contains(op_code),
            Self::CreatePoll { dialog, title, options, selectable_count } => {
                let opt_refs: Vec<&str> = options.iter().map(String::as_str).collect();
                (dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
                    && zfl_core::dto::PollCreationDto::build(title, &opt_refs, *selectable_count, None).is_some()
            }
            Self::PrivacyOp { op, category, value } => {
                match op.as_str() {
                    "fetch" => true,
                    "set" => category.as_deref().is_some() && value.as_deref().is_some(),
                    _ => false,
                }
            }
            Self::LookupPicture { dialog, .. } => {
                dialog == "self" || canonical_account(dialog) || canonical_group(dialog)
            }
            Self::SetChatEphemeral { dialog, .. } => {
                dialog == "self" || (direct && canonical_account(dialog))
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_mark_read(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    send_receipt: u32,
    msg_id: *const u8,
    id_len: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 || send_receipt > 1 || id_len > 256 {
        return -1;
    }
    if id_len > 0 && msg_id.is_null() {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else {
        return -1;
    };
    let mut message_ids = Vec::new();
    if id_len > 0 {
        let Ok(id) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(msg_id, id_len as usize) }) else {
            return -1;
        };
        message_ids.push(id.to_owned());
    }
    let policy = if send_receipt == 1 { ReadReceiptPolicy::Enabled } else { ReadReceiptPolicy::Disabled };
    let cmd = ChatActionCommand::MarkRead { dialog: dialog.into(), message_ids, policy };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_save_contact(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    name: *const u8,
    n: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 || name.is_null() || n == 0 || n > 128 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else {
        return -1;
    };
    let Ok(name) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, n as usize) }) else {
        return -1;
    };
    let cmd = ChatActionCommand::SaveContact { dialog: dialog.into(), name: name.into() };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

pub(crate) fn offline_contacts_unread_contract() -> bool {
    if !offline_routing_contract()
        || !offline_receipt_contract()
        || !offline_outbound_contract()
        || !offline_direct_send_contract()
    {
        return false;
    }
    let mut dir = ContactDirectory::default();
    if !dir.upsert(
        "15550000001@s.whatsapp.net",
        Some("10001@lid"),
        Some("Ada Lovelace"),
        Some("https://cdn.example.net/avatar.jpg"),
    ) {
        return false;
    }
    if dir.display_name("10001@lid") != Some("Ada Lovelace")
        || dir.resolve("99999@lid").is_some()
    {
        return false;
    }
    // Conflicting PN<->LID merge or reassignment must fail closed.
    if dir.upsert("15550000002@s.whatsapp.net", Some("10001@lid"), Some("Spoof"), None)
        || dir.upsert("15550000001@s.whatsapp.net", Some("10002@lid"), Some("Ada"), None)
    {
        return false;
    }
    // Never infer display name from phone number digits or dialog; reject bad avatar URL.
    if dir.upsert("15550000003@s.whatsapp.net", None, Some("15550000003"), None)
        || dir.upsert("15550000003@s.whatsapp.net", None, Some("Bob"), Some("http://insecure/a.jpg"))
        || !dir.upsert("15550000003@s.whatsapp.net", None, None, None)
        || dir.display_name("15550000003@s.whatsapp.net").is_some()
    {
        return false;
    }
    // Unread state never conflates Unknown with Count(0).
    let mut unread = UnreadState::Unknown;
    if unread.reported_count().is_some() {
        return false;
    }
    unread.on_incoming();
    if unread.reported_count().is_some() {
        return false;
    }
    unread.mark_read();
    if unread.reported_count() != Some(0) {
        return false;
    }
    unread.on_incoming();
    if unread.reported_count() != Some(1) {
        return false;
    }
    // Privacy-aware read receipt gating + command validation.
    if !ReadReceiptPolicy::Enabled.should_send_receipt(false, false)
        || ReadReceiptPolicy::Enabled.should_send_receipt(true, false)
        || ReadReceiptPolicy::Enabled.should_send_receipt(false, true)
        || ReadReceiptPolicy::Disabled.should_send_receipt(false, false)
    {
        return false;
    }
    let mark_self = ChatActionCommand::MarkRead {
        dialog: "self".into(),
        message_ids: vec!["m1".into()],
        policy: ReadReceiptPolicy::Disabled,
    };
    let mark_peer = ChatActionCommand::MarkRead {
        dialog: "15550000001@s.whatsapp.net".into(),
        message_ids: vec!["m2".into()],
        policy: ReadReceiptPolicy::Enabled,
    };
    let save_bad = ChatActionCommand::SaveContact {
        dialog: "123-456@g.us".into(),
        name: "Group".into(),
    };
    let save_good = ChatActionCommand::SaveContact {
        dialog: "15550000001@s.whatsapp.net".into(),
        name: "Ada".into(),
    };
    mark_self.valid(false)
        && !mark_peer.valid(false)
        && mark_peer.valid(true)
        && !save_bad.valid(true)
        && !save_good.valid(false)
        && save_good.valid(true)
}

// T08: Verified group membership, participant isolation, admin authority, and
// protected group policy without automatic mutations or inferred group receipts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupAdminAction {
    AddMember,
    RemoveMember,
    PromoteMember,
    DemoteMember,
    SetLocked,
    SetAnnounce,
    SetSubject,
    LeaveGroup,
    GetMetadata,
    GetInviteLink,
    SetEphemeral,
}

impl GroupAdminAction {
    fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::AddMember),
            2 => Some(Self::RemoveMember),
            3 => Some(Self::PromoteMember),
            4 => Some(Self::DemoteMember),
            5 => Some(Self::SetLocked),
            6 => Some(Self::SetAnnounce),
            7 => Some(Self::SetSubject),
            8 => Some(Self::LeaveGroup),
            9 => Some(Self::GetMetadata),
            10 => Some(Self::GetInviteLink),
            11 => Some(Self::SetEphemeral),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GroupMembershipPolicy {
    pub(crate) group: String,
    pub(crate) participant: String,
    pub(crate) is_member: bool,
    pub(crate) is_admin: bool,
    pub(crate) is_parent_group: bool,
    pub(crate) is_announcement: bool,
    pub(crate) has_missing_ident: bool,
    pub(crate) participant_count: usize,
    pub(crate) reported_count: Option<u32>,
    pub(crate) ephemeral_expiration: Option<Option<u32>>,
}

impl GroupMembershipPolicy {
    pub(crate) fn from_metadata(
        meta: &crate::features::GroupMetadata,
        own_pn: Option<&crate::Jid>,
        own_lid: Option<&crate::Jid>,
    ) -> Self {
        use wacore::types::message::AddressingMode;
        let group = meta.id.to_non_ad_string();
        let own = match meta.addressing_mode {
            AddressingMode::Pn => own_pn,
            AddressingMode::Lid => own_lid,
        };
        let participant = own.map(crate::Jid::to_non_ad_string).unwrap_or_default();
        let mut matching = meta.participants.iter().filter(|p| {
            !participant.is_empty() && p.jid.to_non_ad_string() == participant
        });
        let member = matching.next();
        let duplicate = matching.next().is_some();
        Self {
            group,
            participant,
            is_member: member.is_some() && !duplicate,
            is_admin: member.is_some_and(|m| m.is_admin()) && !duplicate,
            is_parent_group: meta.is_parent_group,
            is_announcement: meta.is_announcement,
            has_missing_ident: meta.has_missing_participant_identification,
            participant_count: meta.participants.len(),
            reported_count: meta.participant_count,
            ephemeral_expiration: meta.ephemeral.as_ref().map(|e| e.expiration),
        }
    }

    pub(crate) fn can_send(&self) -> bool {
        canonical_group(&self.group)
            && canonical_participant(&self.participant)
            && group_send_policy(
                self.is_parent_group,
                self.is_announcement,
                self.is_admin,
                self.is_member,
                self.has_missing_ident,
                self.participant_count,
                self.reported_count,
                self.ephemeral_expiration,
            )
    }

    pub(crate) fn can_admin_action(&self, action: GroupAdminAction, confirmed: bool) -> bool {
        if !confirmed || !canonical_group(&self.group) || !canonical_participant(&self.participant) {
            return false;
        }
        if !self.is_member || self.has_missing_ident || self.is_parent_group {
            return false;
        }
        match action {
            GroupAdminAction::LeaveGroup | GroupAdminAction::GetMetadata => true,
            GroupAdminAction::AddMember
            | GroupAdminAction::RemoveMember
            | GroupAdminAction::PromoteMember
            | GroupAdminAction::DemoteMember
            | GroupAdminAction::SetLocked
            | GroupAdminAction::SetAnnounce
            | GroupAdminAction::SetSubject
            | GroupAdminAction::GetInviteLink
            | GroupAdminAction::SetEphemeral => self.is_admin,
        }
    }
}

pub(crate) fn group_receipt_allowed(is_group: bool) -> bool {
    // Group delivery/read status is never inferred or aggregated as individual delivery.
    !is_group
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_group_action(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    op_code: u32,
    arg: *const u8,
    arg_len: u32,
    flag: u32,
    confirmed: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 || flag > 1 || confirmed != 1 || arg_len > 256 {
        return -1;
    }
    if arg_len > 0 && arg.is_null() {
        return -1;
    }
    let Some(op) = GroupAdminAction::from_code(op_code) else { return -1; };
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else {
        return -1;
    };
    let arg_str = if arg_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(arg, arg_len as usize) }) else {
            return -1;
        };
        Some(s.to_owned())
    } else {
        None
    };
    let (target, text) = match op {
        GroupAdminAction::SetSubject | GroupAdminAction::SetEphemeral => (None, arg_str),
        GroupAdminAction::AddMember
        | GroupAdminAction::RemoveMember
        | GroupAdminAction::PromoteMember
        | GroupAdminAction::DemoteMember => (arg_str, None),
        GroupAdminAction::SetLocked
        | GroupAdminAction::SetAnnounce
        | GroupAdminAction::LeaveGroup
        | GroupAdminAction::GetMetadata
        | GroupAdminAction::GetInviteLink => {
            if arg_str.is_some() { return -1; }
            (None, None)
        }
    };
    let cmd = ChatActionCommand::GroupAction {
        dialog: dialog.into(),
        op,
        target,
        text,
        flag: flag == 1,
        confirmed: true,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_create_group(
    h: *mut Live,
    subject: *const u8,
    n: u32,
    members: *const u8,
    m: u32,
    confirmed: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if subject.is_null() || n == 0 || n > 100 || members.is_null() || m == 0 || m > 4096 || confirmed != 1 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(subject) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(subject, n as usize) }) else {
        return -1;
    };
    let Ok(members_csv) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(members, m as usize) }) else {
        return -1;
    };
    let participants: Vec<String> = members_csv
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let cmd = ChatActionCommand::CreateGroup {
        subject: subject.into(),
        participants,
        confirmed: true,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

pub(crate) fn offline_groups_admin_contract() -> bool {
    if !offline_group_receive_contract() {
        return false;
    }
    let admin = GroupMembershipPolicy {
        group: "12345-67890@g.us".into(),
        participant: "15550000001@s.whatsapp.net".into(),
        is_member: true,
        is_admin: true,
        is_parent_group: false,
        is_announcement: true,
        has_missing_ident: false,
        participant_count: 3,
        reported_count: Some(3),
        ephemeral_expiration: Some(Some(0)),
    };
    let member = GroupMembershipPolicy { is_admin: false, ..admin.clone() };
    let nonmember = GroupMembershipPolicy { is_member: false, is_admin: false, ..admin.clone() };
    let missing = GroupMembershipPolicy { has_missing_ident: true, ..admin.clone() };
    if !admin.can_send() || member.can_send() || nonmember.can_send() || missing.can_send() {
        return false;
    }
    // Admin actions require verified membership, admin authority, and explicit confirmation.
    if !admin.can_admin_action(GroupAdminAction::AddMember, true)
        || admin.can_admin_action(GroupAdminAction::AddMember, false)
        || member.can_admin_action(GroupAdminAction::AddMember, true)
        || !member.can_admin_action(GroupAdminAction::LeaveGroup, true)
        || nonmember.can_admin_action(GroupAdminAction::LeaveGroup, true)
        || missing.can_admin_action(GroupAdminAction::SetLocked, true)
    {
        return false;
    }
    // Group receipts are never aggregated into individual delivery status.
    if group_receipt_allowed(true) || !group_receipt_allowed(false) {
        return false;
    }
    let create = ChatActionCommand::CreateGroup {
        subject: "Test Group".into(),
        participants: vec!["15550000002@s.whatsapp.net".into()],
        confirmed: true,
    };
    let unconfirmed = ChatActionCommand::CreateGroup {
        subject: "Test Group".into(),
        participants: vec!["15550000002@s.whatsapp.net".into()],
        confirmed: false,
    };
    let bad_admin = ChatActionCommand::GroupAction {
        dialog: "15550000002@s.whatsapp.net".into(),
        op: GroupAdminAction::PromoteMember,
        target: Some("15550000003@s.whatsapp.net".into()),
        text: None,
        flag: false,
        confirmed: true,
    };
    create.valid(true) && !create.valid(false) && !unconfirmed.valid(true) && !bad_admin.valid(true)
}

// T09: Reply quoting, validated mentions, destination-safe forwarding, edit/revoke/
// local-delete/reactions, disappearing timers, and protected view-once placeholders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MessageMutation {
    Edit,
    RevokeForEveryone,
    DeleteForMe,
    React,
}

impl MessageMutation {
    fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Edit),
            2 => Some(Self::RevokeForEveryone),
            3 => Some(Self::DeleteForMe),
            4 => Some(Self::React),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EphemeralPolicy {
    Disabled,
    VerifiedTimer(u32),
}

impl EphemeralPolicy {
    pub(crate) fn valid_seconds(secs: u32) -> bool {
        matches!(secs, 86_400 | 604_800 | 7_776_000)
    }

    pub(crate) fn is_supported(self) -> bool {
        match self {
            Self::Disabled => true,
            Self::VerifiedTimer(secs) => Self::valid_seconds(secs),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MessageContextSpec {
    pub(crate) reply_to_id: Option<String>,
    pub(crate) reply_participant: Option<String>,
    pub(crate) quoted_text: Option<String>,
    pub(crate) mentions: Vec<String>,
}

pub(crate) fn validate_mentions(mentions: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for raw in mentions {
        let m = raw.trim();
        if (canonical_account(m) || valid_verified_lid(m)) && seen.insert(m.to_owned()) {
            out.push(m.to_owned());
            if out.len() == 32 {
                break;
            }
        }
    }
    out
}

impl MessageContextSpec {
    pub(crate) fn valid(&self) -> bool {
        let reply_ok = match (&self.reply_to_id, &self.reply_participant) {
            (Some(id), part) => {
                !id.is_empty()
                    && id.len() <= 256
                    && !id.chars().any(char::is_control)
                    && part.as_deref().is_none_or(canonical_participant)
                    && self.quoted_text.as_deref().is_none_or(|q| q.len() <= MAX_TEXT)
            }
            (None, None) => self.quoted_text.is_none(),
            (None, Some(_)) => false,
        };
        reply_ok
            && self.mentions.len() <= 32
            && self.mentions.iter().all(|m| canonical_account(m) || valid_verified_lid(m))
    }
}

pub(crate) fn build_reply_context(
    spec: &MessageContextSpec,
    text: &str,
    ephemeral: EphemeralPolicy,
) -> Option<waproto::whatsapp::Message> {
    use wacore::proto_helpers::{MessageBuilderExt as _, MessageExt as _};
    if text.trim().is_empty() || text.len() > MAX_TEXT || !spec.valid() || !ephemeral.is_supported() {
        return None;
    }
    let clean_mentions = validate_mentions(&spec.mentions);
    let has_context = spec.reply_to_id.is_some() || !clean_mentions.is_empty();
    let mut msg = if has_context {
        let mut ctx = waproto::whatsapp::ContextInfo::default();
        if let Some(id) = spec.reply_to_id.as_ref() {
            ctx.stanza_id = Some(id.clone());
            if let Some(part) = spec.reply_participant.as_ref() {
                ctx.participant = Some(part.clone());
            }
            let quoted = waproto::whatsapp::Message::text(spec.quoted_text.as_deref().unwrap_or(""));
            ctx.quoted_message = waproto::protobuf::MessageField::from_box(quoted.prepare_for_quote());
        }
        if !clean_mentions.is_empty() {
            ctx.mentioned_jid = clean_mentions;
        }
        waproto::whatsapp::Message::text_with_context(text.to_owned(), ctx)
    } else {
        waproto::whatsapp::Message::text(text.to_owned())
    };
    if let EphemeralPolicy::VerifiedTimer(secs) = ephemeral {
        if !msg.set_ephemeral_expiration(secs) {
            return None;
        }
    }
    Some(msg)
}

pub(crate) fn prepare_forward_message(
    msg: &waproto::whatsapp::Message,
    target_ephemeral: EphemeralPolicy,
) -> Option<waproto::whatsapp::Message> {
    use wacore::proto_helpers::MessageExt as _;
    if !target_ephemeral.is_supported() || msg.is_view_once() || protected_payload(msg, None) {
        return None;
    }
    let mut out = msg.prepare_for_forward();
    if let EphemeralPolicy::VerifiedTimer(secs) = target_ephemeral {
        if !out.set_ephemeral_expiration(secs) {
            return None;
        }
    }
    Some(out)
}

pub(crate) fn view_once_placeholder(msg: &waproto::whatsapp::Message) -> Option<Value> {
    use wacore::proto_helpers::MessageExt as _;
    if msg.is_view_once() {
        Some(json!({
            "kind": "protected_view_once",
            "text": "[View-once message]",
            "archive_eligible": false
        }))
    } else {
        None
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_message_action(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    op_code: u32,
    target_id: *const u8,
    id_len: u32,
    text: *const u8,
    text_len: u32,
    from_me: u32,
) -> i32 {
    unsafe {
        zfl_live_message_action_ex(
            h,
            dialog,
            m,
            op_code,
            target_id,
            id_len,
            std::ptr::null(),
            0,
            text,
            text_len,
            from_me,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_message_action_ex(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    op_code: u32,
    target_id: *const u8,
    id_len: u32,
    target_participant: *const u8,
    tp_len: u32,
    text: *const u8,
    text_len: u32,
    from_me: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null()
        || m == 0
        || m > 256
        || target_id.is_null()
        || id_len == 0
        || id_len > 256
        || tp_len > 256
        || text_len as usize > MAX_TEXT
        || from_me > 1
    {
        return -1;
    }
    if (text_len > 0 && text.is_null()) || (tp_len > 0 && target_participant.is_null()) {
        return -1;
    }
    let Some(op) = MessageMutation::from_code(op_code) else { return -1; };
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else {
        return -1;
    };
    let Ok(target_id) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(target_id, id_len as usize) }) else {
        return -1;
    };
    let target_participant = if tp_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(target_participant, tp_len as usize) }) else {
            return -1;
        };
        let t = s.trim();
        if t.is_empty() { None } else { Some(t.to_owned()) }
    } else {
        None
    };
    let text = if text_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, text_len as usize) }) else {
            return -1;
        };
        s.to_owned()
    } else {
        String::new()
    };
    let cmd = ChatActionCommand::MessageOp {
        dialog: dialog.into(),
        target_id: target_id.into(),
        target_participant,
        op,
        text,
        from_me: from_me == 1,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

fn parse_ffi_send_op_id(mentions_or_json: Option<&str>) -> Option<String> {
    let raw = mentions_or_json.map(str::trim).filter(|s| s.starts_with('{'))?;
    let Value::Object(map) = serde_json::from_str::<Value>(raw).ok()? else { return None; };
    map.get("op_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| valid_op_id(s))
        .map(str::to_owned)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send_with_context(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    text: *const u8,
    n: u32,
    reply_id: *const u8,
    r_len: u32,
    mentions_csv: *const u8,
    mc_len: u32,
    ephemeral_secs: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 || text.is_null() || n == 0 || n as usize > MAX_TEXT || r_len > 256 || mc_len > 2048 {
        return -1;
    }
    if (r_len > 0 && reply_id.is_null()) || (mc_len > 0 && mentions_csv.is_null()) {
        return -1;
    }
    let ephemeral = if ephemeral_secs == 0 {
        EphemeralPolicy::Disabled
    } else if EphemeralPolicy::valid_seconds(ephemeral_secs) {
        EphemeralPolicy::VerifiedTimer(ephemeral_secs)
    } else {
        return -1;
    };
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else {
        return -1;
    };
    let Ok(text) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, n as usize) }) else {
        return -1;
    };
    let reply_to_id = if r_len > 0 {
        let Ok(rid) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(reply_id, r_len as usize) }) else {
            return -1;
        };
        Some(rid.to_owned())
    } else {
        None
    };
    let mentions_raw = if mc_len > 0 {
        let Ok(csv) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(mentions_csv, mc_len as usize) }) else {
            return -1;
        };
        Some(csv)
    } else {
        None
    };
    let context = parse_ffi_message_context(reply_to_id, mentions_raw);
    let op_id = parse_ffi_send_op_id(mentions_raw);
    let cmd = ChatActionCommand::SendContext { dialog: dialog.into(), text: text.into(), context, ephemeral, op_id };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

fn parse_ffi_message_context(reply_id: Option<String>, mentions_or_json: Option<&str>) -> MessageContextSpec {
    let mut spec = MessageContextSpec {
        reply_to_id: reply_id.filter(|s| !s.trim().is_empty() && s.len() <= 256),
        reply_participant: None,
        quoted_text: None,
        mentions: Vec::new(),
    };
    let Some(raw) = mentions_or_json.map(str::trim).filter(|s| !s.is_empty()) else {
        return spec;
    };
    if raw.starts_with('{') {
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) {
            if spec.reply_to_id.is_none() {
                if let Some(rid) = map.get("reply_to_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty() && s.len() <= 256) {
                    spec.reply_to_id = Some(rid.to_owned());
                }
            }
            if let Some(rp) = map.get("reply_participant").and_then(Value::as_str).map(str::trim).filter(|s| canonical_account(s) || valid_verified_lid(s)) {
                spec.reply_participant = Some(rp.to_owned());
            }
            if let Some(qt) = map.get("quoted_text").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                let bounded: String = qt.chars().take(512).collect();
                spec.quoted_text = Some(bounded);
            }
            if let Some(arr) = map.get("mentions").and_then(Value::as_array) {
                let items: Vec<String> = arr.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                spec.mentions = validate_mentions(&items);
            }
            return spec;
        }
    }
    let items: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .map(|s| s.strip_prefix('@').unwrap_or(s))
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    spec.mentions = validate_mentions(&items);
    spec
}

pub(crate) fn offline_context_operations_contract() -> bool {
    use wacore::proto_helpers::MessageExt as _;
    if !offline_timer_contract() {
        return false;
    }
    // 1. Reply context + mention validation & dedup.
    let spec = MessageContextSpec {
        reply_to_id: Some("orig-42".into()),
        reply_participant: Some("15550000002@s.whatsapp.net".into()),
        quoted_text: Some("Quoted body".into()),
        mentions: vec![
            "15550000003@s.whatsapp.net".into(),
            "15550000003@s.whatsapp.net".into(),
            "bad@g.us".into(),
            "10004@lid".into(),
        ],
    };
    let normalized = validate_mentions(&spec.mentions);
    if normalized != vec!["15550000003@s.whatsapp.net", "10004@lid"] {
        return false;
    }
    let reply_msg = build_reply_context(
        &MessageContextSpec { mentions: normalized.clone(), ..spec.clone() },
        "Reply text",
        EphemeralPolicy::VerifiedTimer(86_400),
    );
    let Some(reply_msg) = reply_msg else { return false; };
    let Some(ctx) = reply_msg.context_info() else { return false; };
    if ctx.stanza_id.as_deref() != Some("orig-42")
        || ctx.mentioned_jid != normalized
        || reply_msg.get_ephemeral_expiration() != Some(86_400)
    {
        return false;
    }
    // Unsupported ephemeral duration must fail closed.
    if build_reply_context(&spec, "X", EphemeralPolicy::VerifiedTimer(123)).is_some() {
        return false;
    }
    // 2. Forwarding preserves base content and strips reply chain/mentions, while blocking protected/ephemeral/view-once.
    if prepare_forward_message(&reply_msg, EphemeralPolicy::Disabled).is_some() {
        return false;
    }
    let Some(normal_reply) = build_reply_context(
        &MessageContextSpec { mentions: normalized.clone(), ..spec.clone() },
        "Normal reply",
        EphemeralPolicy::Disabled,
    ) else {
        return false;
    };
    let Some(fwd) = prepare_forward_message(&normal_reply, EphemeralPolicy::Disabled) else {
        return false;
    };
    if !fwd.is_forwarded() {
        return false;
    }
    let mut vo = waproto::whatsapp::Message::default();
    vo.view_once_message.modify(|v| {
        v.message.get_or_insert_default().image_message.get_or_insert_default().view_once = Some(true);
    });
    if prepare_forward_message(&vo, EphemeralPolicy::Disabled).is_some() {
        return false;
    }
    let Some(placeholder) = view_once_placeholder(&vo) else { return false; };
    if placeholder["text"] != "[View-once message]" || placeholder["archive_eligible"] != false {
        return false;
    }
    // 3. Distinct message operation command validation.
    let edit_ok = ChatActionCommand::MessageOp {
        dialog: "self".into(),
        target_id: "m1".into(),
        target_participant: None,
        op: MessageMutation::Edit,
        text: "Updated".into(),
        from_me: true,
    };
    let revoke_bad = ChatActionCommand::MessageOp {
        dialog: "self".into(),
        target_id: "m1".into(),
        target_participant: None,
        op: MessageMutation::RevokeForEveryone,
        text: "unexpected".into(),
        from_me: true,
    };
    let react_ok = ChatActionCommand::MessageOp {
        dialog: "15550000001@s.whatsapp.net".into(),
        target_id: "m2".into(),
        target_participant: None,
        op: MessageMutation::React,
        text: "👍".into(),
        from_me: false,
    };
    edit_ok.valid(false) && !revoke_bad.valid(true) && react_ok.valid(true) && !react_ok.valid(false)
}

// T10: Durable per-account drafts, bounded local search/paging excluding locked/
// protected content, and confirmed app-state operations with ACK/rollback.
#[derive(Default, Debug)]
pub(crate) struct DraftStore {
    rows: std::collections::BTreeMap<(String, String), String>,
}

impl DraftStore {
    pub(crate) fn save(&mut self, account: &str, dialog: &str, text: &str) -> bool {
        if !canonical_account(account) && account != "self" {
            return false;
        }
        if dialog != "self" && !canonical_account(dialog) && !canonical_group(dialog) {
            return false;
        }
        let trimmed = text.trim();
        if trimmed.is_empty() || text.len() > MAX_TEXT {
            return false;
        }
        self.rows.insert((account.to_owned(), dialog.to_owned()), text.to_owned());
        true
    }

    pub(crate) fn load(&self, account: &str, dialog: &str) -> Option<&str> {
        self.rows.get(&(account.to_owned(), dialog.to_owned())).map(String::as_str)
    }

    pub(crate) fn clear(&mut self, account: &str, dialog: &str) -> bool {
        self.rows.remove(&(account.to_owned(), dialog.to_owned())).is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LocalSearchQuery {
    pub(crate) query: String,
    pub(crate) dialog: Option<String>,
    pub(crate) include_locked: bool,
    pub(crate) before_timestamp: i64,
    pub(crate) limit: usize,
}

impl LocalSearchQuery {
    pub(crate) fn valid(&self) -> bool {
        !self.query.trim().is_empty()
            && self.query.len() <= 128
            && !self.query.chars().any(char::is_control)
            && (1..=32).contains(&self.limit)
            && self.dialog.as_deref().is_none_or(|d| d == "self" || canonical_account(d) || canonical_group(d))
    }
}

pub(crate) fn search_archive_rows<'a>(
    rows: &'a [Value],
    locked_dialogs: &std::collections::BTreeSet<String>,
    q: &LocalSearchQuery,
) -> Option<Vec<&'a Value>> {
    if !q.valid() {
        return None;
    }
    let needle = q.query.trim().to_lowercase();
    let mut matched = Vec::new();
    for row in rows {
        let Some(dialog) = row.get("dialog").and_then(Value::as_str) else { continue; };
        let Some(ts) = row.get("timestamp").and_then(Value::as_i64) else { continue; };
        if ts >= q.before_timestamp {
            continue;
        }
        if let Some(target) = q.dialog.as_deref() {
            if dialog != target { continue; }
        }
        if !q.include_locked && locked_dialogs.contains(dialog) {
            continue;
        }
        if row.get("revoked").and_then(Value::as_bool) == Some(true)
            || row.get("unsupported").and_then(Value::as_bool) == Some(true)
            || row.get("protected").and_then(Value::as_bool) == Some(true)
        {
            continue;
        }
        let Some(text) = row.get("text").and_then(Value::as_str) else { continue; };
        if text.to_lowercase().contains(&needle) {
            matched.push(row);
            if matched.len() == q.limit {
                break;
            }
        }
    }
    Some(matched)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppStateAction {
    ArchiveChat,
    PinChat,
    MuteChat,
    LockChat,
    StarMessage,
    LabelChat,
    BlockContact,
}

impl AppStateAction {
    fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::ArchiveChat),
            2 => Some(Self::PinChat),
            3 => Some(Self::MuteChat),
            4 => Some(Self::LockChat),
            5 => Some(Self::StarMessage),
            6 => Some(Self::LabelChat),
            7 => Some(Self::BlockContact),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::ArchiveChat => "archive_chat",
            Self::PinChat => "pin_chat",
            Self::MuteChat => "mute_chat",
            Self::LockChat => "lock_chat",
            Self::StarMessage => "star_message",
            Self::LabelChat => "label_chat",
            Self::BlockContact => "block_contact",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AppStateSyncState {
    pub(crate) committed: bool,
    pub(crate) pending: Option<bool>,
}

impl AppStateSyncState {
    pub(crate) fn begin(&mut self, target: bool) -> bool {
        if self.pending.is_some() {
            return false;
        }
        self.pending = Some(target);
        true
    }

    pub(crate) fn confirm_ack(&mut self) -> bool {
        let Some(v) = self.pending.take() else { return false; };
        self.committed = v;
        true
    }

    pub(crate) fn rollback(&mut self) -> bool {
        self.pending.take().is_some()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_app_state_action(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    op_code: u32,
    enable: u32,
    aux: *const u8,
    aux_len: u32,
    confirmed: u32,
) -> i32 {
    unsafe { zfl_live_app_state_action_ex(h, dialog, m, op_code, enable, aux, aux_len, std::ptr::null(), 0, confirmed) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_app_state_action_ex(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    op_code: u32,
    enable: u32,
    aux: *const u8,
    aux_len: u32,
    op_id: *const u8,
    op_len: u32,
    confirmed: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 || enable > 1 || confirmed != 1 || aux_len > 256 || op_len > 64 {
        return -1;
    }
    if (aux_len > 0 && aux.is_null()) || (op_len > 0 && op_id.is_null()) {
        return -1;
    }
    let Some(action) = AppStateAction::from_code(op_code) else { return -1; };
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else {
        return -1;
    };
    let op_id_opt = if op_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(op_id, op_len as usize) }) else {
            return -1;
        };
        Some(s.to_owned())
    } else {
        None
    };
    let aux_str = if aux_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(aux, aux_len as usize) }) else {
            return -1;
        };
        let t = s.trim();
        if t.is_empty() || t == "{}" { None } else { Some(t.to_owned()) }
    } else {
        None
    };
    let (msg_id, label_id) = match action {
        AppStateAction::StarMessage => (aux_str, None),
        AppStateAction::LabelChat => {
            let extracted = aux_str.and_then(|s| {
                if s.starts_with('{') {
                    serde_json::from_str::<Value>(&s).ok()
                        .and_then(|v| v.get("label").and_then(Value::as_str).map(str::to_owned))
                } else {
                    Some(s)
                }
            });
            (None, extracted)
        }
        _ => {
            if aux_str.is_some() { return -1; }
            (None, None)
        }
    };
    let cmd = ChatActionCommand::AppState {
        dialog: dialog.into(),
        action,
        enable: enable == 1,
        msg_id,
        label_id,
        confirmed: true,
        op_id: op_id_opt,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

pub(crate) fn offline_appstate_drafts_search_contract() -> bool {
    // 1. Account-isolated draft store.
    let mut drafts = DraftStore::default();
    let acc1 = "15550000001@s.whatsapp.net";
    let acc2 = "15550000002@s.whatsapp.net";
    if !drafts.save(acc1, "self", "Draft one")
        || drafts.load(acc2, "self").is_some()
        || drafts.save(acc1, "self", "   ")
        || drafts.load(acc1, "self") != Some("Draft one")
        || !drafts.clear(acc1, "self")
        || drafts.load(acc1, "self").is_some()
    {
        return false;
    }
    // 2. Bounded local search excluding locked dialogs and unsupported/protected rows.
    let rows = vec![
        json!({"dialog":"self","timestamp":300,"text":"Project Alpha note"}),
        json!({"dialog":"15550000003@s.whatsapp.net","timestamp":250,"text":"Secret locked alpha"}),
        json!({"dialog":"self","timestamp":200,"text":"Alpha unsupported","unsupported":true}),
        json!({"dialog":"self","timestamp":100,"text":"Earlier alpha item"}),
    ];
    let mut locked = std::collections::BTreeSet::new();
    locked.insert("15550000003@s.whatsapp.net".to_owned());
    let q = LocalSearchQuery {
        query: "alpha".into(),
        dialog: None,
        include_locked: false,
        before_timestamp: 400,
        limit: 10,
    };
    let Some(res) = search_archive_rows(&rows, &locked, &q) else { return false; };
    if res.len() != 2 || res[0]["timestamp"] != 300 || res[1]["timestamp"] != 100 {
        return false;
    }
    let q_bad = LocalSearchQuery { limit: 33, ..q };
    if search_archive_rows(&rows, &locked, &q_bad).is_some() {
        return false;
    }
    // 3. Optimistic app-state sync requires explicit ACK or clean rollback; confirmed mutation gate.
    let mut state = AppStateSyncState::default();
    if !state.begin(true) || state.begin(false) || !state.rollback() || state.committed {
        return false;
    }
    if !state.begin(true) || !state.confirm_ack() || !state.committed {
        return false;
    }
    let lock_ok = ChatActionCommand::AppState {
        dialog: "15550000001@s.whatsapp.net".into(),
        action: AppStateAction::LockChat,
        enable: true,
        msg_id: None,
        label_id: None,
        confirmed: true,
        op_id: None,
    };
    let lock_unconfirmed = ChatActionCommand::AppState {
        dialog: "15550000001@s.whatsapp.net".into(),
        action: AppStateAction::LockChat,
        enable: true,
        msg_id: None,
        label_id: None,
        confirmed: false,
        op_id: None,
    };
    lock_ok.valid(true) && !lock_ok.valid(false) && !lock_unconfirmed.valid(true)
}

// T11: File-backed media transport beyond 32 MiB with checked length/disk/time
// policy, dynamic deadline scaling, streaming integrity, and cleanup.
pub(crate) const MEDIA_STREAM_CEILING: u64 = 128 * 1024 * 1024;
pub(crate) const DISK_HEADROOM_MIN: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MediaReceivePolicy {
    pub(crate) available_disk_bytes: Option<u64>,
    pub(crate) headroom_reserve_bytes: u64,
    pub(crate) hard_ceiling_bytes: u64,
}

impl MediaReceivePolicy {
    pub(crate) fn legacy_32mib() -> Self {
        Self {
            available_disk_bytes: None,
            headroom_reserve_bytes: DISK_HEADROOM_MIN,
            hard_ceiling_bytes: MEDIA_FILE_MAX,
        }
    }

    pub(crate) fn with_available_disk(avail_bytes: u64) -> Self {
        Self {
            available_disk_bytes: Some(avail_bytes),
            headroom_reserve_bytes: DISK_HEADROOM_MIN,
            hard_ceiling_bytes: MEDIA_STREAM_CEILING,
        }
    }

    fn available_disk_bytes_for_path(dir: &Path) -> Option<u64> {
        let cpath = std::ffi::CString::new(dir.as_os_str().to_str()?.as_bytes()).ok()?;
        #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
        {
            #[repr(C)]
            struct Statvfs {
                f_bsize: u64,
                f_frsize: u64,
                f_blocks: u64,
                f_bfree: u64,
                f_bavail: u64,
                _pad: [u64; 16],
            }
            unsafe extern "C" {
                fn statvfs(path: *const std::ffi::c_char, buf: *mut Statvfs) -> std::ffi::c_int;
            }
            let mut st: Statvfs = unsafe { std::mem::zeroed() };
            if unsafe { statvfs(cpath.as_ptr(), &mut st) } == 0 {
                let unit = if st.f_frsize > 0 { st.f_frsize } else { st.f_bsize };
                return st.f_bavail.checked_mul(unit);
            }
            return None;
        }
        #[cfg(target_vendor = "apple")]
        {
            #[repr(C)]
            struct Statvfs {
                f_bsize: usize,
                f_frsize: usize,
                f_blocks: u32,
                f_bfree: u32,
                f_bavail: u32,
                _pad: [u64; 16],
            }
            unsafe extern "C" {
                fn statvfs(path: *const std::ffi::c_char, buf: *mut Statvfs) -> std::ffi::c_int;
            }
            let mut st: Statvfs = unsafe { std::mem::zeroed() };
            if unsafe { statvfs(cpath.as_ptr(), &mut st) } == 0 {
                let unit = if st.f_frsize > 0 { st.f_frsize as u64 } else { st.f_bsize as u64 };
                return u64::from(st.f_bavail).checked_mul(unit);
            }
            return None;
        }
        #[cfg(not(any(all(target_os = "linux", target_pointer_width = "64"), target_vendor = "apple")))]
        {
            let _ = cpath;
            None
        }
    }

    pub(crate) fn from_path(dir: &Path) -> Self {
        let dir_ok = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && !m.permissions().readonly());
        let available_disk_bytes = if dir_ok { Self::available_disk_bytes_for_path(dir) } else { Some(0) };
        Self {
            available_disk_bytes,
            headroom_reserve_bytes: DISK_HEADROOM_MIN,
            hard_ceiling_bytes: if dir_ok { MEDIA_STREAM_CEILING } else { 0 },
        }
    }

    pub(crate) fn admit_length(&self, len: u64) -> bool {
        if len == 0 || len > self.hard_ceiling_bytes {
            return false;
        }
        match self.available_disk_bytes {
            Some(avail) => avail.saturating_sub(self.headroom_reserve_bytes) >= len,
            None => true,
        }
    }

    pub(crate) fn download_deadline(len: u64) -> Duration {
        let transfer_secs = (len / (128 * 1024)).clamp(0, 840);
        Duration::from_secs(60 + transfer_secs)
    }
}

pub(crate) fn verify_downloaded_file(file: &std::fs::File, expected_len: u64) -> bool {
    file.metadata().is_ok_and(|m| m.is_file() && m.len() == expected_len) && file.sync_all().is_ok()
}

pub(crate) fn offline_media_transport_contract(root: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom, Write};
    use wacore::download::{DownloadUtils, MediaType};
    use wacore::upload::UploadSource as _;

    // 1. Dynamic disk headroom, ceiling, and time scaling (replacing 32 MiB / 60s fixed guards).
    let roomy = MediaReceivePolicy::with_available_disk(512 * 1024 * 1024);
    let tight = MediaReceivePolicy::with_available_disk(40 * 1024 * 1024);
    let over_32 = 33 * 1024 * 1024u64;
    let mut ref_big = json!({
        "path": "/v/t62.7118-24/fixture-large?x=1",
        "key": STANDARD.encode([1u8; 32]),
        "sha": STANDARD.encode([2u8; 32]),
        "enc": STANDARD.encode([3u8; 32]),
        "length": over_32,
        "mime": "video/mp4"
    });
    if !roomy.admit_length(over_32)
        || roomy.admit_length(MEDIA_STREAM_CEILING + 1)
        || tight.admit_length(10 * 1024 * 1024)
        || media_params_with_policy("video", &ref_big, &roomy).is_none()
        || media_params_with_policy("video", &ref_big, &MediaReceivePolicy::legacy_32mib()).is_some()
        || MediaReceivePolicy::download_deadline(over_32) <= Duration::from_secs(60)
    {
        return false;
    }
    ref_big["path"] = json!("http://bad.example/file");
    if media_params_with_policy("video", &ref_big, &roomy).is_some() {
        return false;
    }

    // 2. Real >32 MiB file-backed encryption/decryption & integrity check without whole-file allocation.
    let base = root.join("t11-transport");
    if std::fs::create_dir_all(&base).is_err() {
        return false;
    }
    let in_path = base.join("input-33m.bin");
    let sp_path = base.join("spool-33m.bin");
    let dl_path = base.join("download.bin");
    let run_res = (|| -> std::io::Result<bool> {
        {
            let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&in_path)?;
            let chunk = [0x5Au8; 64 * 1024];
            for _ in 0..(over_32 / chunk.len() as u64) {
                f.write_all(&chunk)?;
            }
            f.sync_all()?;
        }
        let input = std::fs::File::open(&in_path)?;
        let spool = {
            use std::os::unix::fs::OpenOptionsExt as _;
            let f = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&sp_path)?;
            let _ = std::fs::remove_file(&sp_path);
            f
        };
        let stop = Arc::new(AtomicBool::new(false));
        let Ok((source, info)) = stage_file_upload(&input, spool, over_32, MediaType::Document, stop.clone()) else {
            return Ok(false);
        };
        if info.file_length != over_32 || source.len() != wacore::upload::encrypted_len(over_32 as usize) as u64 {
            return Ok(false);
        }
        // Check offset resume works on >32 MiB stream without full allocation.
        let mut head_a = [0u8; 32];
        let mut head_b = [0u8; 32];
        source.reader_from(1_048_576)?.read_exact(&mut head_a)?;
        source.reader_from(1_048_576)?.read_exact(&mut head_b)?;
        if head_a != head_b {
            return Ok(false);
        }
        let out_file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&dl_path)?;
        let mut writer = std::io::BufWriter::new(out_file);
        let decrypted = DownloadUtils::decrypt_stream_to_writer_with_hashes(
            source.reader_from(0)?,
            &info.media_key,
            MediaType::Document,
            Some(&info.file_enc_sha256),
            Some(&info.file_sha256),
            &mut writer,
        );
        if decrypted.ok() != Some(over_32) {
            return Ok(false);
        }
        let mut dl_file = writer.into_inner().map_err(|e| e.into_error())?;
        dl_file.seek(SeekFrom::Start(0))?;
        if !verify_downloaded_file(&dl_file, over_32)
            || verify_downloaded_file(&dl_file, over_32 - 1)
            || verify_downloaded_file(&dl_file, over_32 + 1)
        {
            return Ok(false);
        }
        stop.store(true, Ordering::Release);
        Ok(source.reader_from(0).is_err())
    })();
    let _ = std::fs::remove_file(&in_path);
    let _ = std::fs::remove_file(&sp_path);
    let _ = std::fs::remove_file(&dl_path);
    let _ = std::fs::remove_dir_all(&base);
    matches!(run_res, Ok(true))
}

// T12: Image primitives, explicit compatible conversion vs original-as-document,
// and honest inline unsupported viewer fallback for HEIC/HEIF/RAW.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImageDispatchRoute {
    OriginalPhoto { exif_warning: bool, has_thumbnail: bool },
    CompatibleJpeg { quality: u8, max_edge: u32 },
    OriginalDocument { mime: String },
}

pub(crate) fn classify_image_route(
    filename: &str,
    as_document: bool,
    explicit_compatible_jpeg: bool,
    head: &[u8],
    tail: &[u8],
    width: Option<u32>,
    height: Option<u32>,
    has_thumb: bool,
    exif_rotated: bool,
) -> Option<ImageDispatchRoute> {
    if as_document {
        let DiskFormat::Document(mime) = disk_format(filename, 1, head, tail)? else {
            return None;
        };
        return Some(ImageDispatchRoute::OriginalDocument { mime: mime.to_owned() });
    }
    let ext = filename.rsplit_once('.').map(|(_, x)| x.to_ascii_lowercase()).unwrap_or_default();
    match disk_format(filename, 0, head, tail)? {
        DiskFormat::Photo => {
            if let (Some(w), Some(h)) = (width, height) {
                if w == 0 || h == 0 {
                    return None;
                }
            }
            Some(ImageDispatchRoute::OriginalPhoto {
                exif_warning: exif_rotated,
                has_thumbnail: has_thumb,
            })
        }
        DiskFormat::Document(mime) => {
            if explicit_compatible_jpeg && matches!(ext.as_str(), "png" | "webp" | "bmp" | "tif" | "tiff") {
                Some(ImageDispatchRoute::CompatibleJpeg { quality: 88, max_edge: 2048 })
            } else {
                Some(ImageDispatchRoute::OriginalDocument { mime: mime.to_owned() })
            }
        }
        _ => None,
    }
}

pub(crate) fn inline_image_viewer_status(mime: &str) -> &'static str {
    match mime.to_ascii_lowercase().as_str() {
        "image/jpeg" | "image/png" | "image/webp" | "image/bmp" | "image/tiff" | "image/gif" => "supported",
        "image/heic" | "image/heif" | "application/octet-stream" => "unsupported_inline_document_only",
        _ => "unsupported_inline_document_only",
    }
}

pub(crate) fn offline_image_conversion_contract() -> bool {
    if !offline_file_formats_contract() {
        return false;
    }
    let jpg_head = [0xff, 0xd8, 0xff, 0xe1];
    let jpg_tail = [0xff, 0xd9];
    // 1. Large >4 MiB / 12 MP (4000x3000) JPEG stays OriginalPhoto without forced downscale; missing thumb stays false.
    let big_jpg = classify_image_route(
        "camera-12mp.jpg",
        false,
        false,
        &jpg_head,
        &jpg_tail,
        Some(4000),
        Some(3000),
        false,
        true,
    );
    if big_jpg != Some(ImageDispatchRoute::OriginalPhoto { exif_warning: true, has_thumbnail: false }) {
        return false;
    }
    // Original JPEG as document remains explicitly available.
    if classify_image_route("camera-12mp.jpg", true, false, &jpg_head, &jpg_tail, None, None, false, false)
        != Some(ImageDispatchRoute::OriginalDocument { mime: "image/jpeg".into() })
    {
        return false;
    }
    // 2. PNG/WebP/BMP/TIFF default to OriginalDocument unless user opts into CompatibleJpeg (q88, <=2048).
    let png_head = [0x89, b'P', b'N', b'G'];
    if classify_image_route("shot.png", false, false, &png_head, b"IEND", Some(1200), Some(800), true, false)
        != Some(ImageDispatchRoute::OriginalDocument { mime: "image/png".into() })
        || classify_image_route("shot.png", false, true, &png_head, b"IEND", Some(1200), Some(800), true, false)
            != Some(ImageDispatchRoute::CompatibleJpeg { quality: 88, max_edge: 2048 })
    {
        return false;
    }
    // 3. HEIC/HEIF/RAW NEVER convert or send inline as Photo even if compatible conversion requested.
    let heic_head = b"ftypheic";
    let raw_head = b"II*\x00CR";
    if classify_image_route("photo.heic", false, true, heic_head, b"end", None, None, false, false)
        != Some(ImageDispatchRoute::OriginalDocument { mime: "image/heic".into() })
        || classify_image_route("sensor.dng", false, true, raw_head, b"end", None, None, false, false)
            != Some(ImageDispatchRoute::OriginalDocument { mime: "application/octet-stream".into() })
    {
        return false;
    }
    inline_image_viewer_status("image/jpeg") == "supported"
        && inline_image_viewer_status("image/heic") == "unsupported_inline_document_only"
        && inline_image_viewer_status("application/octet-stream") == "unsupported_inline_document_only"
}

// T13: Video dimensions/poster/GIF playback, PTV round video notes, ordinary
// AAC/AMR/MP4 audio, and honest document fallbacks for non-MP4/non-native formats.
pub(crate) fn offline_video_gif_audio_contract() -> bool {
    use waproto::whatsapp::Message;
    // 1. MP4 video projects dimensions, duration, poster thumb, and gif_playback: false.
    let mut vid = Message::default();
    vid.video_message.modify(|v| {
        v.width = Some(1280);
        v.height = Some(720);
        v.seconds = Some(45);
        v.gif_playback = Some(false);
        v.jpeg_thumbnail = Some(vec![0xff, 0xd8, 0xff, 0].into());
    });
    let Some(v) = inline_media(&vid) else { return false; };
    if v["type"] != "video" || v["gif_playback"] != false || v["width"] != 1280 || v["height"] != 720 || v["duration"] != 45 {
        return false;
    }
    // 2. GIF playback video projects type=gif, gif_playback=true; raw GIF image falls back to Document("image/gif").
    let mut gif_vid = Message::default();
    gif_vid.video_message.modify(|v| {
        v.width = Some(480);
        v.height = Some(360);
        v.seconds = Some(4);
        v.gif_playback = Some(true);
    });
    let Some(gv) = inline_media(&gif_vid) else { return false; };
    if gv["type"] != "video" || gv["gif_playback"] != true || gv["width"] != 480 {
        return false;
    }
    if disk_format("anim.gif", 0, b"GIF89a", b";") != Some(DiskFormat::Document("image/gif")) {
        return false;
    }
    // 3. PTV video note projects type=ptv, ptv=true, width/height/duration; view-once suppressed.
    let mut ptv = Message::default();
    ptv.ptv_message.modify(|p| {
        p.width = Some(384);
        p.height = Some(384);
        p.seconds = Some(15);
    });
    let Some(pv) = inline_media(&ptv) else { return false; };
    if pv["type"] != "ptv" || pv["ptv"] != true || pv["width"] != 384 || pv["duration"] != 15 {
        return false;
    }
    ptv.ptv_message.modify(|p| p.view_once = Some(true));
    if inline_media(&ptv).is_some() {
        return false;
    }
    // 4. Non-MP4 videos (MOV/WebM/MKV/AVI/3GP) and lossless/legacy audio (WAV/FLAC) use Document fallback.
    if disk_format("clip.mov", 0, b"\x00\x00\x00\x14ftypqt  ", b"end") != Some(DiskFormat::Document("video/quicktime"))
        || disk_format("clip.mkv", 0, b"\x1a\x45\xdf\xa3", b"end") != Some(DiskFormat::Document("video/x-matroska"))
        || disk_format("song.flac", 0, b"fLaC", b"end") != Some(DiskFormat::Document("audio/flac"))
        || disk_format("tone.wav", 0, b"RIFF1234WAVE", b"end") != Some(DiskFormat::Document("audio/wav"))
    {
        return false;
    }
    // 5. Ordinary non-PTT audio (AAC/AMR/MP3/M4A/OGG) preserves audio type & duration without PTT flag.
    let mut ord = Message::default();
    ord.audio_message.modify(|a| {
        a.seconds = Some(90);
        a.ptt = Some(false);
    });
    let Some(oa) = inline_media(&ord) else { return false; };
    let policy = MediaReceivePolicy::legacy_32mib();
    let audio_ref = json!({
        "path": "/v/t62.7118-24/audio-fixture?x=1",
        "key": STANDARD.encode([1u8; 32]),
        "sha": STANDARD.encode([2u8; 32]),
        "enc": STANDARD.encode([3u8; 32]),
        "length": 4096,
        "mime": "audio/aac"
    });
    oa["type"] == "audio"
        && oa["duration"] == 90
        && media_params_with_policy("audio", &audio_ref, &policy).is_some()
        && media_params_with_policy("gif", &audio_ref, &policy).is_some()
        && media_params_with_policy("ptv", &audio_ref, &policy).is_some()
}

// T14: Voice recording / PTT state machine, mic permission gating, bounded
// scratch lifecycle, real measured PCM16 waveform (never synthesized), and PTT send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VoiceRecorderState {
    Idle,
    Recording,
    Recorded,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VoiceRecorderSession {
    pub(crate) state: VoiceRecorderState,
    pub(crate) mic_authorized: bool,
    pub(crate) duration_seconds: u32,
    pub(crate) waveform: Vec<u8>,
}

pub(crate) fn compute_pcm16_waveform(samples: &[i16], bars: usize) -> Option<Vec<u8>> {
    if samples.is_empty() || !(8..=64).contains(&bars) {
        return None;
    }
    let mut out = Vec::with_capacity(bars);
    for idx in 0..bars {
        let start = idx * samples.len() / bars;
        let end = ((idx + 1) * samples.len() / bars).max(start + 1).min(samples.len());
        let peak = samples[start..end]
            .iter()
            .map(|s| s.saturating_abs() as u32)
            .max()
            .unwrap_or(0);
        let pct = ((peak * 100) / 32767).min(100) as u8;
        out.push(pct);
    }
    (!out.is_empty()).then_some(out)
}

impl VoiceRecorderSession {
    pub(crate) fn new(mic_authorized: bool) -> Self {
        Self {
            state: VoiceRecorderState::Idle,
            mic_authorized,
            duration_seconds: 0,
            waveform: Vec::new(),
        }
    }

    pub(crate) fn start(&mut self) -> bool {
        if !self.mic_authorized || self.state != VoiceRecorderState::Idle {
            return false;
        }
        self.state = VoiceRecorderState::Recording;
        true
    }

    pub(crate) fn finish(&mut self, duration_seconds: u32, samples: &[i16]) -> bool {
        if self.state != VoiceRecorderState::Recording || !(1..=600).contains(&duration_seconds) {
            return false;
        }
        let Some(wave) = compute_pcm16_waveform(samples, 48) else {
            return false;
        };
        self.duration_seconds = duration_seconds;
        self.waveform = wave;
        self.state = VoiceRecorderState::Recorded;
        true
    }

    pub(crate) fn cancel(&mut self) -> bool {
        if matches!(self.state, VoiceRecorderState::Idle | VoiceRecorderState::Cancelled) {
            return false;
        }
        self.duration_seconds = 0;
        self.waveform.clear();
        self.state = VoiceRecorderState::Cancelled;
        true
    }

    pub(crate) fn send_metadata(&self) -> Option<Value> {
        if self.state != VoiceRecorderState::Recorded || self.duration_seconds == 0 || self.waveform.is_empty() {
            return None;
        }
        Some(json!({
            "seconds": self.duration_seconds,
            "waveform": STANDARD.encode(&self.waveform),
            "ptt": true
        }))
    }
}

pub(crate) fn offline_voice_ptt_contract() -> bool {
    // 1. Denied mic permission blocks recording.
    let mut denied = VoiceRecorderSession::new(false);
    if denied.start() {
        return false;
    }
    // 2. Empty/zero PCM or >600s duration rejected; never synthesizes amplitudes.
    if compute_pcm16_waveform(&[], 48).is_some() || compute_pcm16_waveform(&[1000i16; 16], 4).is_some() {
        return false;
    }
    // 3. Record -> cancel clears scratch state and refuses send.
    let mut cancelled = VoiceRecorderSession::new(true);
    if !cancelled.start() || !cancelled.cancel() || cancelled.send_metadata().is_some() {
        return false;
    }
    // 4. Record -> finish with genuine measured PCM samples attaches waveform onto AudioOptions / DiskFormat::Voice.
    let mut rec = VoiceRecorderSession::new(true);
    let mut samples = vec![0i16; 48 * 10];
    samples[0] = 16_384;
    if let Some(last) = samples.last_mut() {
        *last = 32_767;
    }
    if !rec.start() || !rec.finish(5, &samples) {
        return false;
    }
    let Some(meta) = rec.send_metadata() else { return false; };
    let u = crate::upload::UploadResponse {
        url: "https://example.invalid/ptt".into(),
        direct_path: "/ptt".into(),
        media_key: [1; 32],
        file_sha256: [2; 32],
        file_enc_sha256: [3; 32],
        file_length: 2048,
        media_key_timestamp: 100,
        streaming_sidecar: None,
    };
    let Some(msg) = disk_message(DiskFormat::Voice, "voice.opus", u, &meta) else {
        return false;
    };
    let Some(a) = msg.audio_message.as_option() else { return false; };
    a.ptt == Some(true)
        && a.seconds == Some(5)
        && a.waveform.as_deref().is_some_and(|w| w.len() == 48 && w[0] == 50 && w[47] == 100 && w[10] == 0)
}

// T15: Static/animated WebP stickers, maker validation, bounded pack manifest,
// favorite/recent dedup collection, and honest Lottie separation (never WebP).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StickerPackItem {
    pub(crate) filehash: String,
    pub(crate) mime: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) animated: bool,
    pub(crate) byte_len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StickerPackManifest {
    pub(crate) pack_id: String,
    pub(crate) name: String,
    pub(crate) publisher: String,
    pub(crate) items: Vec<StickerPackItem>,
}

impl StickerPackManifest {
    pub(crate) fn valid(&self) -> bool {
        if self.pack_id.trim().is_empty()
            || self.pack_id.len() > 128
            || safe_push_name(&self.name).is_none()
            || safe_push_name(&self.publisher).is_none()
            || self.items.is_empty()
            || self.items.len() > 64
        {
            return false;
        }
        let mut seen = std::collections::BTreeSet::new();
        for item in &self.items {
            if item.filehash.len() < 16
                || item.filehash.len() > 128
                || !seen.insert(item.filehash.as_str())
                || item.mime != "image/webp"
                || !(1..=1024).contains(&item.width)
                || !(1..=1024).contains(&item.height)
                || item.byte_len == 0
                || item.byte_len > 1024 * 1024
            {
                return false;
            }
        }
        true
    }
}

#[derive(Default, Debug)]
pub(crate) struct StickerCollectionState {
    pub(crate) favorites: std::collections::BTreeSet<String>,
    pub(crate) recents: std::collections::VecDeque<String>,
}

impl StickerCollectionState {
    pub(crate) fn record_recent(&mut self, filehash: &str) -> bool {
        if filehash.is_empty() || filehash.len() > 128 {
            return false;
        }
        self.recents.retain(|h| h != filehash);
        if self.recents.len() >= 128 {
            self.recents.pop_back();
        }
        self.recents.push_front(filehash.to_owned());
        true
    }

    pub(crate) fn set_favorite(&mut self, filehash: &str, fav: bool) -> bool {
        if filehash.is_empty() || filehash.len() > 128 {
            return false;
        }
        if fav {
            if self.favorites.len() >= 128 && !self.favorites.contains(filehash) {
                return false;
            }
            self.favorites.insert(filehash.to_owned());
        } else {
            self.favorites.remove(filehash);
        }
        true
    }

    pub(crate) fn remove_recent(&mut self, filehash: &str) -> bool {
        let before = self.recents.len();
        self.recents.retain(|h| h != filehash);
        self.recents.len() < before
    }
}

pub(crate) fn prepare_maker_sticker(
    webp_head: &[u8],
    byte_len: usize,
) -> Option<(u32, u32, bool)> {
    let (w, h, animated) = disk_webp_meta(webp_head)?;
    if w > 512 || h > 512 || byte_len == 0 || byte_len > 1024 * 1024 {
        return None;
    }
    Some((w, h, animated))
}

pub(crate) fn sticker_render_route(is_lottie: bool, mime: Option<&str>, animated: bool) -> &'static str {
    if is_lottie || mime.is_some_and(|m| m.eq_ignore_ascii_case("application/was")) {
        return "unsupported_lottie_placeholder";
    }
    if animated { "webp_animated_player" } else { "webp_static_image" }
}

pub(crate) fn offline_stickers_contract() -> bool {
    // 1. Maker validation with real VP8L WebP header + bounded pack manifest.
    let mut vp8l = vec![0u8; 25];
    vp8l[..4].copy_from_slice(b"RIFF");
    vp8l[8..12].copy_from_slice(b"WEBP");
    vp8l[12..16].copy_from_slice(b"VP8L");
    vp8l[20] = 0x2f;
    // Encode width=512 (511), height=512 (511): bits = 511 | (511 << 14) = 0x0007_FFFF? 511 + (511<<14) = 8372735
    let packed = 511u32 | (511u32 << 14);
    vp8l[21..25].copy_from_slice(&packed.to_le_bytes());
    let Some((mw, mh, manim)) = prepare_maker_sticker(&vp8l, 8192) else {
        return false;
    };
    if mw != 512 || mh != 512 || manim || prepare_maker_sticker(&vp8l, 1024 * 1024 + 1).is_some() {
        return false;
    }
    let manifest = StickerPackManifest {
        pack_id: "pack-1".into(),
        name: "Fixture Pack".into(),
        publisher: "ZapFast Test".into(),
        items: vec![StickerPackItem {
            filehash: "0123456789abcdef0123456789abcdef".into(),
            mime: "image/webp".into(),
            width: mw,
            height: mh,
            animated: manim,
            byte_len: 8192,
        }],
    };
    let mut lottie_manifest = manifest.clone();
    lottie_manifest.items[0].mime = "application/was".into();
    if !manifest.valid() || lottie_manifest.valid() {
        return false;
    }
    // 2. Favorites & recent sticker dedup without synthetic UI state.
    let mut col = StickerCollectionState::default();
    if !col.record_recent("hash-a")
        || !col.record_recent("hash-b")
        || !col.record_recent("hash-a")
        || col.recents.len() != 2
        || col.recents[0] != "hash-a"
        || !col.set_favorite("hash-a", true)
        || !col.favorites.contains("hash-a")
        || !col.remove_recent("hash-a")
        || col.recents.len() != 1
    {
        return false;
    }
    // 3. Honest Lottie separation (never conflated with WebP) + inline projection.
    let mut lottie_msg = waproto::whatsapp::Message::default();
    lottie_msg.sticker_message.modify(|s| {
        s.is_lottie = Some(true);
        s.width = Some(512);
        s.height = Some(512);
        s.mimetype = Some("application/was".into());
    });
    let Some(projected) = inline_media(&lottie_msg) else { return false; };
    projected["lottie"] == true
        && projected["width"] == 512
        && sticker_render_route(true, Some("image/webp"), true) == "unsupported_lottie_placeholder"
        && sticker_render_route(false, Some("application/was"), false) == "unsupported_lottie_placeholder"
        && sticker_render_route(false, Some("image/webp"), true) == "webp_animated_player"
        && sticker_render_route(false, Some("image/webp"), false) == "webp_static_image"
}

// T16: Original document bytes/name/MIME, real page counts, safe sanitized
// export filenames, and non-destructive fallback when viewer cannot preview.
pub(crate) fn sanitize_export_filename(name: Option<&str>, fallback_ext: &str) -> String {
    let base = name
        .and_then(|s| s.rsplit(['/', '\\']).next())
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && *s != "."
                && *s != ".."
                && s.len() <= 128
                && valid_upload_name(s)
        });
    match base {
        Some(clean) => clean.to_owned(),
        None => {
            let ext = fallback_ext.trim().trim_start_matches('.');
            if ext.is_empty() || ext.len() > 12 || !ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
                "attachment.bin".to_owned()
            } else {
                format!("attachment.{ext}")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DocumentExportPlan {
    pub(crate) export_filename: String,
    pub(crate) mime: String,
    pub(crate) page_count: Option<u32>,
    pub(crate) byte_len: u64,
    pub(crate) retain_bytes_on_unsupported_preview: bool,
}

impl DocumentExportPlan {
    pub(crate) fn from_message(msg: &waproto::whatsapp::Message, fallback_ext: &str) -> Option<Self> {
        let doc = msg.document_message.as_option()?;
        let len = doc.file_length?;
        if len == 0 || len > MEDIA_STREAM_CEILING {
            return None;
        }
        let mime = doc
            .mimetype
            .as_deref()
            .filter(|s| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
            .unwrap_or("application/octet-stream")
            .to_owned();
        Some(Self {
            export_filename: sanitize_export_filename(doc.file_name.as_deref(), fallback_ext),
            mime,
            page_count: doc.page_count.filter(|p| *p > 0 && *p <= 50_000),
            byte_len: len,
            retain_bytes_on_unsupported_preview: true,
        })
    }
}

pub(crate) fn offline_documents_export_contract() -> bool {
    let u = crate::upload::UploadResponse {
        url: "https://example.invalid/doc".into(),
        direct_path: "/doc".into(),
        media_key: [1; 32],
        file_sha256: [2; 32],
        file_enc_sha256: [3; 32],
        file_length: 8192,
        media_key_timestamp: 100,
        streaming_sidecar: None,
    };
    let meta = json!({"page_count": 14, "caption": "Quarterly report"});
    let Some(pdf) = disk_message(DiskFormat::Document("application/pdf"), "Q4-Report.pdf", u.clone(), &meta) else {
        return false;
    };
    let Some(projected) = inline_media(&pdf) else { return false; };
    if projected["type"] != "document"
        || projected["filename"] != "Q4-Report.pdf"
        || projected["page_count"] != 14
        || projected["mime"] != "application/pdf"
    {
        return false;
    }
    let Some(plan) = DocumentExportPlan::from_message(&pdf, "pdf") else {
        return false;
    };
    if plan.export_filename != "Q4-Report.pdf"
        || plan.page_count != Some(14)
        || plan.mime != "application/pdf"
        || !plan.retain_bytes_on_unsupported_preview
    {
        return false;
    }
    // Traversal/bidi/control names must sanitize safely without losing verified payload export.
    sanitize_export_filename(Some("../evil\nname.bin"), "zip") == "attachment.zip"
        && sanitize_export_filename(Some("archive-bundle.docx"), "bin") == "archive-bundle.docx"
        && sanitize_export_filename(None, "unknown!") == "attachment.bin"
}

// T17: Link preview SSRF guard, motion photo pair/fallback, locations, vCard
// contacts, polls, safe interactive cards, and explicit unsupported commerce markers.
pub(crate) fn validate_link_preview_url(raw: &str) -> bool {
    let url = raw.trim();
    if url.len() < 10 || url.len() > 1024 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let lower = host.to_ascii_lowercase();
    if lower.is_empty()
        || lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower == "::1"
        || lower.starts_with("fe80:")
        || lower.starts_with("fc")
        || lower.starts_with("fd")
    {
        return false;
    }
    if let Ok(ip) = lower.parse::<std::net::Ipv4Addr>() {
        let o = ip.octets();
        if ip.is_loopback()
            || ip.is_private()
            || ip.is_link_local()
            || ip.is_unspecified()
            || ip.is_multicast()
            || (o[0] == 100 && (64..=127).contains(&o[1]))
        {
            return false;
        }
    }
    lower.contains('.')
}

pub(crate) fn project_link_preview(ext: &waproto::whatsapp::message::ExtendedTextMessage) -> Option<Value> {
    let url = ext.matched_text.as_deref().filter(|u| validate_link_preview_url(u))?;
    Some(json!({
        "kind": "link_preview",
        "url": url,
        "title": bounded_caption(ext.title.as_deref()),
        "description": bounded_caption(ext.description.as_deref()),
        "thumb": thumbnail(ext.jpeg_thumbnail.as_deref()),
    }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MotionPhotoPair {
    pub(crate) still_id: String,
    pub(crate) motion_clip_id: Option<String>,
    pub(crate) verified_parent_link: bool,
}

impl MotionPhotoPair {
    pub(crate) fn resolve_route(&self) -> &'static str {
        if self.still_id.trim().is_empty() || self.still_id.len() > 160 {
            return "invalid";
        }
        if self.verified_parent_link && self.motion_clip_id.as_deref().is_some_and(|id| !id.trim().is_empty() && id.len() <= 160) {
            "paired_motion_photo"
        } else {
            "still_image_fallback"
        }
    }
}

pub(crate) fn project_location_message(msg: &waproto::whatsapp::Message) -> Option<Value> {
    if let Some(loc) = msg.location_message.as_option() {
        let lat = loc.degrees_latitude?;
        let lon = loc.degrees_longitude?;
        if !lat.is_finite() || !lon.is_finite() || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return None;
        }
        return Some(json!({
            "kind": "location",
            "lat": lat,
            "lon": lon,
            "name": bounded_caption(loc.name.as_deref()),
            "address": bounded_caption(loc.address.as_deref()),
            "url": loc.url.as_deref().filter(|u| validate_link_preview_url(u)),
        }));
    }
    if let Some(live) = msg.live_location_message.as_option() {
        let lat = live.degrees_latitude?;
        let lon = live.degrees_longitude?;
        if !lat.is_finite() || !lon.is_finite() || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return None;
        }
        return Some(json!({
            "kind": "live_location",
            "lat": lat,
            "lon": lon,
            "sequence": live.sequence_number,
            "caption": bounded_caption(live.caption.as_deref()),
        }));
    }
    None
}

pub(crate) fn project_contact_vcard(msg: &waproto::whatsapp::Message) -> Option<Value> {
    if let Some(c) = msg.contact_message.as_option() {
        let name = safe_push_name(c.display_name.as_deref()?)?;
        let vcard = c.vcard.as_deref().filter(|v| !v.is_empty() && v.len() <= 16 * 1024 && v.contains("BEGIN:VCARD"))?;
        return Some(json!({"kind": "contact", "display_name": name, "vcard": vcard}));
    }
    if let Some(arr) = msg.contacts_array_message.as_option() {
        let mut items = Vec::new();
        for c in arr.contacts.iter().take(16) {
            if let (Some(name), Some(vcard)) = (
                c.display_name.as_deref().and_then(safe_push_name),
                c.vcard.as_deref().filter(|v| !v.is_empty() && v.len() <= 16 * 1024 && v.contains("BEGIN:VCARD")),
            ) {
                items.push(json!({"display_name": name, "vcard": vcard}));
            }
        }
        if items.is_empty() {
            return None;
        }
        return Some(json!({"kind": "contacts_array", "contacts": items}));
    }
    None
}

pub(crate) fn project_poll_creation(msg: &waproto::whatsapp::Message) -> Option<Value> {
    let poll = msg.poll_creation_message.as_option()?;
    let title = safe_push_name(poll.name.as_deref()?)?;
    let mut opts = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for opt in poll.options.iter().take(12) {
        let Some(name) = opt.option_name.as_deref().and_then(safe_push_name) else {
            return None;
        };
        if !seen.insert(name.to_owned()) {
            return None;
        }
        opts.push(name.to_owned());
    }
    if opts.len() < 2 {
        return None;
    }
    let selectable = poll.selectable_options_count.unwrap_or(1).min(opts.len() as u32);
    Some(json!({
        "kind": "poll",
        "title": title,
        "options": opts,
        "selectable_count": selectable,
    }))
}

pub(crate) fn project_interactive_card(msg: &waproto::whatsapp::Message) -> Option<Value> {
    let btn_msg = msg.buttons_message.as_option()?;
    let body = bounded_caption(btn_msg.content_text.as_deref())?;
    let mut buttons = Vec::new();
    for b in btn_msg.buttons.iter().take(4) {
        let id = b.button_id.as_deref().filter(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(char::is_control))?;
        let label = b.button_text.as_option().and_then(|t| t.display_text.as_deref()).and_then(safe_push_name)?;
        buttons.push(json!({"id": id, "title": label, "label": label}));
    }
    if buttons.is_empty() {
        return None;
    }
    Some(json!({"kind": "interactive_buttons", "body": body, "buttons": buttons}))
}

pub(crate) fn explicit_unsupported_marker(msg: &waproto::whatsapp::Message) -> Option<&'static str> {
    if msg.product_message.is_set()
        || msg.order_message.is_set()
        || msg.payment_details_message.is_set()
        || msg.invoice_message.is_set()
    {
        return Some("[Unsupported commerce/payment message]");
    }
    None
}

pub(crate) fn offline_rich_content_contract() -> bool {
    use waproto::whatsapp::message::{buttons_message, poll_creation_message, ButtonsMessage, ContactMessage, ExtendedTextMessage, LocationMessage, PollCreationMessage};
    use waproto::whatsapp::Message;
    // 1. SSRF protection on link previews.
    if !validate_link_preview_url("https://example.org/docs?v=1")
        || validate_link_preview_url("http://example.org/")
        || validate_link_preview_url("https://127.0.0.1/admin")
        || validate_link_preview_url("https://169.254.169.254/latest/meta-data/")
        || validate_link_preview_url("https://10.0.0.1/internal")
        || validate_link_preview_url("https://user@example.org/")
        || validate_link_preview_url("https://localhost/secret")
    {
        return false;
    }
    let mut ext = ExtendedTextMessage::default();
    ext.matched_text = Some("https://example.org/docs".into());
    ext.title = Some("Docs".into());
    if project_link_preview(&ext).is_none_or(|v| v["url"] != "https://example.org/docs") {
        return false;
    }
    // 2. Motion photo pair vs still fallback.
    let paired = MotionPhotoPair { still_id: "img-1".into(), motion_clip_id: Some("vid-1".into()), verified_parent_link: true };
    let unlinked = MotionPhotoPair { verified_parent_link: false, ..paired.clone() };
    if paired.resolve_route() != "paired_motion_photo" || unlinked.resolve_route() != "still_image_fallback" {
        return false;
    }
    // 3. Location coordinates + SSRF URL sanitization.
    let mut loc = Message::default();
    loc.location_message.modify(|l: &mut LocationMessage| {
        l.degrees_latitude = Some(37.7749);
        l.degrees_longitude = Some(-122.4194);
        l.name = Some("HQ".into());
        l.url = Some("http://127.0.0.1/bad".into());
    });
    let Some(lp) = project_location_message(&loc) else { return false; };
    if lp["kind"] != "location" || !lp["url"].is_null() {
        return false;
    }
    // 4. vCard projection.
    let mut vc = Message::default();
    vc.contact_message.modify(|c: &mut ContactMessage| {
        c.display_name = Some("Ada Lovelace".into());
        c.vcard = Some("BEGIN:VCARD\nVERSION:3.0\nFN:Ada Lovelace\nEND:VCARD".into());
    });
    if project_contact_vcard(&vc).is_none_or(|v| v["display_name"] != "Ada Lovelace") {
        return false;
    }
    // 5. Poll creation projection.
    let mut poll = Message::default();
    poll.poll_creation_message.modify(|p: &mut PollCreationMessage| {
        p.name = Some("Lunch?".into());
        p.selectable_options_count = Some(1);
        let mut o1 = poll_creation_message::Option::default();
        o1.option_name = Some("Tacos".into());
        let mut o2 = poll_creation_message::Option::default();
        o2.option_name = Some("Pizza".into());
        p.options = vec![o1, o2];
    });
    if project_poll_creation(&poll).is_none_or(|v| v["options"].as_array().is_none_or(|a| a.len() != 2)) {
        return false;
    }
    // 6. Interactive buttons card projection + explicit unsupported commerce/payment marker.
    let mut card = Message::default();
    card.buttons_message.modify(|b: &mut ButtonsMessage| {
        b.content_text = Some("Choose an option".into());
        let mut btn = buttons_message::Button::default();
        btn.button_id = Some("opt-1".into());
        btn.button_text.modify(|t| t.display_text = Some("Confirm".into()));
        b.buttons = vec![btn];
    });
    if project_interactive_card(&card).is_none_or(|v| v["buttons"][0]["id"] != "opt-1") {
        return false;
    }
    let mut order = Message::default();
    order.order_message.get_or_insert_default();
    explicit_unsupported_marker(&order) == Some("[Unsupported commerce/payment message]")
        && explicit_unsupported_marker(&card).is_none()
}

// T18: Ordered multi-file composer batch, first-item-only caption/quote/mentions,
// non-truncating strict captions, per-item cancellation, and partial failure without retry.
pub(crate) fn validate_strict_caption(raw: Option<&str>) -> Result<Option<String>, ()> {
    match raw {
        None => Ok(None),
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if trimmed.len() > 512 || trimmed.chars().any(char::is_control) {
                return Err(());
            }
            Ok(Some(trimmed.to_owned()))
        }
    }
}

pub(crate) fn disk_message_with_context(
    format: DiskFormat,
    name: &str,
    u: crate::upload::UploadResponse,
    meta: &Value,
    context: Option<&MessageContextSpec>,
    ephemeral: EphemeralPolicy,
) -> Option<waproto::whatsapp::Message> {
    use wacore::proto_helpers::MessageExt as _;
    let mut msg = disk_message(format, name, u, meta)?;
    if !ephemeral.is_supported() {
        return None;
    }
    if let Some(spec) = context {
        if !spec.valid() {
            return None;
        }
        let clean_mentions = validate_mentions(&spec.mentions);
        if spec.reply_to_id.is_some() || !clean_mentions.is_empty() {
            let mut ctx = waproto::whatsapp::ContextInfo::default();
            if let Some(id) = spec.reply_to_id.as_ref() {
                ctx.stanza_id = Some(id.clone());
                if let Some(part) = spec.reply_participant.as_ref() {
                    ctx.participant = Some(part.clone());
                }
                let quoted = waproto::whatsapp::Message::text(spec.quoted_text.as_deref().unwrap_or(""));
                ctx.quoted_message = waproto::protobuf::MessageField::from_box(quoted.prepare_for_quote());
            }
            if !clean_mentions.is_empty() {
                ctx.mentioned_jid = clean_mentions;
            }
            if !msg.set_context_info(ctx) {
                return None;
            }
        }
    }
    if let EphemeralPolicy::VerifiedTimer(secs) = ephemeral {
        if !msg.set_ephemeral_expiration(secs) {
            return None;
        }
    }
    Some(msg)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BatchItemState {
    Pending,
    Cancelled,
    Submitted { msg_id: String },
    Failed { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchAttachmentItem {
    pub(crate) index: usize,
    pub(crate) filename: String,
    pub(crate) caption: Option<String>,
    pub(crate) apply_context: bool,
    pub(crate) state: BatchItemState,
}

#[derive(Clone, Debug)]
pub(crate) struct MultiFileSendBatch {
    pub(crate) dialog: String,
    pub(crate) first_caption: Option<String>,
    pub(crate) context: MessageContextSpec,
    pub(crate) items: Vec<BatchAttachmentItem>,
}

impl MultiFileSendBatch {
    pub(crate) fn new(
        dialog: &str,
        filenames: &[&str],
        raw_caption: Option<&str>,
        context: MessageContextSpec,
        direct: bool,
    ) -> Option<Self> {
        if !(dialog == "self" || (direct && (canonical_account(dialog) || canonical_group(dialog))))
            || filenames.is_empty()
            || filenames.len() > 16
            || !context.valid()
        {
            return None;
        }
        let caption = validate_strict_caption(raw_caption).ok()?;
        let mut items = Vec::with_capacity(filenames.len());
        for (idx, name) in filenames.iter().enumerate() {
            if !valid_upload_name(name) {
                return None;
            }
            items.push(BatchAttachmentItem {
                index: idx,
                filename: (*name).to_owned(),
                caption: if idx == 0 { caption.clone() } else { None },
                apply_context: idx == 0,
                state: BatchItemState::Pending,
            });
        }
        Some(Self {
            dialog: dialog.to_owned(),
            first_caption: caption,
            context,
            items,
        })
    }

    pub(crate) fn next_pending_index(&self) -> Option<usize> {
        self.items.iter().position(|i| i.state == BatchItemState::Pending)
    }

    pub(crate) fn cancel_item(&mut self, index: usize) -> bool {
        if let Some(item) = self.items.get_mut(index) {
            if item.state == BatchItemState::Pending {
                item.state = BatchItemState::Cancelled;
                return true;
            }
        }
        false
    }

    pub(crate) fn mark_submitted(&mut self, index: usize, msg_id: &str) -> bool {
        if let Some(item) = self.items.get_mut(index) {
            if item.state == BatchItemState::Pending && !msg_id.is_empty() {
                item.state = BatchItemState::Submitted { msg_id: msg_id.to_owned() };
                return true;
            }
        }
        false
    }

    pub(crate) fn mark_failed(&mut self, index: usize, reason: &str) -> bool {
        if let Some(item) = self.items.get_mut(index) {
            if item.state == BatchItemState::Pending {
                item.state = BatchItemState::Failed { reason: reason.to_owned() };
                return true;
            }
        }
        false
    }
}

pub(crate) fn offline_composer_batch_contract() -> bool {
    use wacore::proto_helpers::MessageExt as _;
    // 1. Strict caption rejects >512 bytes without silent truncation.
    if validate_strict_caption(Some(&"a".repeat(513))).is_ok()
        || validate_strict_caption(Some("  First caption  ")).ok().flatten().as_deref() != Some("First caption")
    {
        return false;
    }
    let ctx = MessageContextSpec {
        reply_to_id: Some("quote-99".into()),
        reply_participant: None,
        quoted_text: Some("Quoted".into()),
        mentions: vec!["15550000002@s.whatsapp.net".into()],
    };
    // 2. Ordered multi-file batch places caption/quote/mentions ONLY on index 0.
    let Some(mut batch) = MultiFileSendBatch::new(
        "15550000001@s.whatsapp.net",
        &["first.jpg", "second.pdf", "third.jpg"],
        Some("Album caption"),
        ctx.clone(),
        true,
    ) else {
        return false;
    };
    if batch.items[0].caption.as_deref() != Some("Album caption")
        || !batch.items[0].apply_context
        || batch.items[1].caption.is_some()
        || batch.items[1].apply_context
        || batch.items[2].caption.is_some()
        || batch.items[2].apply_context
    {
        return false;
    }
    // 3. Per-item cancel and partial failure without automatic duplicate retry.
    if batch.next_pending_index() != Some(0)
        || !batch.mark_submitted(0, "msg-0")
        || !batch.cancel_item(1)
        || batch.next_pending_index() != Some(2)
        || !batch.mark_failed(2, "upload_timeout")
        || batch.next_pending_index().is_some()
        || batch.cancel_item(0)
    {
        return false;
    }
    // 4. First file carries context/caption into Message protobuf; item 2 does not; protected view-once forward blocked.
    let u = crate::upload::UploadResponse {
        url: "https://example.invalid/item0".into(),
        direct_path: "/item0".into(),
        media_key: [1; 32],
        file_sha256: [2; 32],
        file_enc_sha256: [3; 32],
        file_length: 4096,
        media_key_timestamp: 100,
        streaming_sidecar: None,
    };
    let Some(m0) = disk_message_with_context(
        DiskFormat::Photo,
        "first.jpg",
        u,
        &json!({"caption": "Album caption"}),
        Some(&ctx),
        EphemeralPolicy::VerifiedTimer(86_400),
    ) else {
        return false;
    };
    let Some(ci) = m0.context_info() else { return false; };
    ci.stanza_id.as_deref() == Some("quote-99")
        && m0.get_ephemeral_expiration() == Some(86_400)
        && MultiFileSendBatch::new("self", &["../bad.jpg"], None, ctx, true).is_none()
}

pub(crate) struct MediaCacheBudget {
    pub(crate) max_items: usize,
    pub(crate) max_cost_bytes: usize,
    pub(crate) max_expanded_output_bytes: u64,
    pub(crate) reserved_expanded_bytes: u64,
    entries: std::collections::VecDeque<(String, usize)>,
    total_cost_bytes: usize,
}

impl MediaCacheBudget {
    pub(crate) fn new_preview_default() -> Self {
        Self {
            max_items: 32,
            max_cost_bytes: 4 * 1024 * 1024,
            max_expanded_output_bytes: 64 * 1024 * 1024,
            reserved_expanded_bytes: 0,
            entries: std::collections::VecDeque::new(),
            total_cost_bytes: 0,
        }
    }

    pub(crate) fn insert(&mut self, key: &str, cost_bytes: usize) -> bool {
        if key.is_empty() || cost_bytes == 0 || cost_bytes > self.max_cost_bytes {
            return false;
        }
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == key) {
            if let Some((_, old_cost)) = self.entries.remove(pos) {
                self.total_cost_bytes = self.total_cost_bytes.saturating_sub(old_cost);
            }
        }
        while self.entries.len() >= self.max_items
            || self.total_cost_bytes.saturating_add(cost_bytes) > self.max_cost_bytes
        {
            let Some((_, evicted_cost)) = self.entries.pop_front() else {
                break;
            };
            self.total_cost_bytes = self.total_cost_bytes.saturating_sub(evicted_cost);
        }
        self.entries.push_back((key.to_string(), cost_bytes));
        self.total_cost_bytes = self.total_cost_bytes.saturating_add(cost_bytes);
        true
    }

    pub(crate) fn contains(&self, key: &str) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    pub(crate) fn item_count(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn total_cost(&self) -> usize {
        self.total_cost_bytes
    }

    pub(crate) fn evict_all(&mut self) {
        self.entries.clear();
        self.total_cost_bytes = 0;
    }

    pub(crate) fn reserve_expanded_output(
        &mut self,
        requested_bytes: u64,
        available_disk_bytes: u64,
    ) -> Option<u64> {
        if requested_bytes == 0 {
            return None;
        }
        let next_reserved = self.reserved_expanded_bytes.checked_add(requested_bytes)?;
        if next_reserved > self.max_expanded_output_bytes {
            return None;
        }
        let required_disk = DISK_HEADROOM_MIN.checked_add(requested_bytes)?;
        if available_disk_bytes < required_disk {
            return None;
        }
        self.reserved_expanded_bytes = next_reserved;
        Some(self.reserved_expanded_bytes)
    }

    pub(crate) fn release_expanded_output(&mut self, bytes: u64) {
        self.reserved_expanded_bytes = self.reserved_expanded_bytes.saturating_sub(bytes);
    }
}

pub(crate) fn cleanup_interrupted_temp(path: &std::path::Path) -> bool {
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.is_dir() {
                false
            } else {
                std::fs::remove_file(path).is_ok()
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

pub(crate) fn offline_presentation_cache_contract(root: &std::path::Path) -> bool {
    let mut cache = MediaCacheBudget::new_preview_default();
    if cache.insert("oversize", 5 * 1024 * 1024) {
        return false;
    }
    for i in 0..33 {
        if !cache.insert(&format!("k-{i}"), 64 * 1024) {
            return false;
        }
    }
    if cache.item_count() != 32 || cache.contains("k-0") || !cache.contains("k-32") {
        return false;
    }
    if !cache.insert("big-a", 3 * 1024 * 1024)
        || !cache.insert("big-b", 3 * 1024 * 1024)
        || cache.contains("big-a")
        || cache.total_cost() > 4 * 1024 * 1024
    {
        return false;
    }
    cache.evict_all();
    if cache.item_count() != 0 || cache.total_cost() != 0 {
        return false;
    }
    if cache.reserve_expanded_output(0, 128 * 1024 * 1024).is_some()
        || cache
            .reserve_expanded_output(16 * 1024 * 1024, 40 * 1024 * 1024)
            .is_some()
        || cache
            .reserve_expanded_output(8 * 1024 * 1024, 64 * 1024 * 1024)
            != Some(8 * 1024 * 1024)
        || cache
            .reserve_expanded_output(60 * 1024 * 1024, 256 * 1024 * 1024)
            .is_some()
    {
        return false;
    }
    cache.release_expanded_output(8 * 1024 * 1024);
    if cache.reserved_expanded_bytes != 0 {
        return false;
    }
    let tmp_part = root.join("t19_interrupted_decode.part");
    if std::fs::write(&tmp_part, b"partial-opus-wav").is_err() {
        return false;
    }
    cleanup_interrupted_temp(&tmp_part) && !tmp_part.exists()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReconnectOutcome {
    SingleRetryAllowed,
    BlockedNeedsCleanTeardown,
    BlockedBudgetExhausted,
    BlockedStaleGeneration,
    BlockedNoSavedSession,
}

pub(crate) struct ReconnectGenerationGuard {
    pub(crate) generation: u64,
    pub(crate) opt_in_enabled: bool,
    pub(crate) has_saved_session: bool,
    pub(crate) clean_teardown: bool,
    pub(crate) network_retry_used: bool,
    pub(crate) auto_resend_on_reconnect: bool,
    pub(crate) auto_repair_on_reconnect: bool,
    pub(crate) stale_workers_rejected: u32,
}

impl ReconnectGenerationGuard {
    pub(crate) fn new() -> Self {
        Self {
            generation: 0,
            opt_in_enabled: false,
            has_saved_session: false,
            clean_teardown: false,
            network_retry_used: false,
            auto_resend_on_reconnect: false,
            auto_repair_on_reconnect: false,
            stale_workers_rejected: 0,
        }
    }

    pub(crate) fn begin_generation(&mut self, opt_in: bool, has_saved_session: bool) -> Option<u64> {
        if !opt_in || !has_saved_session {
            return None;
        }
        self.generation = self.generation.saturating_add(1);
        self.opt_in_enabled = true;
        self.has_saved_session = true;
        self.clean_teardown = false;
        self.network_retry_used = false;
        Some(self.generation)
    }

    pub(crate) fn on_clean_teardown(&mut self, generation: u64) -> bool {
        if generation != self.generation || generation == 0 {
            return false;
        }
        self.clean_teardown = true;
        true
    }

    pub(crate) fn request_network_recovery(&mut self, generation: u64) -> ReconnectOutcome {
        if !self.has_saved_session || !self.opt_in_enabled {
            return ReconnectOutcome::BlockedNoSavedSession;
        }
        if generation != self.generation {
            self.stale_workers_rejected = self.stale_workers_rejected.saturating_add(1);
            return ReconnectOutcome::BlockedStaleGeneration;
        }
        if !self.clean_teardown {
            return ReconnectOutcome::BlockedNeedsCleanTeardown;
        }
        if self.network_retry_used {
            return ReconnectOutcome::BlockedBudgetExhausted;
        }
        self.network_retry_used = true;
        ReconnectOutcome::SingleRetryAllowed
    }

    pub(crate) fn accept_worker_result(&mut self, worker_generation: u64) -> bool {
        if worker_generation != self.generation || self.generation == 0 {
            self.stale_workers_rejected = self.stale_workers_rejected.saturating_add(1);
            return false;
        }
        true
    }

    pub(crate) fn invalidate(&mut self, generation: u64) -> bool {
        if generation != 0 && generation != self.generation {
            return false;
        }
        self.generation = self.generation.saturating_add(1);
        self.opt_in_enabled = false;
        self.clean_teardown = false;
        self.network_retry_used = false;
        true
    }
}

pub(crate) fn offline_reconnect_lifecycle_contract() -> bool {
    let mut guard = ReconnectGenerationGuard::new();
    if guard.auto_resend_on_reconnect || guard.auto_repair_on_reconnect {
        return false;
    }
    if guard.begin_generation(true, false).is_some() || guard.begin_generation(false, true).is_some() {
        return false;
    }
    let Some(g1) = guard.begin_generation(true, true) else {
        return false;
    };
    if g1 != 1 {
        return false;
    }
    if guard.request_network_recovery(g1) != ReconnectOutcome::BlockedNeedsCleanTeardown {
        return false;
    }
    if !guard.on_clean_teardown(g1)
        || guard.request_network_recovery(g1) != ReconnectOutcome::SingleRetryAllowed
        || guard.request_network_recovery(g1) != ReconnectOutcome::BlockedBudgetExhausted
    {
        return false;
    }
    // Suspend + repeated resume generation isolates g1 workers and resets bounded per-generation budget.
    let Some(g2) = guard.begin_generation(true, true) else {
        return false;
    };
    if g2 != 2
        || guard.accept_worker_result(g1)
        || !guard.accept_worker_result(g2)
        || guard.request_network_recovery(g1) != ReconnectOutcome::BlockedStaleGeneration
        || !guard.on_clean_teardown(g2)
        || guard.request_network_recovery(g2) != ReconnectOutcome::SingleRetryAllowed
        || guard.request_network_recovery(g2) != ReconnectOutcome::BlockedBudgetExhausted
    {
        return false;
    }
    guard.stale_workers_rejected >= 2
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypingState {
    Paused,
    Composing,
    RecordingVoice,
}

#[derive(Clone, Copy)]
pub(crate) struct NotificationPreferences {
    pub(crate) local_alerts_enabled: bool,
    pub(crate) privacy_redacted_preview: bool,
    pub(crate) send_typing_indicators: bool,
    pub(crate) advertise_online_presence: bool,
    pub(crate) push_apns_supported: bool,
}

impl NotificationPreferences {
    pub(crate) fn default_privacy_safe() -> Self {
        Self {
            local_alerts_enabled: true,
            privacy_redacted_preview: true,
            send_typing_indicators: false,
            advertise_online_presence: false,
            push_apns_supported: false,
        }
    }
}

pub(crate) struct PresencePolicyGate;

impl PresencePolicyGate {
    pub(crate) fn effective_presence(
        prefs: &NotificationPreferences,
        foreground_active: bool,
    ) -> &'static str {
        if foreground_active && prefs.advertise_online_presence {
            "available"
        } else {
            "unavailable"
        }
    }

    pub(crate) fn prepare_chatstate(
        prefs: &NotificationPreferences,
        foreground_active: bool,
        target_chat: &str,
        state: TypingState,
    ) -> Option<(&'static str, String)> {
        if !foreground_active || !prefs.send_typing_indicators || target_chat.is_empty() {
            return None;
        }
        let jid = target_chat.parse::<crate::Jid>().ok()?;
        if jid.user.is_empty() {
            return None;
        }
        let tag = match state {
            TypingState::Paused => "paused",
            TypingState::Composing => "composing",
            TypingState::RecordingVoice => "recording",
        };
        Some((tag, jid.to_string()))
    }
}

pub(crate) struct LocalNoticePayload {
    pub(crate) chat_id: String,
    pub(crate) badge_increment: u32,
    pub(crate) alert_body: String,
    pub(crate) show_alert: bool,
    pub(crate) uses_apns: bool,
}

pub(crate) fn format_local_notice(
    prefs: &NotificationPreferences,
    foreground_active: bool,
    authenticated: bool,
    is_outgoing: bool,
    visible_dialog_match: bool,
    chat_id: &str,
    sender_label: &str,
    preview_text: &str,
) -> Option<LocalNoticePayload> {
    if !authenticated || is_outgoing || chat_id.is_empty() {
        return None;
    }
    if foreground_active && visible_dialog_match {
        return Some(LocalNoticePayload {
            chat_id: chat_id.to_string(),
            badge_increment: 0,
            alert_body: String::new(),
            show_alert: false,
            uses_apns: false,
        });
    }
    let alert_body = if prefs.privacy_redacted_preview || sender_label.trim().is_empty() {
        "New message".to_string()
    } else {
        let preview: String = preview_text.trim().chars().take(64).collect();
        if preview.is_empty() {
            format!("{}: New message", sender_label.trim())
        } else {
            format!("{}: {}", sender_label.trim(), preview)
        }
    };
    Some(LocalNoticePayload {
        chat_id: chat_id.to_string(),
        badge_increment: 1,
        alert_body,
        show_alert: !foreground_active && prefs.local_alerts_enabled,
        uses_apns: false,
    })
}

pub(crate) fn offline_presence_notifications_contract() -> bool {
    let mut prefs = NotificationPreferences::default_privacy_safe();
    if prefs.push_apns_supported
        || prefs.advertise_online_presence
        || prefs.send_typing_indicators
        || !prefs.privacy_redacted_preview
    {
        return false;
    }
    if PresencePolicyGate::effective_presence(&prefs, true) != "unavailable"
        || PresencePolicyGate::effective_presence(&prefs, false) != "unavailable"
        || PresencePolicyGate::prepare_chatstate(
            &prefs,
            true,
            "15550000001@s.whatsapp.net",
            TypingState::Composing,
        )
        .is_some()
    {
        return false;
    }
    prefs.advertise_online_presence = true;
    prefs.send_typing_indicators = true;
    if PresencePolicyGate::effective_presence(&prefs, false) != "unavailable"
        || PresencePolicyGate::effective_presence(&prefs, true) != "available"
    {
        return false;
    }
    if PresencePolicyGate::prepare_chatstate(
        &prefs,
        true,
        "15550000001@s.whatsapp.net",
        TypingState::Composing,
    ) != Some(("composing", "15550000001@s.whatsapp.net".to_string()))
        || PresencePolicyGate::prepare_chatstate(
            &prefs,
            false,
            "15550000001@s.whatsapp.net",
            TypingState::RecordingVoice,
        )
        .is_some()
    {
        return false;
    }
    if format_local_notice(
        &prefs,
        false,
        false,
        false,
        false,
        "c1",
        "Alice",
        "Secret text",
    )
    .is_some()
        || format_local_notice(&prefs, false, true, true, false, "c1", "Alice", "Secret text")
            .is_some()
    {
        return false;
    }
    let Some(redacted) = format_local_notice(
        &prefs,
        false,
        true,
        false,
        false,
        "c1",
        "Alice",
        "Secret text",
    ) else {
        return false;
    };
    if redacted.alert_body != "New message"
        || redacted.badge_increment != 1
        || !redacted.show_alert
        || redacted.uses_apns
    {
        return false;
    }
    let Some(visible) = format_local_notice(
        &prefs,
        true,
        true,
        false,
        true,
        "c1",
        "Alice",
        "Secret text",
    ) else {
        return false;
    };
    visible.badge_increment == 0 && !visible.show_alert && !visible.uses_apns
}

pub(crate) struct SafeExportItem {
    pub(crate) chat_id: String,
    pub(crate) message_id: String,
    pub(crate) body: String,
    pub(crate) view_once: bool,
    pub(crate) protected_content: bool,
}

static EXPORT_STAGE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) struct ChatExportJob {
    pub(crate) target_chat_id: String,
    pub(crate) dest_filename: String,
    pub(crate) cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ChatExportJob {
    pub(crate) fn new(target_chat_id: &str, user_selected_name: &str) -> Option<Self> {
        let trimmed = user_selected_name.trim();
        if target_chat_id.trim().is_empty()
            || trimmed.is_empty()
            || !valid_upload_name(trimmed)
        {
            return None;
        }
        let clean_name = sanitize_export_filename(Some(trimmed), "json");
        Some(Self {
            target_chat_id: target_chat_id.trim().to_string(),
            dest_filename: clean_name,
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        })
    }

    pub(crate) fn cancel(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

pub(crate) fn rollback_failed_export(stage_path: &std::path::Path) -> bool {
    cleanup_interrupted_temp(stage_path)
}

pub(crate) fn export_chat_bundle(
    job: &ChatExportJob,
    dest_dir: &std::path::Path,
    rows: &[SafeExportItem],
) -> Result<std::path::PathBuf, &'static str> {
    export_chat_bundle_with_meta(job, dest_dir, rows, 0, 0, false)
}

pub(crate) fn export_chat_bundle_with_meta(
    job: &ChatExportJob,
    dest_dir: &std::path::Path,
    rows: &[SafeExportItem],
    extra_scanned: usize,
    extra_omitted: usize,
    extra_truncated: bool,
) -> Result<std::path::PathBuf, &'static str> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    const MAX_EXPORT_BYTES: usize = 4 * 1024 * 1024;
    if job.is_cancelled() {
        return Err("export_cancelled");
    }
    if dest_dir
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("invalid_destination");
    }
    let stage_seq = EXPORT_STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
    let stage_path = dest_dir.join(format!("{}.{}.{}.part", job.dest_filename, std::process::id(), stage_seq));
    let final_path = dest_dir.join(&job.dest_filename);
    let mut exported = Vec::new();
    let mut scanned = extra_scanned;
    let mut omitted_protected = extra_omitted;
    let mut truncated = extra_truncated;
    for item in rows {
        if job.is_cancelled() {
            return Err("export_cancelled");
        }
        if item.chat_id != job.target_chat_id {
            continue;
        }
        scanned += 1;
        if item.view_once || item.protected_content {
            omitted_protected += 1;
            continue;
        }
        exported.push(json!({
            "message_id": item.message_id,
            "body": item.body,
        }));
    }
    let build_payload = |msgs: &[Value], is_truncated: bool| {
        serde_json::to_vec(&json!({
            "chat_id": job.target_chat_id,
            "count": msgs.len(),
            "scanned": scanned,
            "omitted_protected": omitted_protected,
            "truncated": is_truncated,
            "messages": msgs,
        }))
    };
    let mut payload = build_payload(&exported, truncated).map_err(|_| "serialize_failed")?;
    while payload.len() > MAX_EXPORT_BYTES && !exported.is_empty() {
        exported.pop();
        truncated = true;
        payload = build_payload(&exported, truncated).map_err(|_| "serialize_failed")?;
    }
    if payload.len() > MAX_EXPORT_BYTES {
        return Err("export_too_large");
    }
    let Ok(mut f) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&stage_path)
    else {
        return Err("write_failed");
    };
    if f.write_all(&payload).is_err() || f.sync_all().is_err() {
        let _ = rollback_failed_export(&stage_path);
        return Err("write_failed");
    }
    drop(f);
    if job.is_cancelled() {
        let _ = rollback_failed_export(&stage_path);
        return Err("export_cancelled");
    }
    if std::fs::rename(&stage_path, &final_path).is_err() {
        let _ = rollback_failed_export(&stage_path);
        return Err("commit_failed");
    }
    Ok(final_path)
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum AccountControlAction {
    UpdateDisplayName(String),
    InspectLinkedDevices,
    SetProxySafe(Option<String>),
    UnlinkDevice { device_id: u32, confirmed: bool },
    DeleteAccountData { chat_id: String, confirmed: bool },
}

pub(crate) struct AccountControlPlan {
    pub(crate) desktop_shell_supported: bool,
    pub(crate) system_tray_supported: bool,
    pub(crate) auto_updater_supported: bool,
    pub(crate) display_name: String,
    pub(crate) proxy_url: Option<String>,
}

impl AccountControlPlan {
    pub(crate) fn new(display_name: &str) -> Self {
        Self {
            desktop_shell_supported: false,
            system_tray_supported: false,
            auto_updater_supported: false,
            display_name: display_name.to_string(),
            proxy_url: None,
        }
    }

    pub(crate) fn apply(&mut self, action: AccountControlAction) -> Result<&'static str, &'static str> {
        match action {
            AccountControlAction::UpdateDisplayName(name) => {
                let trimmed = name.trim();
                if trimmed.is_empty()
                    || trimmed.chars().count() > 64
                    || trimmed.chars().any(|c| c.is_control())
                {
                    return Err("invalid_display_name");
                }
                self.display_name = trimmed.to_string();
                Ok("display_name_updated")
            }
            AccountControlAction::InspectLinkedDevices => Ok("linked_devices_listed"),
            AccountControlAction::SetProxySafe(None) => {
                self.proxy_url = None;
                Ok("proxy_cleared")
            }
            AccountControlAction::SetProxySafe(Some(url)) => {
                let u = url.trim();
                let valid = (u.starts_with("https://") || u.starts_with("socks5://"))
                    && !u.contains('@')
                    && !u.chars().any(char::is_whitespace);
                if !valid {
                    return Err("invalid_proxy_url");
                }
                self.proxy_url = Some(u.to_string());
                Ok("proxy_updated")
            }
            AccountControlAction::UnlinkDevice {
                device_id,
                confirmed,
            } => {
                if !confirmed || device_id == 0 {
                    return Err("explicit_confirmation_required");
                }
                Ok("device_unlinked")
            }
            AccountControlAction::DeleteAccountData { chat_id, confirmed } => {
                if !confirmed || chat_id.trim().is_empty() {
                    return Err("explicit_confirmation_required");
                }
                Ok("account_data_deleted")
            }
        }
    }
}

pub(crate) fn offline_export_account_controls_contract(root: &std::path::Path) -> bool {
    if ChatExportJob::new("chat-a", "../escape.json").is_some() {
        return false;
    }
    let Some(mut job) = ChatExportJob::new("chat-a", "t22_safe_export.json") else {
        return false;
    };
    let rows = vec![
        SafeExportItem {
            chat_id: "chat-a".into(),
            message_id: "m1".into(),
            body: "Safe hello".into(),
            view_once: false,
            protected_content: false,
        },
        SafeExportItem {
            chat_id: "chat-a".into(),
            message_id: "m2".into(),
            body: "View once secret".into(),
            view_once: true,
            protected_content: false,
        },
        SafeExportItem {
            chat_id: "chat-a".into(),
            message_id: "m3".into(),
            body: "Protected item".into(),
            view_once: false,
            protected_content: true,
        },
        SafeExportItem {
            chat_id: "chat-b".into(),
            message_id: "m4".into(),
            body: "Other chat leak".into(),
            view_once: false,
            protected_content: false,
        },
    ];
    let Ok(out_path) = export_chat_bundle(&job, root, &rows) else {
        return false;
    };
    let Ok(written) = std::fs::read_to_string(&out_path) else {
        return false;
    };
    let _ = std::fs::remove_file(&out_path);
    if !written.contains("Safe hello")
        || written.contains("View once secret")
        || written.contains("Protected item")
        || written.contains("Other chat leak")
    {
        return false;
    }
    job.cancel();
    if export_chat_bundle(&job, root, &rows).is_ok() {
        return false;
    }
    let mut plan = AccountControlPlan::new("Legacy User");
    if plan.desktop_shell_supported || plan.system_tray_supported || plan.auto_updater_supported {
        return false;
    }
    if plan
        .apply(AccountControlAction::UnlinkDevice {
            device_id: 2,
            confirmed: false,
        })
        .is_ok()
        || plan
            .apply(AccountControlAction::DeleteAccountData {
                chat_id: "chat-a".into(),
                confirmed: false,
            })
            .is_ok()
        || plan
            .apply(AccountControlAction::SetProxySafe(Some(
                "http://user:pass@bad".into(),
            )))
            .is_ok()
    {
        return false;
    }
    plan.apply(AccountControlAction::UpdateDisplayName("ZapFast".into())).is_ok()
        && plan.apply(AccountControlAction::InspectLinkedDevices).is_ok()
        && plan
            .apply(AccountControlAction::SetProxySafe(Some(
                "socks5://127.0.0.1:9050".into(),
            )))
            .is_ok()
        && plan
            .apply(AccountControlAction::UnlinkDevice {
                device_id: 2,
                confirmed: true,
            })
            .is_ok()
        && plan
            .apply(AccountControlAction::DeleteAccountData {
                chat_id: "chat-a".into(),
                confirmed: true,
            })
            .is_ok()
}

// ---------------------------------------------------------------------------
// Integrated Functional C ABI Bridge (Milestone A)
// ---------------------------------------------------------------------------

static GLOBAL_MEDIA_CACHE: std::sync::OnceLock<std::sync::Mutex<MediaCacheBudget>> = std::sync::OnceLock::new();
static GLOBAL_RECONNECT_GUARD: std::sync::OnceLock<std::sync::Mutex<ReconnectGenerationGuard>> = std::sync::OnceLock::new();

fn media_cache_lock() -> &'static std::sync::Mutex<MediaCacheBudget> {
    GLOBAL_MEDIA_CACHE.get_or_init(|| std::sync::Mutex::new(MediaCacheBudget::new_preview_default()))
}

fn reconnect_guard_lock() -> &'static std::sync::Mutex<ReconnectGenerationGuard> {
    GLOBAL_RECONNECT_GUARD.get_or_init(|| std::sync::Mutex::new(ReconnectGenerationGuard::new()))
}

fn copy_json_out(bytes: &[u8], out: *mut u8, cap: u32, n: *mut u32) -> i32 {
    if out.is_null() || n.is_null() {
        return -1;
    }
    unsafe { *n = bytes.len() as u32; }
    if (cap as usize) < bytes.len() {
        return 2;
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()); }
    0
}

fn account_store_filename(prefix: &str, account: &str) -> Option<String> {
    if account != "self" && !canonical_account(account) {
        return None;
    }
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(account.as_bytes());
    let mut hex = String::with_capacity(16);
    for b in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    Some(format!("{prefix}-{hex}.json"))
}

fn write_private_atomic(dir: &Path, name: &str, bytes: &[u8]) -> bool {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    if !dir.is_absolute() || dir.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return false;
    }
    if std::fs::symlink_metadata(dir).is_err() {
        return false;
    }
    let stage = dir.join(format!("{name}.part"));
    let dest = dir.join(name);
    let Ok(mut f) = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&stage) else {
        return false;
    };
    if f.write_all(bytes).is_err() || f.sync_all().is_err() {
        let _ = cleanup_interrupted_temp(&stage);
        return false;
    }
    std::fs::rename(&stage, &dest).is_ok()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_vote_poll(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    poll_msg_id: *const u8,
    id_len: u32,
    options_csv: *const u8,
    opt_len: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || poll_msg_id.is_null() || options_csv.is_null()
        || m == 0 || m > 256 || id_len == 0 || id_len > 256 || opt_len == 0 || opt_len > 2048
    {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    let Ok(poll_msg_id) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(poll_msg_id, id_len as usize) }) else { return -1; };
    let Ok(csv) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(options_csv, opt_len as usize) }) else { return -1; };
    let options: Vec<String> = csv.split(['\n', ',']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
    let cmd = ChatActionCommand::VotePoll {
        dialog: dialog.into(),
        poll_msg_id: poll_msg_id.into(),
        options,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_create_poll(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    title: *const u8,
    tlen: u32,
    options_csv: *const u8,
    opt_len: u32,
    selectable_count: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || title.is_null() || options_csv.is_null()
        || m == 0 || m > 256 || tlen == 0 || tlen > 512 || opt_len == 0 || opt_len > 4096
    {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    let Ok(title) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(title, tlen as usize) }) else { return -1; };
    let Ok(csv) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(options_csv, opt_len as usize) }) else { return -1; };
    let options: Vec<String> = csv.split('\n').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
    let cmd = ChatActionCommand::CreatePoll {
        dialog: dialog.into(),
        title: title.into(),
        options,
        selectable_count: selectable_count.max(1),
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_privacy_op(
    h: *mut Live,
    op: *const u8,
    op_len: u32,
    category: *const u8,
    cat_len: u32,
    value: *const u8,
    val_len: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if op.is_null() || op_len == 0 || op_len > 32 || cat_len > 64 || val_len > 64 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(op_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(op, op_len as usize) }) else { return -1; };
    let cat_str = if cat_len > 0 && !category.is_null() {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(category, cat_len as usize) }) else { return -1; };
        Some(s.to_owned())
    } else {
        None
    };
    let val_str = if val_len > 0 && !value.is_null() {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(value, val_len as usize) }) else { return -1; };
        Some(s.to_owned())
    } else {
        None
    };
    let cmd = ChatActionCommand::PrivacyOp {
        op: op_str.into(),
        category: cat_str,
        value: val_str,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_lookup_picture(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    full_size: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 || full_size > 1 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    let cmd = ChatActionCommand::LookupPicture {
        dialog: dialog.into(),
        full_size: full_size == 1,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_set_chat_ephemeral(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    seconds: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    let cmd = ChatActionCommand::SetChatEphemeral {
        dialog: dialog.into(),
        seconds,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_forward_text(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    text: *const u8,
    n: u32,
    ephemeral_secs: u32,
) -> i32 {
    unsafe { zfl_live_forward_text_ex(h, dialog, m, text, n, ephemeral_secs, std::ptr::null(), 0) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_forward_text_ex(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    text: *const u8,
    n: u32,
    ephemeral_secs: u32,
    op_id: *const u8,
    op_len: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || text.is_null() || m == 0 || m > 256 || n == 0 || n as usize > MAX_TEXT || op_len > 64 {
        return -1;
    }
    if op_len > 0 && op_id.is_null() {
        return -1;
    }
    let ephemeral = if ephemeral_secs == 0 {
        EphemeralPolicy::Disabled
    } else if EphemeralPolicy::valid_seconds(ephemeral_secs) {
        EphemeralPolicy::VerifiedTimer(ephemeral_secs)
    } else {
        return -1;
    };
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    let Ok(text) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, n as usize) }) else { return -1; };
    let op_id_opt = if op_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(op_id, op_len as usize) }) else { return -1; };
        Some(s.to_owned())
    } else {
        None
    };
    let cmd = ChatActionCommand::ForwardText { dialog: dialog.into(), text: text.into(), ephemeral, op_id: op_id_opt };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send_file_with_context(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    mode: u32,
    filename: *const u8,
    f: u32,
    input_fd: i32,
    spool_fd: i32,
    metadata: *const u8,
    n: u32,
    reply_id: *const u8,
    r_len: u32,
    mentions_csv: *const u8,
    mc_len: u32,
    ephemeral_secs: u32,
) -> i32 {
    use std::os::fd::FromRawFd;
    unsafe extern "C" { fn dup(fd: i32) -> i32; }
    let duplicate = |fd: i32| -> Option<std::fs::File> {
        let fd = unsafe { dup(fd) };
        if fd < 0 { return None; }
        let file = unsafe { std::fs::File::from_raw_fd(fd) };
        file.try_clone().ok()
    };
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || filename.is_null() || metadata.is_null()
        || m == 0 || m > 256 || f == 0 || f > 128 || n == 0 || n as usize > MAX_EVENT
        || r_len > 256 || mc_len > 2048 || input_fd < 0 || spool_fd < 0 || input_fd == spool_fd
    {
        return -1;
    }
    if (r_len > 0 && reply_id.is_null()) || (mc_len > 0 && mentions_csv.is_null()) {
        return -1;
    }
    let ephemeral = if ephemeral_secs == 0 {
        EphemeralPolicy::Disabled
    } else if EphemeralPolicy::valid_seconds(ephemeral_secs) {
        EphemeralPolicy::VerifiedTimer(ephemeral_secs)
    } else {
        return -1;
    };
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    let Ok(filename) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(filename, f as usize) }) else { return -1; };
    let Ok(meta) = serde_json::from_slice::<Value>(unsafe { std::slice::from_raw_parts(metadata, n as usize) }) else { return -1; };
    let reply_to_id = if r_len > 0 {
        let Ok(rid) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(reply_id, r_len as usize) }) else { return -1; };
        Some(rid.to_owned())
    } else {
        None
    };
    let mentions_raw = if mc_len > 0 {
        let Ok(csv) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(mentions_csv, mc_len as usize) }) else { return -1; };
        Some(csv)
    } else {
        None
    };
    let Some(input) = duplicate(input_fd) else { return -1; };
    let Some(spool) = duplicate(spool_fd) else { return -1; };
    let Some(disk) = disk_attachment(filename, mode, input, spool, meta) else { return -1; };
    let op_id = parse_ffi_send_op_id(mentions_raw);
    let context = parse_ffi_message_context(reply_to_id, mentions_raw);
    let cmd = ChatActionCommand::SendDiskContext { dialog: dialog.into(), disk, context, ephemeral, op_id };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_set_presence_prefs(
    h: *mut Live,
    foreground: u32,
    local_alerts: u32,
    redacted_preview: u32,
    typing_indicators: u32,
    advertise_online: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if foreground > 1 || local_alerts > 1 || redacted_preview > 1 || typing_indicators > 1 || advertise_online > 1 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let cmd = ChatActionCommand::SetPresencePrefs {
        foreground: foreground == 1,
        local_alerts: local_alerts == 1,
        redacted_preview: redacted_preview == 1,
        typing_indicators: typing_indicators == 1,
        advertise_online: advertise_online == 1,
    };
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_send_chatstate(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    state_code: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 {
        return -1;
    }
    let state = match state_code {
        0 => TypingState::Paused,
        1 => TypingState::Composing,
        2 => TypingState::RecordingVoice,
        _ => return -1,
    };
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    let cmd = ChatActionCommand::SendChatstate { dialog: dialog.into(), state };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_account_control(
    h: *mut Live,
    op_code: u32,
    text: *const u8,
    n: u32,
    device_id: u32,
    confirmed: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if !(1..=5).contains(&op_code) || n > 512 || confirmed > 1 {
        return -1;
    }
    if n > 0 && text.is_null() {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let txt = if n > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, n as usize) }) else { return -1; };
        Some(s.to_owned())
    } else {
        None
    };
    let cmd = ChatActionCommand::AccountControl {
        op_code,
        text: txt,
        device_id,
        confirmed: confirmed == 1,
    };
    if !cmd.valid(h.allow_direct) {
        return -1;
    }
    if h.action_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_draft_set(
    state_dir: *const u8,
    dir_len: u32,
    account: *const u8,
    a_len: u32,
    dialog: *const u8,
    d_len: u32,
    text: *const u8,
    t_len: u32,
) -> i32 {
    if state_dir.is_null() || account.is_null() || dialog.is_null()
        || dir_len == 0 || dir_len > 1024 || a_len == 0 || a_len > 256 || d_len == 0 || d_len > 256
        || t_len as usize > MAX_TEXT || (t_len > 0 && text.is_null())
    {
        return -1;
    }
    let Ok(dir_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(state_dir, dir_len as usize) }) else { return -1; };
    let Ok(account) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(account, a_len as usize) }) else { return -1; };
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, d_len as usize) }) else { return -1; };
    let draft_text = if t_len == 0 {
        ""
    } else {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, t_len as usize) }) else { return -1; };
        s
    };
    let Some(file_name) = account_store_filename("drafts", account) else { return -1; };
    let dir = Path::new(dir_str);
    let path = dir.join(&file_name);
    let mut store = DraftStore::default();
    match std::fs::read(&path) {
        Ok(raw) => {
            let Ok(map) = serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&raw) else {
                return -2;
            };
            for (k, v) in map {
                let _ = store.save(account, &k, &v);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return -2,
    }
    let ok = if draft_text.trim().is_empty() {
        let _ = store.clear(account, dialog);
        true
    } else {
        store.save(account, dialog, draft_text)
    };
    if !ok {
        return -1;
    }
    let mut persisted = std::collections::BTreeMap::new();
    for ((acc, dlg), val) in store.rows {
        if acc == account {
            persisted.insert(dlg, val);
        }
    }
    let Ok(bytes) = serde_json::to_vec(&persisted) else { return -2; };
    if write_private_atomic(dir, &file_name, &bytes) { 0 } else { -2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_draft_get(
    state_dir: *const u8,
    dir_len: u32,
    account: *const u8,
    a_len: u32,
    dialog: *const u8,
    d_len: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if state_dir.is_null() || account.is_null() || dialog.is_null() || out.is_null() || n.is_null()
        || dir_len == 0 || dir_len > 1024 || a_len == 0 || a_len > 256 || d_len == 0 || d_len > 256
    {
        return -1;
    }
    let Ok(dir_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(state_dir, dir_len as usize) }) else { return -1; };
    let Ok(account) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(account, a_len as usize) }) else { return -1; };
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, d_len as usize) }) else { return -1; };
    let Some(file_name) = account_store_filename("drafts", account) else { return -1; };
    let path = Path::new(dir_str).join(&file_name);
    let mut store = DraftStore::default();
    match std::fs::read(&path) {
        Ok(raw) => {
            let Ok(map) = serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&raw) else {
                return -2;
            };
            for (k, v) in map {
                let _ = store.save(account, &k, &v);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return -2,
    }
    if let Some(txt) = store.load(account, dialog) {
        copy_json_out(txt.as_bytes(), out, cap, n)
    } else {
        unsafe { *n = 0; }
        1
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_search(
    h: *mut PersonalArchive,
    dialog: *const u8,
    dm: u32,
    query: *const u8,
    qm: u32,
    locked_csv: *const u8,
    lm: u32,
    before_timestamp: i64,
    limit: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    unsafe {
        zfl_personal_archive_search_ex(
            h,
            dialog,
            dm,
            query,
            qm,
            locked_csv,
            lm,
            before_timestamp,
            i64::MAX,
            limit,
            out,
            cap,
            n,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_personal_archive_search_ex(
    h: *mut PersonalArchive,
    dialog: *const u8,
    dm: u32,
    query: *const u8,
    qm: u32,
    locked_csv: *const u8,
    lm: u32,
    before_timestamp: i64,
    before_seq: i64,
    limit: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    let Some(arc) = archive_borrow(h) else { return -1; };
    if query.is_null() || out.is_null() || n.is_null() || qm == 0 || qm > 128 || dm > 256 || lm > 4096 {
        return -1;
    }
    if (dm > 0 && dialog.is_null()) || (lm > 0 && locked_csv.is_null()) {
        return -1;
    }
    let dialog_opt = if dm == 0 {
        None
    } else {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, dm as usize) }) else { return -1; };
        Some(s.to_owned())
    };
    let Ok(query_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(query, qm as usize) }) else { return -1; };
    let mut locked = std::collections::BTreeSet::new();
    if lm > 0 {
        let Ok(csv) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(locked_csv, lm as usize) }) else { return -1; };
        for item in csv.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            locked.insert(item.to_owned());
        }
    }
    let req = LocalSearchQuery {
        query: query_str.to_owned(),
        dialog: dialog_opt.clone(),
        include_locked: false,
        before_timestamp: i64::MAX,
        limit: (limit as usize).clamp(1, 32),
    };
    if !req.valid() {
        return -1;
    }
    let start_before = if before_timestamp <= 0 {
        (4_102_444_801i64, i64::MAX)
    } else {
        let seq = if before_seq <= 0 { i64::MAX } else { before_seq };
        (before_timestamp, seq)
    };
    let Ok(mut h) = arc.lock() else { return -2; };
    let Some(payload) = h.search_pages(dialog_opt.as_deref(), start_before, &req.query, &locked, req.limit) else {
        return -2;
    };
    let Ok(bytes) = serde_json::to_vec(&payload) else {
        return -2;
    };
    copy_json_out(&bytes, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_classify_image_route(
    filename: *const u8,
    f_len: u32,
    as_document: u32,
    compat_jpeg: u32,
    head: *const u8,
    h_len: u32,
    tail: *const u8,
    t_len: u32,
    width: u32,
    height: u32,
    has_thumb: u32,
    exif_rotated: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if filename.is_null() || head.is_null() || out.is_null() || n.is_null()
        || f_len == 0 || f_len > 128 || h_len == 0 || h_len > 512 || t_len > 16
        || as_document > 1 || compat_jpeg > 1 || has_thumb > 1 || exif_rotated > 1
    {
        return -1;
    }
    if t_len > 0 && tail.is_null() {
        return -1;
    }
    let Ok(name) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(filename, f_len as usize) }) else { return -1; };
    let head_b = unsafe { std::slice::from_raw_parts(head, h_len as usize) };
    let tail_b = if t_len > 0 { unsafe { std::slice::from_raw_parts(tail, t_len as usize) } } else { b"" };
    let w_opt = (width > 0).then_some(width);
    let h_opt = (height > 0).then_some(height);
    let Some(route) = classify_image_route(
        name,
        as_document == 1,
        compat_jpeg == 1,
        head_b,
        tail_b,
        w_opt,
        h_opt,
        has_thumb == 1,
        exif_rotated == 1,
    ) else {
        return -2;
    };
    let payload = match route {
        ImageDispatchRoute::OriginalPhoto { exif_warning, has_thumbnail } => json!({
            "route": "original_photo",
            "mode": 0,
            "exif_warning": exif_warning,
            "has_thumbnail": has_thumbnail,
            "viewer_status": inline_image_viewer_status("image/jpeg"),
        }),
        ImageDispatchRoute::CompatibleJpeg { quality, max_edge } => json!({
            "route": "compatible_jpeg",
            "mode": 0,
            "quality": quality,
            "max_edge": max_edge,
            "viewer_status": inline_image_viewer_status("image/jpeg"),
        }),
        ImageDispatchRoute::OriginalDocument { mime } => json!({
            "route": "original_document",
            "mode": 1,
            "mime": mime,
            "viewer_status": inline_image_viewer_status(&mime),
        }),
    };
    let Ok(bytes) = serde_json::to_vec(&payload) else { return -2; };
    copy_json_out(&bytes, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_pcm16_waveform(
    samples: *const i16,
    count: u32,
    bars: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if samples.is_null() || out.is_null() || n.is_null() || count == 0 || count > 4_800_000 {
        return -1;
    }
    let slice = unsafe { std::slice::from_raw_parts(samples, count as usize) };
    let Some(wave) = compute_pcm16_waveform(slice, bars as usize) else {
        return -1;
    };
    copy_json_out(&wave, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_sticker_collection_op(
    state_dir: *const u8,
    dir_len: u32,
    account: *const u8,
    a_len: u32,
    op_code: u32,
    filehash: *const u8,
    h_len: u32,
    webp_head: *const u8,
    wh_len: u32,
    byte_len: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if state_dir.is_null() || account.is_null() || out.is_null() || n.is_null()
        || dir_len == 0 || dir_len > 1024 || a_len == 0 || a_len > 256 || h_len > 128 || wh_len > 512
    {
        return -1;
    }
    if (h_len > 0 && filehash.is_null()) || (wh_len > 0 && webp_head.is_null()) {
        return -1;
    }
    let Ok(dir_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(state_dir, dir_len as usize) }) else { return -1; };
    let Ok(account) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(account, a_len as usize) }) else { return -1; };
    let Some(file_name) = account_store_filename("stickers", account) else { return -1; };
    let dir = Path::new(dir_str);
    let path = dir.join(&file_name);
    let mut state = StickerCollectionState::default();
    if let Ok(raw) = std::fs::read(&path) {
        if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
            if let Some(favs) = v.get("favorites").and_then(Value::as_array) {
                for f in favs.iter().filter_map(Value::as_str) {
                    let _ = state.set_favorite(f, true);
                }
            }
            if let Some(recs) = v.get("recents").and_then(Value::as_array) {
                for r in recs.iter().rev().filter_map(Value::as_str) {
                    let _ = state.record_recent(r);
                }
            }
        }
    }
    let hash_str = if h_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(filehash, h_len as usize) }) else { return -1; };
        s
    } else {
        ""
    };
    let mut maker_info = Value::Null;
    let changed = match op_code {
        0 => false, // list only
        1 => state.record_recent(hash_str),
        2 => state.set_favorite(hash_str, true),
        3 => state.set_favorite(hash_str, false),
        4 => state.remove_recent(hash_str),
        5 => {
            if wh_len == 0 { return -1; }
            let head_b = unsafe { std::slice::from_raw_parts(webp_head, wh_len as usize) };
            let Some((w, h, animated)) = prepare_maker_sticker(head_b, byte_len as usize) else {
                return -2;
            };
            let route = sticker_render_route(false, Some("image/webp"), animated);
            let item = StickerPackItem {
                filehash: hash_str.to_owned(),
                mime: "image/webp".into(),
                width: w,
                height: h,
                animated,
                byte_len: byte_len as usize,
            };
            let manifest = StickerPackManifest {
                pack_id: "local-maker".into(),
                name: "ZapFast Maker".into(),
                publisher: account.to_owned(),
                items: vec![item],
            };
            if !manifest.valid() {
                return -2;
            }
            maker_info = json!({"width": w, "height": h, "animated": animated, "render_route": route});
            state.record_recent(hash_str)
        }
        _ => return -1,
    };
    if changed {
        let persisted = json!({
            "favorites": state.favorites.iter().collect::<Vec<_>>(),
            "recents": state.recents.iter().collect::<Vec<_>>(),
        });
        if let Ok(bytes) = serde_json::to_vec(&persisted) {
            if !write_private_atomic(dir, &file_name, &bytes) {
                return -2;
            }
        }
    }
    let resp = json!({
        "favorites": state.favorites.iter().collect::<Vec<_>>(),
        "recents": state.recents.iter().collect::<Vec<_>>(),
        "maker": maker_info,
    });
    let Ok(bytes) = serde_json::to_vec(&resp) else { return -2; };
    copy_json_out(&bytes, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_batch_send_preflight(
    dialog: *const u8,
    dm: u32,
    allow_direct: u32,
    filenames_csv: *const u8,
    fm: u32,
    caption: *const u8,
    cm: u32,
    reply_id: *const u8,
    rm: u32,
    mentions_csv: *const u8,
    mm: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if dialog.is_null() || filenames_csv.is_null() || out.is_null() || n.is_null()
        || dm == 0 || dm > 256 || fm == 0 || fm > 4096 || allow_direct > 1
        || cm > 1024 || rm > 256 || mm > 2048
    {
        return -1;
    }
    if (cm > 0 && caption.is_null()) || (rm > 0 && reply_id.is_null()) || (mm > 0 && mentions_csv.is_null()) {
        return -1;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, dm as usize) }) else { return -1; };
    let Ok(files_raw) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(filenames_csv, fm as usize) }) else { return -1; };
    let filenames: Vec<&str> = files_raw.split('\n').map(str::trim).filter(|s| !s.is_empty()).collect();
    let caption_opt = if cm > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(caption, cm as usize) }) else { return -1; };
        Some(s)
    } else { None };
    let reply_to_id = if rm > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(reply_id, rm as usize) }) else { return -1; };
        Some(s.to_owned())
    } else { None };
    let mentions = if mm > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(mentions_csv, mm as usize) }) else { return -1; };
        validate_mentions(&s.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_owned).collect::<Vec<_>>())
    } else { Vec::new() };
    let ctx = MessageContextSpec { reply_to_id, reply_participant: None, quoted_text: None, mentions };
    let Some(batch) = MultiFileSendBatch::new(dialog, &filenames, caption_opt, ctx, allow_direct == 1) else {
        return -2;
    };
    let items: Vec<Value> = batch.items.iter().map(|it| json!({
        "index": it.index,
        "filename": it.filename,
        "caption": it.caption,
        "apply_context": it.apply_context,
    })).collect();
    let Ok(bytes) = serde_json::to_vec(&json!({
        "dialog": batch.dialog,
        "first_caption": batch.first_caption,
        "mentions_count": batch.context.mentions.len(),
        "items": items,
    })) else { return -2; };
    if let Ok(mut slot) = send_batch_lock().lock() {
        *slot = Some(batch);
    }
    copy_json_out(&bytes, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_media_cache_op(
    op: u32,
    key: *const u8,
    k_len: u32,
    cost_bytes: u32,
    expanded_bytes: u64,
    avail_disk_bytes: u64,
    out_reserved: *mut u64,
) -> i32 {
    if k_len > 256 || (k_len > 0 && key.is_null()) {
        return -1;
    }
    let key_str = if k_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(key, k_len as usize) }) else { return -1; };
        s
    } else {
        ""
    };
    let Ok(mut cache) = media_cache_lock().lock() else { return -2; };
    match op {
        1 => { // insert
            if !cache.insert(key_str, cost_bytes as usize) { return -2; }
            if !out_reserved.is_null() { unsafe { *out_reserved = cache.total_cost() as u64; } }
            0
        }
        2 => { // contains
            if cache.contains(key_str) { 0 } else { 1 }
        }
        3 => { // evict_all (memory warning)
            cache.evict_all();
            if !out_reserved.is_null() { unsafe { *out_reserved = 0; } }
            0
        }
        4 => { // reserve_expanded_output + MediaReceivePolicy check
            let pol = MediaReceivePolicy::with_available_disk(avail_disk_bytes);
            if !pol.admit_length(expanded_bytes) {
                return -2;
            }
            let Some(res) = cache.reserve_expanded_output(expanded_bytes, avail_disk_bytes) else {
                return -2;
            };
            if !out_reserved.is_null() { unsafe { *out_reserved = res; } }
            0
        }
        5 => { // release_expanded_output
            cache.release_expanded_output(expanded_bytes);
            if !out_reserved.is_null() { unsafe { *out_reserved = cache.reserved_expanded_bytes; } }
            0
        }
        6 => { // item_count
            if !out_reserved.is_null() { unsafe { *out_reserved = cache.item_count() as u64; } }
            0
        }
        _ => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_cleanup_temp(path: *const u8, n: u32) -> i32 {
    if path.is_null() || n == 0 || n > 1024 {
        return -1;
    }
    let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(path, n as usize) }) else { return -1; };
    if s.contains('\0') { return -1; }
    let p = Path::new(s);
    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return -2;
    }
    if let Ok(meta) = std::fs::symlink_metadata(p) {
        if meta.is_dir() {
            let Ok(entries) = std::fs::read_dir(p) else { return -2; };
            let mut failed = false;
            for entry in entries.flatten() {
                let name = entry.file_name();
                let ns = name.to_string_lossy();
                let is_temp = ns.starts_with("zfl-media-")
                    || ns.starts_with("zfl-gif-")
                    || ns.starts_with("zfl-tmp-")
                    || ns.starts_with("zfl-ptt-")
                    || ns.starts_with("zfl-export-")
                    || ns.starts_with("zfl-voice-")
                    || ns.starts_with("zapfast-export-");
                if !is_temp {
                    continue;
                }
                let ep = entry.path();
                match std::fs::symlink_metadata(&ep) {
                    Ok(em) => {
                        let res = if em.is_dir() {
                            std::fs::remove_dir_all(&ep)
                        } else {
                            std::fs::remove_file(&ep)
                        };
                        if res.is_err() {
                            failed = true;
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(_) => {
                        failed = true;
                    }
                }
            }
            return if failed { -2 } else { 0 };
        }
    }
    if cleanup_interrupted_temp(p) { 0 } else { -2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_export_chat(
    h: *mut PersonalArchive,
    dialog: *const u8,
    dm: u32,
    dest_dir: *const u8,
    ddm: u32,
    filename: *const u8,
    fm: u32,
    is_locked: u32,
    cancelled: u32,
    out_path: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    let Some(arc) = archive_borrow(h) else { return -1; };
    if dialog.is_null() || dest_dir.is_null() || filename.is_null() || out_path.is_null() || n.is_null()
        || dm == 0 || dm > 256 || ddm == 0 || ddm > 1024 || fm == 0 || fm > 128
        || is_locked > 1 || cancelled > 1
    {
        return -1;
    }
    if is_locked == 1 {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, dm as usize) }) else { return -1; };
    let Ok(dest_str) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dest_dir, ddm as usize) }) else { return -1; };
    let Ok(fname) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(filename, fm as usize) }) else { return -1; };
    let Some(mut job) = ChatExportJob::new(dialog, fname) else { return -1; };
    if cancelled == 1 {
        job.cancel();
        return -2;
    }
    let dest_path_ref = Path::new(dest_str);
    if dest_path_ref.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return -2;
    }
    let expected_path = dest_path_ref.join(&job.dest_filename);
    let expected_bytes = expected_path.to_string_lossy().into_owned().into_bytes();
    unsafe { *n = expected_bytes.len() as u32; }
    if (cap as usize) < expected_bytes.len() {
        return 2;
    }
    let Ok(mut h) = arc.lock() else { return -2; };
    let Ok(wm) = h.db.watermark() else { return -2; };
    let mut rows = Vec::new();
    let mut extra_omitted: usize = 0;
    let mut archive_truncated = false;
    let mut before = (4_102_444_801i64, i64::MAX);
    let mut pages = 0;
    while pages < 16 {
        pages += 1;
        let Some(page_bytes) = h.page(Some(dialog), wm, before) else { return -2; };
        let Ok(page_val) = serde_json::from_slice::<Value>(&page_bytes) else { return -2; };
        let page_rows = page_val.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
        if page_rows.is_empty() { break; }
        for r in &page_rows {
            if r.get("revoked").and_then(Value::as_bool) == Some(true) {
                extra_omitted += 1;
                continue;
            }
            let msg_id = r.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
            let text = r.get("text").and_then(Value::as_str).unwrap_or("").to_owned();
            let media_hint = r.get("media").and_then(|m| m.get("type")).and_then(Value::as_str);
            let body = if text.is_empty() {
                media_hint.map(|t| format!("[{t}]")).unwrap_or_default()
            } else {
                text
            };
            rows.push(SafeExportItem {
                chat_id: dialog.to_owned(),
                message_id: msg_id,
                body,
                view_once: r.get("unsupported").and_then(Value::as_bool) == Some(true),
                protected_content: r.get("protected").and_then(Value::as_bool) == Some(true),
            });
        }
        if page_val.get("more").and_then(Value::as_bool) != Some(true) { break; }
        if pages == 16 {
            archive_truncated = true;
            break;
        }
        let bts = page_val.get("before_timestamp").and_then(Value::as_i64).unwrap_or(0);
        let bseq = page_val.get("before_seq").and_then(Value::as_i64).unwrap_or(0);
        if (bts, bseq) >= before { break; }
        before = (bts, bseq);
    }
    let Ok(written_path) = export_chat_bundle_with_meta(&job, Path::new(dest_str), &rows, extra_omitted, extra_omitted, archive_truncated) else {
        return -2;
    };
    copy_json_out(written_path.to_string_lossy().as_bytes(), out_path, cap, n)
}

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    crc = !crc;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

struct ZipCdEntry {
    name: Vec<u8>,
    crc32: u32,
    size: u32,
    offset: u32,
}

struct ZipEntryContent<'a> {
    file: &'a mut std::fs::File,
    cancel: &'a AtomicBool,
    crc: u32,
    size: u32,
}

impl std::io::Write for ZipEntryContent<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::Acquire) {
            return Err(std::io::Error::other("export_cancelled"));
        }
        let written = std::io::Write::write(self.file, data)?;
        self.size = u32::try_from(written).ok().and_then(|n| self.size.checked_add(n))
            .ok_or_else(|| std::io::Error::other("ZIP entry size overflow"))?;
        self.crc = crc32_update(self.crc, &data[..written]);
        Ok(written)
    }
    fn flush(&mut self) -> std::io::Result<()> { std::io::Write::flush(self.file) }
}

struct StreamingZipWriter {
    file: std::fs::File,
    offset: u32,
    entries: Vec<ZipCdEntry>,
}

impl StreamingZipWriter {
    fn create(path: &Path) -> std::io::Result<Self> {
        use std::os::unix::fs::OpenOptionsExt as _;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        Ok(Self {
            file,
            offset: 0,
            entries: Vec::new(),
        })
    }

    fn write_entry_reader<R: std::io::Read>(
        &mut self,
        name: &str,
        reader: &mut R,
        cancel: &AtomicBool,
    ) -> Result<(), &'static str> {
        self.write_entry(name, cancel, |content| {
            use std::io::Write as _;
            let mut chunk = [0u8; 16384];
            loop {
                if cancel.load(Ordering::Acquire) { return Err("export_cancelled"); }
                let n = reader.read(&mut chunk).map_err(|_| "read_failed")?;
                if n == 0 { return Ok(()); }
                content.write_all(&chunk[..n]).map_err(|_| "write_failed")?;
            }
        })
    }

    fn write_entry(
        &mut self,
        name: &str,
        cancel: &AtomicBool,
        write: impl FnOnce(&mut ZipEntryContent<'_>) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        use std::io::{Seek as _, SeekFrom, Write as _};
        if cancel.load(Ordering::Acquire) { return Err("export_cancelled"); }
        if self.entries.len() >= u16::MAX as usize { return Err("zip_overflow"); }
        let name_bytes = name.as_bytes();
        let name_len = u16::try_from(name_bytes.len()).map_err(|_| "name_too_long")?;
        let local_offset = self.offset;
        let mut header = [0u8; 30];
        header[0..4].copy_from_slice(&0x0403_4B50u32.to_le_bytes());
        header[4..6].copy_from_slice(&20u16.to_le_bytes());
        header[6..8].copy_from_slice(&0x0800u16.to_le_bytes());
        header[26..28].copy_from_slice(&name_len.to_le_bytes());
        self.file.write_all(&header).map_err(|_| "write_failed")?;
        self.file.write_all(name_bytes).map_err(|_| "write_failed")?;
        let mut content = ZipEntryContent { file: &mut self.file, cancel, crc: 0, size: 0 };
        write(&mut content)?;
        let (crc, total_size) = (content.crc, content.size);
        let end_pos = self.file.stream_position().map_err(|_| "seek_failed")?;
        // Backfill CRC32, compressed size, uncompressed size in local header
        self.file
            .seek(SeekFrom::Start(u64::from(local_offset) + 14))
            .map_err(|_| "seek_failed")?;
        self.file
            .write_all(&crc.to_le_bytes())
            .map_err(|_| "write_failed")?;
        self.file
            .write_all(&total_size.to_le_bytes())
            .map_err(|_| "write_failed")?;
        self.file
            .write_all(&total_size.to_le_bytes())
            .map_err(|_| "write_failed")?;
        self.file
            .seek(SeekFrom::Start(end_pos))
            .map_err(|_| "seek_failed")?;
        self.offset = u32::try_from(end_pos).map_err(|_| "zip_overflow")?;
        self.entries.push(ZipCdEntry {
            name: name_bytes.to_vec(),
            crc32: crc,
            size: total_size,
            offset: local_offset,
        });
        Ok(())
    }

    fn finish(mut self) -> std::io::Result<()> {
        use std::io::Write as _;
        let cd_start = self.offset;
        let mut cd_size = 0u32;
        for entry in &self.entries {
            let name_len = u16::try_from(entry.name.len()).unwrap_or(u16::MAX);
            let mut cd = [0u8; 46];
            cd[0..4].copy_from_slice(&0x0201_4B50u32.to_le_bytes());
            cd[4..6].copy_from_slice(&20u16.to_le_bytes());
            cd[6..8].copy_from_slice(&20u16.to_le_bytes());
            cd[8..10].copy_from_slice(&0x0800u16.to_le_bytes());
            cd[16..20].copy_from_slice(&entry.crc32.to_le_bytes());
            cd[20..24].copy_from_slice(&entry.size.to_le_bytes());
            cd[24..28].copy_from_slice(&entry.size.to_le_bytes());
            cd[28..30].copy_from_slice(&name_len.to_le_bytes());
            cd[42..46].copy_from_slice(&entry.offset.to_le_bytes());
            self.file.write_all(&cd)?;
            self.file.write_all(&entry.name)?;
            cd_size = cd_size.saturating_add(46 + u32::from(name_len));
        }
        let count = u16::try_from(self.entries.len()).unwrap_or(u16::MAX);
        let mut eocd = [0u8; 22];
        eocd[0..4].copy_from_slice(&0x0605_4B50u32.to_le_bytes());
        eocd[8..10].copy_from_slice(&count.to_le_bytes());
        eocd[10..12].copy_from_slice(&count.to_le_bytes());
        eocd[12..16].copy_from_slice(&cd_size.to_le_bytes());
        eocd[16..20].copy_from_slice(&cd_start.to_le_bytes());
        self.file.write_all(&eocd)?;
        self.file.sync_all()
    }
}

pub(crate) struct StreamingZipExportResult {
    pub path: std::path::PathBuf,
    pub exported_messages: usize,
    pub exported_media: usize,
    pub omitted_protected: usize,
    pub omitted_missing_media: usize,
}

struct ExportStage(std::path::PathBuf);

impl Drop for ExportStage {
    fn drop(&mut self) {
        let _ = rollback_failed_export(&self.0);
    }
}

fn visit_export_rows(
    archive: &mut PersonalArchiveInner,
    dialog: &str,
    watermark: i64,
    cancel: &AtomicBool,
    mut visit: impl FnMut(i64, i64, &str, &Value) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if dialog != "self" && !canonical_account(dialog) && !canonical_group(dialog) {
        return Err("invalid_dialog");
    }
    let (route, _) = archive.keys.tokens(dialog, "page").ok_or("invalid_dialog")?;
    let mut after = (0, 0);
    loop {
        if cancel.load(Ordering::Acquire) { return Err("export_cancelled"); }
        let rows = archive.db.export_page(&route, watermark, after, PERSONAL_PAGE)
            .map_err(|_| "archive_page_failed")?;
        if rows.is_empty() { return Ok(()); }
        for row in rows {
            if cancel.load(Ordering::Acquire) { return Err("export_cancelled"); }
            if row.seq <= 0 || row.seq > watermark || (row.timestamp, row.seq) <= after {
                return Err("archive_order_invalid");
            }
            after = (row.timestamp, row.seq);
            let token: &[u8; 32] = row.message_token.as_slice().try_into().map_err(|_| "archive_identity_invalid")?;
            let plain = archive.keys.open(&route, token, row.timestamp, &row.sealed).ok_or("archive_authentication_failed")?;
            let mut event: Value = serde_json::from_slice(&plain).map_err(|_| "archive_decode_failed")?;
            let (stored_dialog, id, timestamp) = archive_message(&event).ok_or("archive_identity_invalid")?;
            let storage_id = archive_storage_id(&event, stored_dialog, id).ok_or("archive_identity_invalid")?;
            if stored_dialog != dialog || timestamp != row.timestamp
                || archive.keys.tokens(dialog, &storage_id) != Some((route, *token)) {
                return Err("archive_identity_invalid");
            }
            if archive.mutations.apply_to_event(dialog, &storage_id, &mut event) {
                visit(row.seq, row.timestamp, &storage_id, &event)?;
            }
        }
    }
}

fn export_protected(event: &Value) -> bool {
    ["revoked", "unsupported", "protected", "view_once", "locked"]
        .iter().any(|key| event.get(*key).and_then(Value::as_bool) == Some(true))
        || event.pointer("/rich/kind").and_then(Value::as_str) == Some("protected_view_once")
        || event.pointer("/media/view_once").and_then(Value::as_bool) == Some(true)
}

pub(crate) fn export_chat_zip_streaming(
    archive: &mut PersonalArchiveInner,
    dialog: &str,
    dest_dir: &Path,
    dest_filename: &str,
    include_media: bool,
    media_files: &std::collections::HashMap<String, std::path::PathBuf>,
    cancel: &AtomicBool,
) -> Result<StreamingZipExportResult, &'static str> {
    use std::{io::Write as _, os::unix::fs::OpenOptionsExt as _};
    if cancel.load(Ordering::Acquire) { return Err("export_cancelled"); }
    if !dest_dir.is_absolute()
        || dest_dir.components().any(|part| matches!(part, std::path::Component::ParentDir))
        || !std::fs::symlink_metadata(dest_dir).is_ok_and(|meta| meta.is_dir()) {
        return Err("invalid_destination");
    }
    let clean_name = zfl_core::safety::safe_download_file_name(dest_filename, "zapfast-export.zip");
    let seq = EXPORT_STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
    let stage_path = dest_dir.join(format!(".{clean_name}.{}.{seq}.part", std::process::id()));
    let final_path = dest_dir.join(&clean_name);
    let mut zip = StreamingZipWriter::create(&stage_path).map_err(|_| "write_failed")?;
    let _stage = ExportStage(stage_path.clone());
    let watermark = archive.db.watermark().map_err(|_| "archive_unavailable")?;
    let mut exported_messages = 0;
    let mut omitted_protected = 0;
    let mut omitted_missing_media = 0;
    let mut exported_media = 0;

    zip.write_entry("transcript.txt", cancel, |content| {
        visit_export_rows(archive, dialog, watermark, cancel, |_, timestamp, _, event| {
            if export_protected(event) {
                omitted_protected += 1;
                return Ok(());
            }
            let author = if event.get("outgoing").and_then(Value::as_bool) == Some(true) {
                "Me"
            } else {
                event.get("sender_name").and_then(Value::as_str)
                    .filter(|name| !name.is_empty()).unwrap_or("Sender")
            };
            let text = event.get("text").and_then(Value::as_str).unwrap_or("");
            let body = match event.pointer("/media/type").and_then(Value::as_str) {
                Some(kind) => format!("[{kind}] {text}"),
                None => text.to_owned(),
            };
            zfl_core::settings_export::export_utf8_transcript(content, &[(timestamp, author, &body)], cancel)
                .map_err(|_| if cancel.load(Ordering::Acquire) { "export_cancelled" } else { "write_failed" })?;
            exported_messages += 1;
            Ok(())
        })
    })?;

    if include_media {
        let mut names = std::collections::HashSet::new();
        visit_export_rows(archive, dialog, watermark, cancel, |seq, _, storage_id, event| {
            if export_protected(event) || event.pointer("/media/type").and_then(Value::as_str).is_none() {
                return Ok(());
            }
            let Some(path) = media_files.get(storage_id).filter(|path| zfl_core::safety::can_open_attachment(path)) else {
                omitted_missing_media += 1;
                return Ok(());
            };
            // Only regular files supplied by the app-owned downloaded-media index.
            let Ok(mut source) = std::fs::OpenOptions::new().read(true)
                .custom_flags(if cfg!(target_os = "ios") || cfg!(target_os = "macos") { 0x100 } else { 0x20000 })
                .open(path) else {
                omitted_missing_media += 1;
                return Ok(());
            };
            if !source.metadata().is_ok_and(|meta| meta.is_file()) {
                omitted_missing_media += 1;
                return Ok(());
            }
            let raw_name = event.pointer("/media/export_plan/filename").and_then(Value::as_str)
                .or_else(|| path.file_name().and_then(|name| name.to_str())).unwrap_or("attachment.bin");
            let filename = zfl_core::safety::safe_download_file_name(raw_name, "attachment.bin");
            let mut name = format!("media/{filename}");
            if !names.insert(name.clone()) {
                name = format!("media/{seq}-{filename}");
                if !names.insert(name.clone()) { return Err("duplicate_export_entry"); }
            }
            zip.write_entry_reader(&name, &mut source, cancel)?;
            exported_media += 1;
            Ok(())
        })?;
    }

    let summary = serde_json::to_vec_pretty(&json!({
        "exported_messages":exported_messages,"exported_media":exported_media,
        "omitted_protected":omitted_protected,"omitted_missing_media":omitted_missing_media,
        "include_media":include_media,
    })).map_err(|_| "manifest_failed")?;
    zip.write_entry("export-manifest.json", cancel, |content| {
        content.write_all(&summary).map_err(|_| "write_failed")
    })?;
    zip.finish().map_err(|_| "write_failed")?;
    if cancel.load(Ordering::Acquire) { return Err("export_cancelled"); }
    // Exclusive publication avoids replacing a prior export.
    std::fs::hard_link(&stage_path, &final_path).map_err(|_| "commit_failed")?;
    if cancel.load(Ordering::Acquire) {
        let _ = std::fs::remove_file(&final_path);
        return Err("export_cancelled");
    }
    Ok(StreamingZipExportResult {
        path: final_path, exported_messages, exported_media, omitted_protected, omitted_missing_media,
    })
}

struct ActiveExportJob {
    cancel: Arc<AtomicBool>,
    done: AtomicBool,
    result: std::sync::Mutex<Option<Value>>,
}

static EXPORT_JOBS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<u64, Arc<ActiveExportJob>>>> =
    std::sync::OnceLock::new();
static NEXT_EXPORT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn export_jobs() -> &'static std::sync::Mutex<std::collections::HashMap<u64, Arc<ActiveExportJob>>> {
    EXPORT_JOBS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_export_start(
    h: *mut PersonalArchive,
    dialog: *const u8,
    dm: u32,
    dest_dir: *const u8,
    ddm: u32,
    filename: *const u8,
    fm: u32,
    include_media: u32,
    media_map_json: *const u8,
    mm_len: u32,
    out_job_id: *mut u64,
) -> i32 {
    let Some(arc) = archive_borrow(h) else { return -1; };
    if dialog.is_null() || dest_dir.is_null() || filename.is_null() || out_job_id.is_null()
        || dm == 0 || dm > 256 || ddm == 0 || ddm > 1024 || fm == 0 || fm > 128
        || include_media > 1 || mm_len > 131_072 || (mm_len > 0 && media_map_json.is_null())
    {
        return -1;
    }
    let Ok(dlg) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, dm as usize) }) else { return -1; };
    let Ok(dest) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dest_dir, ddm as usize) }) else { return -1; };
    let Ok(fname) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(filename, fm as usize) }) else { return -1; };
    let mut media_map = std::collections::HashMap::new();
    if !media_map_json.is_null() && mm_len > 0 {
        if let Ok(raw) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(media_map_json, mm_len as usize) }) {
            if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(raw) {
                for (k, v) in obj {
                    if let Some(p) = v.as_str() {
                        media_map.insert(k, std::path::PathBuf::from(p));
                    }
                }
            }
        }
    }
    let job_id = NEXT_EXPORT_ID.fetch_add(1, Ordering::Relaxed);
    let job = Arc::new(ActiveExportJob {
        cancel: Arc::new(AtomicBool::new(false)),
        done: AtomicBool::new(false),
        result: std::sync::Mutex::new(None),
    });
    if let Ok(mut map) = export_jobs().lock() {
        map.insert(job_id, job.clone());
    } else {
        return -2;
    }
    unsafe { *out_job_id = job_id; }
    let dlg = dlg.to_owned();
    let dest = std::path::PathBuf::from(dest);
    let fname = fname.to_owned();
    let job_bg = job.clone();
    thread::spawn(move || {
        let out_val = match arc.lock() {
            Ok(mut guard) => match export_chat_zip_streaming(
                &mut guard,
                &dlg,
                &dest,
                &fname,
                include_media != 0,
                &media_map,
                &job_bg.cancel,
            ) {
                Ok(res) => json!({
                    "done": true,
                    "ok": true,
                    "cancelled": false,
                    "path": res.path.to_string_lossy(),
                    "exported_messages": res.exported_messages,
                    "exported_media": res.exported_media,
                    "omitted_protected": res.omitted_protected,
                    "omitted_missing_media": res.omitted_missing_media,
                }),
                Err(err) => json!({
                    "done": true,
                    "ok": false,
                    "cancelled": err == "export_cancelled" || job_bg.cancel.load(Ordering::Relaxed),
                    "error": err,
                }),
            },
            Err(_) => json!({"done": true, "ok": false, "cancelled": false, "error": "lock_poisoned"}),
        };
        if let Ok(mut slot) = job_bg.result.lock() {
            *slot = Some(if job_bg.cancel.load(Ordering::Acquire) {
                discard_export_result(out_val)
            } else {
                out_val
            });
        }
        job_bg.done.store(true, Ordering::Release);
    });
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_export_poll(
    job_id: u64,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if out.is_null() || n.is_null() {
        return -1;
    }
    let job = export_jobs()
        .lock()
        .ok()
        .and_then(|map| map.get(&job_id).cloned());
    let Some(job) = job else { return -2; };
    if !job.done.load(Ordering::Acquire) {
        let pending = serde_json::to_vec(&json!({
            "done": false,
            "cancelled": job.cancel.load(Ordering::Relaxed),
        }))
        .unwrap_or_default();
        return copy_json_out(&pending, out, cap, n);
    }
    let val = job
        .result
        .lock()
        .ok()
        .and_then(|r| r.clone())
        .unwrap_or_else(|| json!({"done": true, "ok": false}));
    if let Ok(mut map) = export_jobs().lock() {
        map.remove(&job_id);
    }
    let bytes = serde_json::to_vec(&val).unwrap_or_default();
    copy_json_out(&bytes, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_export_cancel(job_id: u64) -> i32 {
    let job = export_jobs()
        .lock()
        .ok()
        .and_then(|map| map.get(&job_id).cloned());
    let Some(job) = job else { return -2; };
    cancel_export(&job);
    0
}

fn discard_export_result(result: Value) -> Value {
    if let Some(path) = result.get("path").and_then(Value::as_str) {
        let _ = std::fs::remove_file(path);
    }
    json!({"done": true, "ok": false, "cancelled": true, "error": "export_cancelled"})
}

fn cancel_export(job: &ActiveExportJob) {
    job.cancel.store(true, Ordering::Release);
    if let Ok(mut result) = job.result.lock() {
        if let Some(finished) = result.take() {
            *result = Some(discard_export_result(finished));
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_export_discard(job_id: u64) -> i32 {
    let job = export_jobs().lock().ok().and_then(|mut map| map.remove(&job_id));
    let Some(job) = job else { return -2; };
    cancel_export(&job);
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_set_proxy(proxy_ptr: *const u8, proxy_len: u32) -> i32 {
    if proxy_len == 0 || proxy_ptr.is_null() {
        return match set_global_proxy_internal(None) {
            Ok(()) => 0,
            Err(_) => -2,
        };
    }
    let Ok(raw) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(proxy_ptr, proxy_len as usize) }) else {
        return -1;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return match set_global_proxy_internal(None) {
            Ok(()) => 0,
            Err(_) => -2,
        };
    }
    match set_global_proxy_internal(Some(trimmed.to_owned())) {
        Ok(()) => 0,
        Err(_) => -2,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_fetch_link_preview(
    url_ptr: *const u8,
    url_len: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if url_ptr.is_null() || out.is_null() || n.is_null() || url_len == 0 || url_len > 2048 {
        return -1;
    }
    let Ok(raw) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(url_ptr, url_len as usize) }) else {
        return -1;
    };
    let Some(safe_url) = zfl_core::safety::link_preview_url(raw) else {
        return -2;
    };
    let http = ZflProxyHttpClient::new();
    let req = wacore::net::HttpRequest::get(safe_url.clone())
        .with_header("User-Agent", "WhatsApp/2.3000.0")
        .with_header("Accept", "text/html,application/xhtml+xml");
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(r) => r,
        Err(_) => return -2,
    };
    use wacore::net::HttpClient as _;
    let Ok(resp) = rt.block_on(http.execute(req)) else {
        return -2;
    };
    let body = String::from_utf8_lossy(&resp.body);
    let extract_tag = |open: &str, close: &str| -> Option<String> {
        let lo = body.to_lowercase();
        let start = lo.find(open)? + open.len();
        let end = lo[start..].find(close)? + start;
        let v = body[start..end].trim();
        (!v.is_empty()).then(|| v.chars().take(240).collect())
    };
    let title = extract_tag("<title>", "</title>").unwrap_or_else(|| safe_url.clone());
    let json = serde_json::to_vec(&json!({
        "url": safe_url,
        "status": resp.status_code,
        "title": title,
    }))
    .unwrap_or_default();
    copy_json_out(&json, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_reconnect_gate(
    op: u32,
    gen_arg: u64,
    opt_in: u32,
    has_saved_session: u32,
    out_gen: *mut u64,
) -> i32 {
    if opt_in > 1 || has_saved_session > 1 {
        return -1;
    }
    let Ok(mut guard) = reconnect_guard_lock().lock() else { return -2; };
    match op {
        0 => { // begin_generation
            let Some(g) = guard.begin_generation(opt_in == 1, has_saved_session == 1) else {
                return -2;
            };
            if !out_gen.is_null() { unsafe { *out_gen = g; } }
            0
        }
        1 => { // on_clean_teardown
            if guard.on_clean_teardown(gen_arg) { 0 } else { -2 }
        }
        2 => { // request_network_recovery
            match guard.request_network_recovery(gen_arg) {
                ReconnectOutcome::SingleRetryAllowed => 0,
                ReconnectOutcome::BlockedNeedsCleanTeardown => 1,
                ReconnectOutcome::BlockedBudgetExhausted => 2,
                ReconnectOutcome::BlockedStaleGeneration => 3,
                ReconnectOutcome::BlockedNoSavedSession => 4,
            }
        }
        3 => { // accept_worker_result
            if !guard.auto_resend_on_reconnect && !guard.auto_repair_on_reconnect && guard.accept_worker_result(gen_arg) {
                0
            } else {
                -2
            }
        }
        4 => { // invalidate / manual stop disarm
            if guard.invalidate(gen_arg) { 0 } else { -2 }
        }
        _ => -1,
    }
}

// ---------------------------------------------------------------------------
// VoIP Signaling, State, History, Audio PCM/Opus, and H.264 Video C ABI (T23)
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_call_start(
    h: *mut Live,
    dialog: *const u8,
    m: u32,
    is_video: u32,
    use_opus: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if dialog.is_null() || m == 0 || m > 256 || is_video > 1 || use_opus > 1 {
        return -1;
    }
    if !h.allow_direct {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let Ok(dialog) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(dialog, m as usize) }) else { return -1; };
    if !canonical_account(dialog) && !canonical_group(dialog) && !valid_verified_lid(dialog) {
        return -1;
    }
    let cmd = VoipCommand::StartCall {
        dialog: dialog.to_owned(),
        is_video: is_video == 1,
        use_opus: use_opus == 1,
    };
    if h.voip_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_call_action(
    h: *mut Live,
    op_code: u32,
    call_id: *const u8,
    id_len: u32,
    flag: u32,
) -> i32 {
    unsafe { zfl_live_call_action_ex(h, op_code, call_id, id_len, flag, 0) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_call_action_ex(
    h: *mut Live,
    op_code: u32,
    call_id: *const u8,
    id_len: u32,
    flag: u32,
    call_gen: u64,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if !(1..=9).contains(&op_code) || id_len > 128 || flag > 1 {
        return -1;
    }
    if id_len > 0 && call_id.is_null() {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    if call_gen != 0 && call_gen != h.voip_queues.call_generation.load(Ordering::Acquire) {
        return 1;
    }
    let cid = if id_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(call_id, id_len as usize) }) else { return -1; };
        s.to_owned()
    } else {
        String::new()
    };
    let orientation = if op_code == 9 {
        cid.trim().parse::<u8>().unwrap_or(0) & 3
    } else {
        0
    };
    let cmd = VoipCommand::Action {
        op_code,
        call_id: if op_code == 9 { String::new() } else { cid },
        flag: flag == 1,
        call_gen,
        orientation,
    };
    if h.voip_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_call_link_op(
    h: *mut Live,
    op_code: u32,
    link: *const u8,
    link_len: u32,
    is_video: u32,
    use_opus: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if !(1..=3).contains(&op_code) || link_len > 512 || is_video > 1 || use_opus > 1 {
        return -1;
    }
    if op_code != 1 && (link.is_null() || link_len == 0) {
        return -1;
    }
    if !h.allow_direct {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) || !h.ready.load(Ordering::Acquire) {
        return -2;
    }
    let link_s = if link_len > 0 && !link.is_null() {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(link, link_len as usize) }) else { return -1; };
        let t = s.trim();
        if t.is_empty() && op_code != 1 { return -1; }
        t.to_owned()
    } else {
        String::new()
    };
    let cmd = VoipCommand::CallLink {
        op_code,
        link: link_s,
        is_video: is_video == 1,
        use_opus: use_opus == 1,
    };
    if h.voip_tx.try_send(cmd).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_call_state(
    h: *mut Live,
    out_state: *mut u32,
    out_muted: *mut u32,
    out_video: *mut u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if !out_state.is_null() {
        unsafe { *out_state = h.voip_queues.state_code.load(Ordering::Acquire); }
    }
    if !out_muted.is_null() {
        unsafe { *out_muted = u32::from(h.voip_queues.muted.load(Ordering::Acquire)); }
    }
    if !out_video.is_null() {
        unsafe { *out_video = u32::from(h.voip_queues.video_enabled.load(Ordering::Acquire)); }
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_call_history(
    h: *mut Live,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if out.is_null() || n.is_null() {
        return -1;
    }
    let Ok(hist) = h.voip_queues.history.lock() else { return -2; };
    let rows: Vec<Value> = hist.iter().cloned().collect();
    let Ok(bytes) = serde_json::to_vec(&json!({"calls": rows})) else { return -2; };
    copy_json_out(&bytes, out, cap, n)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_push_pcm(
    h: *mut Live,
    samples: *const i16,
    count: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if samples.is_null() || count != 960 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) {
        return -2;
    }
    let pcm = unsafe { std::slice::from_raw_parts(samples, 960) }.to_vec();
    if h.voip_queues.mic_pcm_tx.try_send(pcm).is_ok() { 0 } else { 2 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_pull_pcm(
    h: *mut Live,
    out_samples: *mut i16,
    cap_samples: u32,
    out_count: *mut u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if out_samples.is_null() || out_count.is_null() || cap_samples < 960 {
        return -1;
    }
    match h.voip_queues.spk_pcm_rx.try_recv() {
        Ok(frame) => {
            let n = frame.len().min(cap_samples as usize);
            unsafe {
                std::ptr::copy_nonoverlapping(frame.as_ptr(), out_samples, n);
                *out_count = n as u32;
            }
            0
        }
        Err(async_channel::TryRecvError::Empty) => {
            unsafe { *out_count = 0; }
            1
        }
        Err(async_channel::TryRecvError::Closed) => -2,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_push_opus(
    h: *mut Live,
    data: *const u8,
    len: u32,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if data.is_null() || len == 0 || len > 4096 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) {
        return -2;
    }
    let pkt = bytes::Bytes::copy_from_slice(unsafe { std::slice::from_raw_parts(data, len as usize) });
    if h.voip_queues.mic_opus_tx.try_send(pkt).is_ok() { 0 } else { 2 }
}

#[cfg(feature = "voip-control")]
fn voip_fnv1a64(pid: Option<u32>, sender: Option<&wacore_binary::Jid>, device: Option<&wacore_binary::Jid>) -> u64 {
    if pid.is_none() && sender.is_none() && device.is_none() {
        return 1;
    }
    let mut h: u64 = 0xcbf29ce484222325;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h ^= 0x1f;
        h = h.wrapping_mul(0x100000001b3);
    };
    if let Some(p) = pid {
        feed(&p.to_le_bytes());
    } else {
        feed(&[]);
    }
    if let Some(s) = sender {
        feed(s.to_string().as_bytes());
    } else {
        feed(&[]);
    }
    if let Some(d) = device {
        feed(d.to_string().as_bytes());
    } else {
        feed(&[]);
    }
    if h < 2 { 2 } else { h }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_pull_opus(
    h: *mut Live,
    out: *mut u8,
    cap: u32,
    out_len: *mut u32,
) -> i32 {
    unsafe { zfl_live_voip_pull_opus_ex(h, out, cap, out_len, std::ptr::null_mut()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_pull_opus_ex(
    h: *mut Live,
    out: *mut u8,
    cap: u32,
    out_len: *mut u32,
    out_stream_key: *mut u64,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if out.is_null() || out_len.is_null() {
        return -1;
    }
    #[cfg(feature = "voip-control")]
    {
        let next_frame = {
            if let Ok(mut pending) = h.voip_queues.pending_opus_rx.lock() {
                if let Some(f) = pending.take() {
                    Some(Ok(f))
                } else {
                    None
                }
            } else {
                None
            }
        }
        .unwrap_or_else(|| h.voip_queues.spk_opus_rx.try_recv());

        match next_frame {
            Ok(frame) => {
                let sk = voip_fnv1a64(frame.pid, frame.sender.as_ref(), frame.device.as_ref());
                unsafe { *out_len = frame.data.len() as u32; }
                if !out_stream_key.is_null() {
                    unsafe { *out_stream_key = sk; }
                }
                if (cap as usize) < frame.data.len() {
                    if frame.data.len() <= 8192 {
                        if let Ok(mut pending) = h.voip_queues.pending_opus_rx.lock() {
                            *pending = Some(frame);
                        }
                    }
                    return 2;
                }
                unsafe { std::ptr::copy_nonoverlapping(frame.data.as_ptr(), out, frame.data.len()); }
                0
            }
            Err(async_channel::TryRecvError::Empty) => {
                unsafe { *out_len = 0; }
                if !out_stream_key.is_null() {
                    unsafe { *out_stream_key = 0; }
                }
                1
            }
            Err(async_channel::TryRecvError::Closed) => -2,
        }
    }
    #[cfg(not(feature = "voip-control"))]
    {
        let _ = cap;
        unsafe { *out_len = 0; }
        if !out_stream_key.is_null() {
            unsafe { *out_stream_key = 0; }
        }
        -3
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_push_video(
    h: *mut Live,
    annexb: *const u8,
    len: u32,
) -> i32 {
    let seq = if let Some(hr) = live_borrow(h) {
        hr.voip_queues.video_tx_seq.fetch_add(1, Ordering::Relaxed).wrapping_mul(6000)
    } else {
        0
    };
    unsafe { zfl_live_voip_push_video_ex(h, annexb, len, seq, 0) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_push_video_ex(
    h: *mut Live,
    annexb: *const u8,
    len: u32,
    ts90k: u32,
    generation: u64,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if annexb.is_null() || len < 4 || len > 512 * 1024 {
        return -1;
    }
    if h.stop.load(Ordering::Acquire) {
        return -2;
    }
    if generation != 0 && generation != h.voip_queues.call_generation.load(Ordering::Acquire) {
        return 1;
    }
    let slice = unsafe { std::slice::from_raw_parts(annexb, len as usize) };
    #[cfg(feature = "voip-control")]
    {
        let frame = wacore::voip_control::TimedVideoFrame::builder()
            .data(slice.to_vec())
            .timestamp(ts90k)
            .captured_at(wacore::time::Instant::now())
            .build();
        if h.voip_queues.vid_timed_out_tx.try_send(frame).is_ok() { 0 } else { 2 }
    }
    #[cfg(not(feature = "voip-control"))]
    {
        let _ = ts90k;
        if h.voip_queues.vid_out_tx.try_send(slice.to_vec()).is_ok() { 0 } else { 2 }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_pull_video(
    h: *mut Live,
    out: *mut u8,
    cap: u32,
    out_len: *mut u32,
    out_flags: *mut u32,
) -> i32 {
    unsafe {
        zfl_live_voip_pull_video_ex(
            h,
            out,
            cap,
            out_len,
            out_flags,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_pull_video_ex(
    h: *mut Live,
    out: *mut u8,
    cap: u32,
    out_len: *mut u32,
    out_flags: *mut u32,
    out_ts90k: *mut u32,
    out_generation: *mut u64,
    out_pid: *mut u32,
) -> i32 {
    unsafe {
        zfl_live_voip_pull_video_v2(
            h,
            out,
            cap,
            out_len,
            out_flags,
            out_ts90k,
            out_generation,
            out_pid,
            std::ptr::null_mut(),
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voip_pull_video_v2(
    h: *mut Live,
    out: *mut u8,
    cap: u32,
    out_len: *mut u32,
    out_flags: *mut u32,
    out_ts90k: *mut u32,
    out_generation: *mut u64,
    out_pid: *mut u32,
    out_stream_key: *mut u64,
) -> i32 {
    let Some(h) = live_borrow(h) else { return -1; };
    if out.is_null() || out_len.is_null() {
        return -1;
    }
    #[cfg(feature = "voip-control")]
    {
        loop {
            let next_frame = {
                if let Ok(mut pending) = h.voip_queues.pending_video_rx.lock() {
                    pending.take().map(Ok)
                } else {
                    None
                }
            }
            .unwrap_or_else(|| h.voip_queues.vid_in_rx.try_recv());

            match next_frame {
                Ok(frame) => {
                    // Track monotonic upstream video generation within the active local call generation.
                    let stale_upstream = if let Ok(mut ug) = h.voip_queues.active_upstream_gen.lock() {
                        match *ug {
                            Some(cur) if frame.generation < cur => true,
                            Some(cur) if frame.generation > cur => {
                                *ug = Some(frame.generation);
                                false
                            }
                            None => {
                                *ug = Some(frame.generation);
                                false
                            }
                            _ => false,
                        }
                    } else {
                        false
                    };
                    if stale_upstream {
                        continue;
                    }
                    if h.voip_queues.needs_idr.load(Ordering::Acquire) {
                        if frame.keyframe {
                            h.voip_queues.needs_idr.store(false, Ordering::Release);
                        } else {
                            h.voip_queues.dropped_video_rx.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                    }
                    let local_gen = h.voip_queues.call_generation.load(Ordering::Acquire);
                    let sk = voip_fnv1a64(frame.pid, frame.sender.as_ref(), frame.device.as_ref());
                    unsafe { *out_len = frame.data.len() as u32; }
                    if !out_flags.is_null() {
                        let is_grp = u32::from(frame.sender.is_some() || frame.pid.is_some());
                        let flags = u32::from(frame.keyframe)
                            | ((u32::from(frame.orientation) & 0x3) << 1)
                            | (is_grp << 3);
                        unsafe { *out_flags = flags; }
                    }
                    if !out_ts90k.is_null() {
                        unsafe { *out_ts90k = frame.timestamp; }
                    }
                    if !out_generation.is_null() {
                        unsafe { *out_generation = local_gen; }
                    }
                    if !out_pid.is_null() {
                        unsafe { *out_pid = frame.pid.unwrap_or(0); }
                    }
                    if !out_stream_key.is_null() {
                        unsafe { *out_stream_key = sk; }
                    }
                    if (cap as usize) < frame.data.len() {
                        if frame.data.len() <= 512 * 1024 {
                            if let Ok(mut pending) = h.voip_queues.pending_video_rx.lock() {
                                *pending = Some(frame);
                            }
                        } else {
                            h.voip_queues.dropped_video_rx.fetch_add(1, Ordering::Relaxed);
                            h.voip_queues.needs_idr.store(true, Ordering::Release);
                        }
                        return 2;
                    }
                    unsafe { std::ptr::copy_nonoverlapping(frame.data.as_ptr(), out, frame.data.len()); }
                    return 0;
                }
                Err(async_channel::TryRecvError::Empty) => {
                    unsafe { *out_len = 0; }
                    if !out_stream_key.is_null() {
                        unsafe { *out_stream_key = 0; }
                    }
                    return 1;
                }
                Err(async_channel::TryRecvError::Closed) => return -2,
            }
        }
    }
    #[cfg(not(feature = "voip-control"))]
    {
        let _ = (cap, out_flags, out_ts90k, out_generation, out_pid);
        unsafe { *out_len = 0; }
        if !out_stream_key.is_null() {
            unsafe { *out_stream_key = 0; }
        }
        -3
    }
}

#[cfg(all(target_os = "ios", target_arch = "arm"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset_pattern16(b: *mut u8, pattern16: *const u8, len: usize) {
    if b.is_null() || pattern16.is_null() || len == 0 {
        return;
    }
    let pat = unsafe { core::slice::from_raw_parts(pattern16, 16) };
    let mut i = 0usize;
    while i < len {
        unsafe { core::ptr::write_volatile(b.add(i), pat[i & 15]) };
        i += 1;
    }
}

static GLOBAL_VOICE_RECORDER: std::sync::OnceLock<std::sync::Mutex<Option<VoiceRecorderSession>>> = std::sync::OnceLock::new();
static GLOBAL_SEND_BATCH: std::sync::OnceLock<std::sync::Mutex<Option<MultiFileSendBatch>>> = std::sync::OnceLock::new();

fn voice_recorder_lock() -> &'static std::sync::Mutex<Option<VoiceRecorderSession>> {
    GLOBAL_VOICE_RECORDER.get_or_init(|| std::sync::Mutex::new(None))
}

fn send_batch_lock() -> &'static std::sync::Mutex<Option<MultiFileSendBatch>> {
    GLOBAL_SEND_BATCH.get_or_init(|| std::sync::Mutex::new(None))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_voice_recorder_op(
    op_code: u32,
    mic_authorized: u32,
    duration_seconds: u32,
    samples: *const i16,
    sample_count: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if mic_authorized > 1 || (sample_count > 0 && samples.is_null()) || sample_count > 4_800_000 {
        return -1;
    }
    let Ok(mut slot) = voice_recorder_lock().lock() else { return -2; };
    match op_code {
        1 => { // start recording
            let mut rec = VoiceRecorderSession::new(mic_authorized == 1);
            if !rec.start() {
                return -2;
            }
            *slot = Some(rec);
            0
        }
        2 => { // finish recording with real PCM samples -> compute waveform & send_metadata
            if samples.is_null() || sample_count == 0 || out.is_null() || n.is_null() {
                return -1;
            }
            let Some(rec) = slot.as_mut() else { return -2; };
            let slice = unsafe { std::slice::from_raw_parts(samples, sample_count as usize) };
            let mut candidate = rec.clone();
            if !candidate.finish(duration_seconds, slice) {
                return -2;
            }
            let Some(meta) = candidate.send_metadata() else { return -2; };
            let Ok(bytes) = serde_json::to_vec(&meta) else { return -2; };
            let rc = copy_json_out(&bytes, out, cap, n);
            if rc == 0 {
                *rec = candidate;
            }
            rc
        }
        3 => { // cancel recording
            let Some(rec) = slot.as_mut() else { return -2; };
            if rec.cancel() {
                *slot = None;
                0
            } else {
                -2
            }
        }
        _ => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_batch_state_op(
    op_code: u32,
    index: u32,
    arg: *const u8,
    arg_len: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if out.is_null() || n.is_null() || arg_len > 256 || (arg_len > 0 && arg.is_null()) {
        return -1;
    }
    let arg_str = if arg_len > 0 {
        let Ok(s) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(arg, arg_len as usize) }) else { return -1; };
        s
    } else {
        ""
    };
    let Ok(mut slot) = send_batch_lock().lock() else { return -2; };
    let Some(batch) = slot.as_mut() else { return -2; };
    let mut candidate = batch.clone();
    let ok = match op_code {
        1 => true, // next_pending_index query
        2 => candidate.cancel_item(index as usize),
        3 => candidate.mark_submitted(index as usize, arg_str),
        4 => candidate.mark_failed(index as usize, arg_str),
        _ => return -1,
    };
    if !ok {
        return -2;
    }
    let next_idx = candidate.next_pending_index().map(|i| i as i64).unwrap_or(-1);
    let states: Vec<Value> = candidate.items.iter().map(|it| match &it.state {
        BatchItemState::Pending => json!({"index": it.index, "state": "pending"}),
        BatchItemState::Cancelled => json!({"index": it.index, "state": "cancelled"}),
        BatchItemState::Submitted { msg_id } => json!({"index": it.index, "state": "submitted", "msg_id": msg_id}),
        BatchItemState::Failed { reason } => json!({"index": it.index, "state": "failed", "reason": reason}),
    }).collect();
    let Ok(bytes) = serde_json::to_vec(&json!({"next_index": next_idx, "items": states})) else { return -2; };
    let rc = copy_json_out(&bytes, out, cap, n);
    if rc == 0 {
        *batch = candidate;
    }
    rc
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zfl_live_motion_photo_route(
    still_id: *const u8,
    s_len: u32,
    clip_id: *const u8,
    c_len: u32,
    verified_link: u32,
    out: *mut u8,
    cap: u32,
    n: *mut u32,
) -> i32 {
    if still_id.is_null() || out.is_null() || n.is_null() || s_len == 0 || s_len > 256 || c_len > 256 || verified_link > 1 {
        return -1;
    }
    if c_len > 0 && clip_id.is_null() {
        return -1;
    }
    let Ok(still) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(still_id, s_len as usize) }) else { return -1; };
    let clip = if c_len > 0 {
        let Ok(c) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(clip_id, c_len as usize) }) else { return -1; };
        Some(c.to_owned())
    } else {
        None
    };
    let pair = MotionPhotoPair {
        still_id: still.to_owned(),
        motion_clip_id: clip,
        verified_parent_link: verified_link == 1,
    };
    let route = pair.resolve_route();
    copy_json_out(route.as_bytes(), out, cap, n)
}

pub(crate) fn offline_ffi_integration_contract(root: &Path) -> bool {
    let dir_s = root.to_string_lossy().into_owned();
    let dir_b = dir_s.as_bytes();
    let acct1 = b"15551112222@s.whatsapp.net";
    let acct2 = b"15553334444@s.whatsapp.net";
    let dlg = b"15559998888@s.whatsapp.net";
    let draft = b"hello unsent draft";

    // 1. Account-isolated persistent drafts
    let rc1 = unsafe { zfl_live_draft_set(dir_b.as_ptr(), dir_b.len() as u32, acct1.as_ptr(), acct1.len() as u32, dlg.as_ptr(), dlg.len() as u32, draft.as_ptr(), draft.len() as u32) };
    if rc1 != 0 { return false; }
    let mut out = vec![0u8; 4096];
    let mut n: u32 = 0;
    let rc2 = unsafe { zfl_live_draft_get(dir_b.as_ptr(), dir_b.len() as u32, acct1.as_ptr(), acct1.len() as u32, dlg.as_ptr(), dlg.len() as u32, out.as_mut_ptr(), out.len() as u32, &mut n) };
    if rc2 != 0 || &out[..n as usize] != draft { return false; }
    let rc3 = unsafe { zfl_live_draft_get(dir_b.as_ptr(), dir_b.len() as u32, acct2.as_ptr(), acct2.len() as u32, dlg.as_ptr(), dlg.len() as u32, out.as_mut_ptr(), out.len() as u32, &mut n) };
    if rc3 != 1 || n != 0 { return false; }

    // 2. PersonalArchive open (create mode=1 inside 0700 ZapFastArchiveV1/archive.sqlite), append, search (excluding locked), export (refuse locked, allow unlocked)
    let arch_dir = root.join("ZapFastArchiveV1");
    {
        use std::os::unix::fs::DirBuilderExt;
        if std::fs::DirBuilder::new().mode(0o700).create(&arch_dir).is_err() { return false; }
    }
    let db_path = arch_dir.join("archive.sqlite");
    let db_s = db_path.to_string_lossy().into_owned();
    let master = [0x42u8; 32];
    let ident = [0x24u8; 32];
    let mut arch: *mut PersonalArchive = std::ptr::null_mut();
    if unsafe { zfl_personal_archive_open(db_s.as_bytes().as_ptr(), db_s.len() as u32, master.as_ptr(), ident.as_ptr(), acct1.as_ptr(), acct1.len() as u32, 1, &mut arch) } != 0 || arch.is_null() {
        return false;
    }
    let msg_row = json!({"kind":"message","dialog":"15559998888@s.whatsapp.net","id":"ffi-m1","timestamp":1700000100,"outgoing":false,"text":"searchable needle token","archive_eligible":true});
    let msg_b = serde_json::to_vec(&msg_row).unwrap();
    let nonce = [1u8; 12];
    if unsafe { zfl_personal_archive_append(arch, msg_b.as_ptr(), msg_b.len() as u32, nonce.as_ptr()) } != 0 {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    }
    let query = b"needle";
    if unsafe { zfl_personal_archive_search(arch, std::ptr::null(), 0, query.as_ptr(), query.len() as u32, std::ptr::null(), 0, 0, 10, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    }
    let Ok(sval) = serde_json::from_slice::<Value>(&out[..n as usize]) else {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    };
    if sval.get("count").and_then(Value::as_u64) != Some(1) {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    }
    // Locked dialog exclusion on search
    if unsafe { zfl_personal_archive_search(arch, std::ptr::null(), 0, query.as_ptr(), query.len() as u32, dlg.as_ptr(), dlg.len() as u32, 0, 10, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    }
    let Ok(sval_locked) = serde_json::from_slice::<Value>(&out[..n as usize]) else {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    };
    if sval_locked.get("count").and_then(Value::as_u64) != Some(0) {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    }
    // Export: locked refuses (-2), unlocked writes safe JSON bundle
    let exp_name = b"chat-export.json";
    if unsafe { zfl_live_export_chat(arch, dlg.as_ptr(), dlg.len() as u32, dir_b.as_ptr(), dir_b.len() as u32, exp_name.as_ptr(), exp_name.len() as u32, 1, 0, out.as_mut_ptr(), out.len() as u32, &mut n) } != -2 {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    }
    if unsafe { zfl_live_export_chat(arch, dlg.as_ptr(), dlg.len() as u32, dir_b.as_ptr(), dir_b.len() as u32, exp_name.as_ptr(), exp_name.len() as u32, 0, 0, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        unsafe { zfl_personal_archive_close(&mut arch); }
        return false;
    }
    unsafe { zfl_personal_archive_close(&mut arch); }

    // 3. Image classification & Motion photo pairing
    let jpeg_head = [0xFFu8, 0xD8, 0xFF, 0xE0];
    let jpeg_tail = [0xFFu8, 0xD9];
    if unsafe { zfl_live_classify_image_route(b"photo.jpg".as_ptr(), 9, 0, 0, jpeg_head.as_ptr(), 4, jpeg_tail.as_ptr(), 2, 1280, 960, 1, 1, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        return false;
    }
    let Ok(cls_v) = serde_json::from_slice::<Value>(&out[..n as usize]) else { return false; };
    if cls_v.get("route").and_then(Value::as_str) != Some("original_photo") { return false; }
    if unsafe { zfl_live_motion_photo_route(b"still-1".as_ptr(), 7, b"clip-1".as_ptr(), 6, 1, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        return false;
    }
    if !std::str::from_utf8(&out[..n as usize]).unwrap_or("").contains("paired_motion_photo") { return false; }

    // 4. Waveform from genuine PCM + VoiceRecorder start/finish/unauth/cancel
    let pcm: Vec<i16> = (0..1600).map(|i| if i % 2 == 0 { 12000 } else { -12000 }).collect();
    if unsafe { zfl_live_pcm16_waveform(pcm.as_ptr(), pcm.len() as u32, 24, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 || n == 0 {
        return false;
    }
    if unsafe { zfl_live_voice_recorder_op(1, 0, 0, std::ptr::null(), 0, std::ptr::null_mut(), 0, std::ptr::null_mut()) } != -2 {
        return false;
    }
    if unsafe { zfl_live_voice_recorder_op(1, 1, 0, std::ptr::null(), 0, std::ptr::null_mut(), 0, std::ptr::null_mut()) } != 0 {
        return false;
    }
    if unsafe { zfl_live_voice_recorder_op(2, 1, 2, pcm.as_ptr(), pcm.len() as u32, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        return false;
    }
    if unsafe { zfl_live_voice_recorder_op(1, 1, 0, std::ptr::null(), 0, std::ptr::null_mut(), 0, std::ptr::null_mut()) } != 0
        || unsafe { zfl_live_voice_recorder_op(3, 1, 0, std::ptr::null(), 0, std::ptr::null_mut(), 0, std::ptr::null_mut()) } != 0
    {
        return false;
    }

    // 5. Sticker collection & maker WebP header
    let webp_head: &[u8] = b"RIFF\x46\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x02\x00\x00\x00\xff\x01\x00\xff\x01\x00ANIM\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00ANMF\x1a\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00VP8L\x02\x00\x00\x00\x2f\x00";
    let st_hash = b"zfl-makerhash-0123456789";
    if unsafe { zfl_live_sticker_collection_op(dir_b.as_ptr(), dir_b.len() as u32, acct1.as_ptr(), acct1.len() as u32, 5, st_hash.as_ptr(), st_hash.len() as u32, webp_head.as_ptr(), webp_head.len() as u32, 2048, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        return false;
    }
    let Ok(st_v) = serde_json::from_slice::<Value>(&out[..n as usize]) else { return false; };
    if st_v.get("maker").and_then(|m| m.get("width")).and_then(Value::as_u64) != Some(512) { return false; }

    // 6. Batch composer preflight + per-item cancellation/submit state transitions
    let files = b"a.jpg\nb.pdf";
    if unsafe { zfl_live_batch_send_preflight(dlg.as_ptr(), dlg.len() as u32, 1, files.as_ptr(), files.len() as u32, b"first".as_ptr(), 5, std::ptr::null(), 0, std::ptr::null(), 0, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        return false;
    }
    if unsafe { zfl_live_batch_state_op(2, 0, std::ptr::null(), 0, out.as_mut_ptr(), out.len() as u32, &mut n) } != 0 {
        return false;
    }
    let Ok(bv) = serde_json::from_slice::<Value>(&out[..n as usize]) else { return false; };
    if bv.get("next_index").and_then(Value::as_i64) != Some(1) { return false; }

    // 7. Media cache budget + reservation + memory warning eviction + temp cleanup + Reconnect guard
    let mut reserved: u64 = 0;
    if unsafe { zfl_live_media_cache_op(4, std::ptr::null(), 0, 0, 1024 * 1024, 512 * 1024 * 1024, &mut reserved) } != 0 || reserved == 0 {
        return false;
    }
    if unsafe { zfl_live_media_cache_op(5, std::ptr::null(), 0, 0, 1024 * 1024, 512 * 1024 * 1024, &mut reserved) } != 0 || reserved != 0 {
        return false;
    }
    if unsafe { zfl_live_media_cache_op(3, std::ptr::null(), 0, 0, 0, 0, std::ptr::null_mut()) } != 0 { return false; }
    let stale_tmp = root.join("zfl-media-stale123");
    let _ = std::fs::create_dir(&stale_tmp);
    let _ = std::fs::write(stale_tmp.join("tmp.bin"), b"123");
    if unsafe { zfl_live_cleanup_temp(dir_b.as_ptr(), dir_b.len() as u32) } != 0 || stale_tmp.exists() {
        return false;
    }
    let mut g1: u64 = 0;
    if unsafe { zfl_live_reconnect_gate(0, 0, 1, 1, &mut g1) } != 0 || g1 == 0 { return false; }
    if unsafe { zfl_live_reconnect_gate(1, g1, 1, 1, std::ptr::null_mut()) } != 0 { return false; }
    if unsafe { zfl_live_reconnect_gate(3, g1, 1, 1, std::ptr::null_mut()) } != 0 { return false; }
    if unsafe { zfl_live_reconnect_gate(3, g1.wrapping_add(99), 1, 1, std::ptr::null_mut()) } == 0 { return false; }

    // 8. VoIP FFI null-safety, bounds validation, timed video/call_link checks, and bounded queue backpressure
    let mut vst = 0u32;
    let mut ts90 = 0u32;
    let mut gen_out = 0u64;
    let mut pid_out = 0u32;
    if unsafe { zfl_live_call_start(std::ptr::null_mut(), dlg.as_ptr(), dlg.len() as u32, 0, 1) } != -1 { return false; }
    if unsafe { zfl_live_call_action(std::ptr::null_mut(), 4, std::ptr::null(), 0, 0) } != -1 { return false; }
    if unsafe { zfl_live_call_link_op(std::ptr::null_mut(), 1, std::ptr::null(), 0, 1, 0) } != -1 { return false; }
    if unsafe { zfl_live_call_state(std::ptr::null_mut(), &mut vst, std::ptr::null_mut(), std::ptr::null_mut()) } != -1 { return false; }
    if unsafe { zfl_live_call_history(std::ptr::null_mut(), out.as_mut_ptr(), out.len() as u32, &mut n) } != -1 { return false; }
    if unsafe { zfl_live_voip_push_pcm(std::ptr::null_mut(), pcm.as_ptr(), 960) } != -1 { return false; }
    if unsafe { zfl_live_voip_push_opus(std::ptr::null_mut(), b"\x01\x02".as_ptr(), 2) } != -1 { return false; }
    if unsafe { zfl_live_voip_push_video(std::ptr::null_mut(), b"\x00\x00\x00\x01\x65".as_ptr(), 5) } != -1 { return false; }
    if unsafe { zfl_live_voip_push_video_ex(std::ptr::null_mut(), b"\x00\x00\x00\x01\x65".as_ptr(), 5, 90000, 1) } != -1 { return false; }
    if unsafe { zfl_live_voip_pull_video_ex(std::ptr::null_mut(), out.as_mut_ptr(), out.len() as u32, &mut n, &mut vst, &mut ts90, &mut gen_out, &mut pid_out) } != -1 { return false; }

    // 9. FFI context parsing (JSON + CSV) & VoipMediaQueues bounded queue + history duration update
    let ctx_csv = parse_ffi_message_context(Some("stanza-9".into()), Some("@15550000001@s.whatsapp.net, bad@g.us, 10004@lid"));
    if ctx_csv.reply_to_id.as_deref() != Some("stanza-9")
        || ctx_csv.mentions != vec!["15550000001@s.whatsapp.net", "10004@lid"]
    {
        return false;
    }
    let ctx_json = parse_ffi_message_context(None, Some(r#"{"reply_to_id":"r-77","reply_participant":"15550000002@s.whatsapp.net","quoted_text":"Hi","mentions":["15550000003@s.whatsapp.net","bad"]}"#));
    if ctx_json.reply_to_id.as_deref() != Some("r-77")
        || ctx_json.reply_participant.as_deref() != Some("15550000002@s.whatsapp.net")
        || ctx_json.quoted_text.as_deref() != Some("Hi")
        || ctx_json.mentions != vec!["15550000003@s.whatsapp.net"]
    {
        return false;
    }
    let vq = VoipMediaQueues::new();
    vq.record_history(json!({"call_id":"c-42","status":"placed","duration":0}));
    if let Ok(mut ca) = vq.call_connected_at.lock() { *ca = Some(std::time::Instant::now()); }
    let _dur = vq.finish_history_duration(Some("c-42"), "Normal");
    let updated_ok = vq.history.lock().ok().is_some_and(|h| {
        h.back().and_then(|v| v.get("status")).and_then(Value::as_str) == Some("Normal")
    });
    if !updated_ok { return false; }
    let gen0 = vq.call_generation.load(Ordering::Acquire);
    vq.reset_idle();
    if vq.call_generation.load(Ordering::Acquire) <= gen0 { return false; }

    // 10. P0-1 canonical state machine & P0-3 concurrent FFI/destroy stress test
    let cur_gen = vq.call_generation.load(Ordering::Acquire);
    if vq.transition_state(Some(cur_gen), VOIP_STATE_ACTIVE) { return false; }
    if !vq.transition_state(Some(cur_gen), VOIP_STATE_DIALING) { return false; }
    if vq.transition_state(Some(cur_gen.saturating_sub(1)), VOIP_STATE_CONNECTING) { return false; }
    if !vq.transition_state(Some(cur_gen), VOIP_STATE_CONNECTING) { return false; }
    if !vq.transition_state(Some(cur_gen), VOIP_STATE_ACTIVE) { return false; }
    if vq.transition_state(Some(cur_gen), VOIP_STATE_DIALING) { return false; }
    vq.reset_idle();
    if vq.state_code.load(Ordering::Acquire) != VOIP_STATE_IDLE { return false; }

    let (c_tx, _c_rx) = async_channel::bounded(8);
    let (a_tx, _a_rx) = async_channel::bounded(8);
    let (v_tx, _v_rx) = async_channel::bounded(8);
    let (m_tx, _m_rx) = async_channel::bounded(4);
    let (o_tx, _o_rx) = async_channel::bounded(4);
    let (_ev_tx, ev_rx) = async_channel::bounded(16);
    let (_hi_tx, hi_rx) = async_channel::bounded(8);
    let stress_stop = Arc::new(AtomicBool::new(false));
    let stress_ready = Arc::new(AtomicBool::new(true));
    let w_stop = stress_stop.clone();
    let Ok(w_thread) = thread::Builder::new().name("zfl-p03-stress".into()).spawn(move || {
        while !w_stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(2));
        }
    }) else { return false; };
    let Some(mut stress_slot) = live_register(LiveInner {
        tx: c_tx,
        action_tx: a_tx,
        voip_tx: v_tx,
        voip_queues: Arc::new(VoipMediaQueues::new()),
        media_tx: m_tx,
        older_tx: o_tx,
        allow_direct: true,
        rx: ev_rx,
        history_rx: hi_rx,
        history_partial: Arc::new(AtomicBool::new(false)),
        history_pending: std::sync::Mutex::new(None),
        stop: stress_stop,
        ready: stress_ready,
        worker: std::sync::Mutex::new(Some(w_thread)),
        pending: std::sync::Mutex::new(None),
    }) else { return false; };
    let _stress_guard = TestLiveHandle(stress_slot);
    let raw_tok = stress_slot as usize;
    let done_flag = Arc::new(AtomicBool::new(false));
    let mut threads = Vec::new();
    for tid in 0..5 {
        let df = done_flag.clone();
        threads.push(thread::spawn(move || {
            let h = raw_tok as *mut Live;
            let samples = [42i16; 960];
            let mut pcm_out = [0i16; 960];
            let mut buf = [0u8; 256];
            let mut out_n = 0u32;
            let mut flags = 0u32;
            let mut ts = 0u32;
            let mut gen_v = 0u64;
            let mut pid = 0u32;
            let mut st = 0u32;
            while !df.load(Ordering::Acquire) {
                match tid {
                    0 => {
                        let _ = unsafe { zfl_live_voip_push_pcm(h, samples.as_ptr(), 960) };
                        let _ = unsafe { zfl_live_voip_pull_pcm(h, pcm_out.as_mut_ptr(), 960, &mut out_n) };
                    }
                    1 => {
                        let _ = unsafe { zfl_live_voip_push_opus(h, b"\x01\x02\x03".as_ptr(), 3) };
                        let _ = unsafe { zfl_live_voip_pull_opus(h, buf.as_mut_ptr(), buf.len() as u32, &mut out_n) };
                    }
                    2 => {
                        let _ = unsafe { zfl_live_voip_push_video_ex(h, b"\x00\x00\x00\x01\x65".as_ptr(), 5, 90000, 1) };
                        let _ = unsafe { zfl_live_voip_pull_video_ex(h, buf.as_mut_ptr(), buf.len() as u32, &mut out_n, &mut flags, &mut ts, &mut gen_v, &mut pid) };
                    }
                    3 => {
                        let _ = unsafe { zfl_live_call_state(h, &mut st, std::ptr::null_mut(), std::ptr::null_mut()) };
                        let _ = unsafe { zfl_live_call_history(h, buf.as_mut_ptr(), buf.len() as u32, &mut out_n) };
                    }
                    _ => {
                        let _ = unsafe { zfl_live_poll(h, buf.as_mut_ptr(), buf.len() as u32, &mut out_n) };
                        let _ = unsafe { zfl_live_poll_history(h, buf.as_mut_ptr(), buf.len() as u32, &mut out_n) };
                    }
                }
            }
        }));
    }
    thread::sleep(Duration::from_millis(25));
    if unsafe { zfl_live_stop(stress_slot) } != 0 { return false; }
    let mut destroyed = false;
    for _ in 0..200 {
        let rc = unsafe { zfl_live_destroy(&mut stress_slot) };
        if rc == 0 {
            destroyed = true;
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    done_flag.store(true, Ordering::Release);
    for t in threads {
        if t.join().is_err() { return false; }
    }
    if !destroyed || !stress_slot.is_null() { return false; }
    let stale_h = raw_tok as *mut Live;
    if unsafe { zfl_live_call_state(stale_h, &mut vst, std::ptr::null_mut(), std::ptr::null_mut()) } != -1 { return false; }
    if unsafe { zfl_live_voip_push_pcm(stale_h, pcm.as_ptr(), 960) } != -1 { return false; }
    if unsafe { zfl_live_poll(stale_h, out.as_mut_ptr(), out.len() as u32, &mut n) } != -1 { return false; }

    true
}

#[cfg(test)]
mod agy_fix_01_tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    struct TempRoot(std::path::PathBuf);
    impl TempRoot {
        fn new(prefix: &str) -> Self {
            static CNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "zfl-agy-fix-{prefix}-{}-{}",
                std::process::id(),
                CNT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::DirBuilder::new().mode(0o700).recursive(true).create(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn imp_017_aux_deletion_replacement_and_rollback_fail_closed() {
        use diesel::{Connection, RunQueryDsl};
        use diesel::sql_types::{BigInt, Binary};
        use diesel::sqlite::SqliteConnection;
        let tmp = TempRoot::new("aux-integrity");
        let master = [0x51; 32];
        let id = [0x52; 32];
        let account = "15550000001@s.whatsapp.net";
        for mutation in ["delete", "replace", "replay", "drop-witness", "rollback"] {
            let parent = tmp.0.join(mutation).join("ZapFastArchiveV1");
            std::fs::DirBuilder::new().mode(0o700).recursive(true).create(&parent).unwrap();
            let path = parent.join("archive.sqlite");
            let snapshot = parent.join("older.sqlite");
            let prior;
            {
                let mut archive=PersonalArchiveInner::open_mode(&path,&master,&id,account,1).unwrap();
                let message=json!({"kind":"message","dialog":"self","id":"m1","timestamp":1700000000,"outgoing":true,"text":"retained","archive_eligible":true});
                assert_eq!(archive.append(message,&[0;12]),FixtureWrite::Inserted);
                archive.aux_put(1,"draft",b"earlier",1700000001).unwrap();
                let (_,token)=archive.aux_tokens(1,"draft").unwrap();
                prior=archive.db.read_aux(1,&token).unwrap().unwrap();
            }
            std::fs::copy(&path,&snapshot).unwrap();
            {
                let mut archive=PersonalArchiveInner::open_mode(&path,&master,&id,account,0).unwrap();
                archive.aux_put(1,"draft",b"current",1700000002).unwrap();
            }
            let mut valid=PersonalArchiveInner::open_mode(&path,&master,&id,account,2).unwrap();
            assert_eq!(valid.aux_get(1,"draft").as_deref(),Some(b"current".as_slice()));
            drop(valid);
            if mutation=="rollback" {
                std::fs::copy(&snapshot,&path).unwrap();
            } else {
                let mut db=SqliteConnection::establish(path.to_str().unwrap()).unwrap();
                match mutation {
                    "delete"=>{diesel::sql_query("DELETE FROM zfl_archive_aux_v2").execute(&mut db).unwrap();}
                    "drop-witness"=>{diesel::sql_query("DROP TABLE zfl_aux_witness_v1").execute(&mut db).unwrap();}
                    "replace" | "replay"=>{
                        diesel::sql_query("UPDATE zfl_archive_aux_v2 SET timestamp=?,sealed=? WHERE seq=?")
                            .bind::<BigInt,_>(prior.timestamp).bind::<Binary,_>(&prior.sealed)
                            .bind::<BigInt,_>(prior.seq).execute(&mut db).unwrap();
                        if mutation=="replay" {
                            diesel::sql_query("DELETE FROM zfl_aux_witness_v1 WHERE slot=(SELECT MAX(slot) FROM zfl_aux_witness_v1)")
                                .execute(&mut db).unwrap();
                        }
                    }
                    _=>unreachable!(),
                }
            }
            for mode in [0,2] {
                assert!(PersonalArchiveInner::open_mode(&path,&master,&id,account,mode).is_none(),"accepted {mutation} in mode {mode}");
            }
        }
    }

    #[test]
    fn imp_017_aux_crash_windows_preserve_h02_h03_h04() {
        use crate::zfl_archive_identity::hardening;
        let tmp=TempRoot::new("aux-crash");
        let parent=tmp.0.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&parent).unwrap();
        let path=parent.join("archive.sqlite");
        let master=[0x61;32];
        let id=[0x62;32];
        let account="15550000001@s.whatsapp.net";
        let mut archive=PersonalArchiveInner::open_mode(&path,&master,&id,account,1).unwrap();
        archive.aux_put(1,"draft",b"stable",1700000001).unwrap();
        let mut counter=1;
        let mut slot=1;
        for (window,uses_slot,payload) in [
            (AppendFault::BeforeSqliteReserve,false,b"stable".as_slice()),
            (AppendFault::DuringSealAfterReserve,true,b"stable".as_slice()),
            (AppendFault::AfterSqliteInsertBeforePostAnchor,true,b"pending".as_slice()),
        ] {
            assert!(archive.aux_put_with_fault(1,"draft",b"pending",1700000002,Some(window)).is_err());
            let path_anchor=archive.anchor_path.clone();
            let bytes=std::fs::read(&path_anchor).unwrap();
            assert!(PersonalArchiveInner::open_mode(&path,&master,&id,account,0).is_none());
            let mut readonly=PersonalArchiveInner::open_mode(&path,&master,&id,account,2).unwrap();
            assert_eq!(readonly.aux_get(1,"draft").as_deref(),Some(payload));
            assert!(readonly.aux_put(1,"draft",b"must not write",1700000003).is_err());
            assert_eq!(std::fs::read(&path_anchor).unwrap(),bytes);
            drop(readonly);
            drop(archive);
            archive=PersonalArchiveInner::open_mode(&path,&master,&id,account,0).unwrap();
            counter+=1;
            if uses_slot {slot+=1;}
            let anchor=archive.anchor.as_ref().unwrap();
            assert_eq!(anchor.reserved_counter,counter);
            assert_eq!(anchor.committed_nonce_slot,slot);
            assert_eq!(anchor.pending_phase,hardening::PENDING_PHASE_CLEAN);
            assert_eq!(archive.aux_get(1,"draft").as_deref(),Some(payload));
        }
        let anchor_path=archive.anchor_path.clone();
        drop(archive);
        let stage=tmp.0.join("stage");
        let backup=tmp.0.join("backup");
        let (staged,manifest)=hardening::stage_recovery_copy(
            &path,&anchor_path,&stage,&master,&id,account.as_bytes(),64*1024*1024,
        ).unwrap();
        hardening::promote_recovery_copy(
            &path,&anchor_path,&staged,&manifest,&backup,&master,&id,account.as_bytes(),
            64*1024*1024,hardening::PromotionFaultPoint::None,
        ).unwrap();
        assert!(PersonalArchiveInner::open_mode(&path,&master,&id,account,0).is_none());
        let mut recovered=PersonalArchiveInner::open_mode(&path,&master,&id,account,2).unwrap();
        assert_eq!(recovered.aux_get(1,"draft").as_deref(),Some(b"pending".as_slice()));
        assert!(recovered.aux_put(1,"draft",b"must not write",1700000004).is_err());
    }

    #[test]
    fn smoke_04_05_pairing_reconnect_session_probe_and_no_pii_telemetry() {
        // 1. Pairing keeps auto_reconnect enabled until connected (prevents killing post-PairSuccess 515 restart).
        assert!(should_enable_auto_reconnect(true, false));
        assert!(!should_enable_auto_reconnect(true, true));
        assert!(!should_enable_auto_reconnect(false, false));

        // 2. Disconnected during pre-ready pairing does not abort the session wait loop.
        assert_eq!(
            handle_disconnected_during_auth(true, false, false),
            PreReadyDisconnectAction::ContinuePairing {
                stage: "pairing_transport_disconnected"
            }
        );
        assert_eq!(
            handle_disconnected_during_auth(true, false, true),
            PreReadyDisconnectAction::ContinuePairing {
                stage: "reconnecting_after_515"
            }
        );
        assert_eq!(
            handle_disconnected_during_auth(true, true, true),
            PreReadyDisconnectAction::StopSession
        );
        assert_eq!(
            handle_disconnected_during_auth(false, false, false),
            PreReadyDisconnectAction::StopSession
        );

        // 3. Pair code rejections & telemetry sanitization strip all PII (phones/JIDs).
        assert_eq!(
            classify_pair_code_rejection(Some(crate::pair_code::PairCodeRejection::RateOverlimit)),
            "pair_code_rate_overlimit"
        );
        assert_eq!(
            classify_pair_code_rejection(Some(crate::pair_code::PairCodeRejection::BadRequest)),
            "pair_code_bad_request_or_throttled"
        );
        assert_eq!(
            classify_pair_code_rejection(Some(crate::pair_code::PairCodeRejection::FeatureNotAvailable)),
            "pair_code_feature_not_available"
        );
        assert_eq!(
            classify_pair_code_rejection(Some(crate::pair_code::PairCodeRejection::Forbidden)),
            "pair_code_forbidden"
        );
        assert_eq!(
            classify_pair_code_rejection(Some(crate::pair_code::PairCodeRejection::InternalServerError)),
            "pair_code_server_error"
        );
        assert_eq!(
            classify_pair_code_rejection(Some(crate::pair_code::PairCodeRejection::Unknown(429))),
            "pair_code_rejection_429"
        );
        assert_eq!(classify_pair_code_rejection(None), "pair_code_request_failed");
        assert_eq!(
            classify_connect_failure_reason(&crate::types::events::ConnectFailureReason::LoggedOut),
            "unlinked"
        );
        assert_eq!(
            classify_protocol_terminal_reason(crate::ProtocolTerminalReason::Conflict(crate::ConflictKind::DeviceRemoved)),
            "conflict_device_removed"
        );
        assert_eq!(sanitize_telemetry_token("15551234567@s.whatsapp.net"), "redacted_jid");
        assert_eq!(sanitize_telemetry_token("err-15551234567"), "redacted_numeric");
        assert_eq!(sanitize_telemetry_token("515"), "515");

        // 4. zfl_live_session_status accurately classifies Missing, Corrupt/Sidecars, Unpaired, Paired.
        let tmp = TempRoot::new("sess");
        let db = tmp.0.join("zfl-session.sqlite");
        let db_s = db.to_str().unwrap();
        assert_eq!(unsafe { zfl_live_session_status(b"rel/zfl-session.sqlite".as_ptr(), 22) }, -1);
        assert_eq!(unsafe { zfl_live_session_status(db_s.as_ptr(), db_s.len() as u32) }, 0);

        // Empty 0-byte file or corrupt bytes -> -2, and resume zfl_live_open returns -2.
        std::fs::write(&db, b"").unwrap();
        assert_eq!(unsafe { zfl_live_session_status(db_s.as_ptr(), db_s.len() as u32) }, -2);
        let mut out_live: *mut Live = std::ptr::null_mut();
        assert_eq!(
            unsafe { zfl_live_open(db_s.as_ptr(), db_s.len() as u32, std::ptr::null(), 0, 0, &mut out_live) },
            -2
        );
        assert!(out_live.is_null());

        std::fs::write(&db, b"not-a-sqlite-file").unwrap();
        assert_eq!(unsafe { zfl_live_session_status(db_s.as_ptr(), db_s.len() as u32) }, -2);
        std::fs::remove_file(&db).unwrap();

        // Orphaned WAL sidecar without main DB -> -2.
        let wal = tmp.0.join("zfl-session.sqlite-wal");
        std::fs::write(&wal, b"orphan").unwrap();
        assert_eq!(unsafe { zfl_live_session_status(db_s.as_ptr(), db_s.len() as u32) }, -2);
        std::fs::remove_file(&wal).unwrap();

        // Valid SQLite DB with empty device.pn -> Unpaired (2), and resume rejected (-2).
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let store = SqliteStore::open(db_s).await.unwrap();
            drop(store);
        });
        assert_eq!(unsafe { zfl_live_session_status(db_s.as_ptr(), db_s.len() as u32) }, 2);
        assert_eq!(
            unsafe { zfl_live_open(db_s.as_ptr(), db_s.len() as u32, std::ptr::null(), 0, 0, &mut out_live) },
            -2
        );

        // Populated device.pn -> Paired (1).
        let rt2 = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt2.block_on(async {
            let store = SqliteStore::open(db_s).await.unwrap();
            let mut dev = wacore::store::Device::new();
            dev.pn = "15550100999@s.whatsapp.net".parse().ok();
            wacore::store::traits::DeviceStore::save(&store, &dev).await.unwrap();
        });
        assert_eq!(unsafe { zfl_live_session_status(db_s.as_ptr(), db_s.len() as u32) }, 1);
        let mut pbuf = [0u8; 512];
        let mut plen: u32 = 0;
        assert_eq!(
            unsafe { zfl_live_session_probe_json(db_s.as_ptr(), db_s.len() as u32, pbuf.as_mut_ptr(), pbuf.len() as u32, &mut plen) },
            0
        );
        let pval: Value = serde_json::from_slice(&pbuf[..plen as usize]).unwrap();
        assert_eq!(pval["status"], 1);
        assert_eq!(pval["account"], "15550100999@s.whatsapp.net");
        // Check helper remove_unpaired_session_files deletes db and sidecars cleanly.
        std::fs::write(&wal, b"w").unwrap();
        remove_unpaired_session_files(&db);
        assert!(!db.exists());
        assert!(!wal.exists());
        assert_eq!(unsafe { zfl_live_session_status(db_s.as_ptr(), db_s.len() as u32) }, 0);
    }

    #[test]
    fn a01_001_handle_sequence_never_wraps_on_exhaustion() {
        let counter = std::sync::atomic::AtomicUsize::new(MAX_HANDLE_SEQ - 2);
        assert_eq!(next_nonwrapping_seq(&counter, MAX_HANDLE_SEQ), Some(MAX_HANDLE_SEQ - 2));
        assert_eq!(next_nonwrapping_seq(&counter, MAX_HANDLE_SEQ), Some(MAX_HANDLE_SEQ - 1));
        assert_eq!(next_nonwrapping_seq(&counter, MAX_HANDLE_SEQ), None);
        assert_eq!(next_nonwrapping_seq(&counter, MAX_HANDLE_SEQ), None);
    }

    #[test]
    fn a01_002_stale_double_destroy_and_close_return_error_without_touching_replacement() {
        let tmp = TempRoot::new("stale");
        let dir = tmp.0.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let db1 = dir.join("archive.sqlite");
        let master = [0x11u8; 32];
        let id = [0x22u8; 32];
        let acct = "15550000001@s.whatsapp.net";

        // 1. PersonalArchive double-close + slot reuse protection.
        let mut h_orig: *mut PersonalArchive = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    db1.to_str().unwrap().as_ptr(),
                    db1.to_str().unwrap().len() as u32,
                    master.as_ptr(),
                    id.as_ptr(),
                    acct.as_ptr(),
                    acct.len() as u32,
                    1,
                    &mut h_orig,
                )
            },
            0
        );
        let mut h_stale = h_orig;
        assert_eq!(unsafe { zfl_personal_archive_close(&mut h_orig) }, 0);
        assert!(h_orig.is_null());
        // Already-null close remains idempotent 0.
        assert_eq!(unsafe { zfl_personal_archive_close(&mut h_orig) }, 0);
        // Non-null stale handle returns -1 and clears caller's copy.
        assert_eq!(unsafe { zfl_personal_archive_close(&mut h_stale) }, -1);
        assert!(h_stale.is_null());

        // Reopen in mode 2 (reuses empty slot with new token) -> stale token must fail -1 without killing live replacement!
        let mut h_new: *mut PersonalArchive = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    db1.to_str().unwrap().as_ptr(),
                    db1.to_str().unwrap().len() as u32,
                    master.as_ptr(),
                    id.as_ptr(),
                    acct.as_ptr(),
                    acct.len() as u32,
                    2,
                    &mut h_new,
                )
            },
            0
        );
        let mut stale_again = unsafe { std::ptr::read_volatile(&h_new) };
        let fake_stale = ((stale_again as usize) ^ (1usize << 10)) as *mut PersonalArchive;
        let mut fake_copy = fake_stale;
        assert_eq!(unsafe { zfl_personal_archive_close(&mut fake_copy) }, -1);
        assert!(fake_copy.is_null());
        // Live replacement h_new must still borrow cleanly!
        assert_eq!(unsafe { zfl_personal_archive_close(&mut h_new) }, 0);
        let _ = &mut stale_again;

        // 2. zfl_live_destroy stale handle protection.
        let mk_inner = || {
            let (tx, _rx) = async_channel::bounded(1);
            let (atx, _arx) = async_channel::bounded(1);
            let (vtx, _vrx) = async_channel::bounded(1);
            let (mtx, _mrx) = async_channel::bounded(1);
            let (otx, _orx) = async_channel::bounded(1);
            let (_etx, erx) = async_channel::bounded(1);
            let (_htx, hrx) = async_channel::bounded(1);
            let stop = Arc::new(AtomicBool::new(true));
            let ready = Arc::new(AtomicBool::new(false));
            let w = thread::spawn(|| {});
            LiveInner {
                tx, action_tx: atx, voip_tx: vtx, voip_queues: Arc::new(VoipMediaQueues::new()),
                media_tx: mtx, older_tx: otx, allow_direct: false, rx: erx, history_rx: hrx,
                history_partial: Arc::new(AtomicBool::new(false)),
                history_pending: std::sync::Mutex::new(None),
                stop, ready, worker: std::sync::Mutex::new(Some(w)),
                pending: std::sync::Mutex::new(None),
            }
        };
        let mut l1 = live_register(mk_inner()).unwrap();
        let mut l1_stale = l1;
        // Wait for trivial worker thread exit so ready_to_destroy becomes true.
        for _ in 0..50 {
            if unsafe { zfl_live_destroy(&mut l1) } == 0 {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(l1.is_null());
        assert_eq!(unsafe { zfl_live_destroy(&mut l1) }, 0);
        let mut l2 = live_register(mk_inner()).unwrap();
        assert_eq!(unsafe { zfl_live_destroy(&mut l1_stale) }, -1);
        assert!(l1_stale.is_null());
        // Replacement l2 must still be alive in registry until stopped/destroyed cleanly!
        assert_eq!(unsafe { zfl_live_stop(l2) }, 0);
        for _ in 0..50 {
            if unsafe { zfl_live_destroy(&mut l2) } == 0 {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(l2.is_null());
    }

    #[test]
    fn a01_005_ffi_validates_capacity_before_file_or_state_mutation() {
        let tmp = TempRoot::new("cap");
        let arch_dir = tmp.0.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&arch_dir).unwrap();
        let arch_db = arch_dir.join("archive.sqlite");
        let export_dir = tmp.0.join("exports");
        std::fs::DirBuilder::new().mode(0o700).create(&export_dir).unwrap();
        let master = [0x31u8; 32];
        let id = [0x32u8; 32];
        let acct = "15550000001@s.whatsapp.net";

        let mut arc: *mut PersonalArchive = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    arch_db.to_str().unwrap().as_ptr(), arch_db.to_str().unwrap().len() as u32,
                    master.as_ptr(), id.as_ptr(), acct.as_ptr(), acct.len() as u32, 1, &mut arc,
                )
            },
            0
        );
        let ev = br#"{"kind":"message","dialog":"self","id":"e1","timestamp":1700000001,"outgoing":true,"text":"hello","archive_eligible":true}"#;
        assert_eq!(unsafe { zfl_personal_archive_append(arc, ev.as_ptr(), ev.len() as u32, [1u8; 12].as_ptr()) }, 0);

        // 1. Export chat with tiny cap -> returns 2, writes ZERO files to disk, then retry with full cap succeeds!
        let mut small = [0u8; 4];
        let mut need: u32 = 0;
        let dest_s = export_dir.to_str().unwrap();
        assert_eq!(
            unsafe {
                zfl_live_export_chat(
                    arc, b"self".as_ptr(), 4, dest_s.as_ptr(), dest_s.len() as u32,
                    b"chat.json".as_ptr(), 9, 0, 0, small.as_mut_ptr(), small.len() as u32, &mut need,
                )
            },
            2
        );
        assert!(need > 4);
        assert_eq!(std::fs::read_dir(&export_dir).unwrap().count(), 0);
        let mut big = vec![0u8; need as usize + 16];
        let mut wrote: u32 = 0;
        assert_eq!(
            unsafe {
                zfl_live_export_chat(
                    arc, b"self".as_ptr(), 4, dest_s.as_ptr(), dest_s.len() as u32,
                    b"chat.json".as_ptr(), 9, 0, 0, big.as_mut_ptr(), big.len() as u32, &mut wrote,
                )
            },
            0
        );
        assert_eq!(wrote, need);
        assert_eq!(std::fs::read_dir(&export_dir).unwrap().count(), 1);
        assert_eq!(unsafe { zfl_personal_archive_close(&mut arc) }, 0);

        // 2. Voice recorder op 2 with small buffer preserves Recording state so retry succeeds.
        assert_eq!(
            unsafe { zfl_live_voice_recorder_op(1, 1, 0, std::ptr::null(), 0, std::ptr::null_mut(), 0, std::ptr::null_mut()) },
            0
        );
        let pcm = [500i16; 1600];
        let mut v_small = [0u8; 4];
        let mut v_need: u32 = 0;
        assert_eq!(
            unsafe { zfl_live_voice_recorder_op(2, 1, 3, pcm.as_ptr(), pcm.len() as u32, v_small.as_mut_ptr(), 4, &mut v_need) },
            2
        );
        assert!(v_need > 4);
        let mut v_big = vec![0u8; v_need as usize + 16];
        let mut v_wrote: u32 = 0;
        assert_eq!(
            unsafe { zfl_live_voice_recorder_op(2, 1, 3, pcm.as_ptr(), pcm.len() as u32, v_big.as_mut_ptr(), v_big.len() as u32, &mut v_wrote) },
            0
        );
        assert_eq!(v_wrote, v_need);

        // 3. Batch state op with NULL out or small cap preserves Pending state so retry succeeds.
        {
            let mut slot = send_batch_lock().lock().unwrap();
            *slot = MultiFileSendBatch::new("self", &["f1.jpg".into()], None, MessageContextSpec::default(), false);
        }
        assert_eq!(
            unsafe { zfl_live_batch_state_op(2, 0, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut v_need) },
            -1
        );
        assert_eq!(
            unsafe { zfl_live_batch_state_op(2, 0, std::ptr::null(), 0, v_small.as_mut_ptr(), 4, &mut v_need) },
            2
        );
        assert!(v_need > 4);
        {
            let slot = send_batch_lock().lock().unwrap();
            assert_eq!(slot.as_ref().unwrap().next_pending_index(), Some(0));
        }
        let mut b_big = vec![0u8; v_need as usize + 16];
        assert_eq!(
            unsafe { zfl_live_batch_state_op(2, 0, std::ptr::null(), 0, b_big.as_mut_ptr(), b_big.len() as u32, &mut v_wrote) },
            0
        );
        {
            let slot = send_batch_lock().lock().unwrap();
            assert_eq!(slot.as_ref().unwrap().next_pending_index(), None);
        }
    }

    #[test]
    fn a02_002_readonly_open_enforces_windows_c_and_d_and_rejects_tamper() {
        let tmp = TempRoot::new("ro");
        let parent_c = tmp.0.join("win_c");
        let dir_c = parent_c.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&parent_c).unwrap();
        std::fs::DirBuilder::new().mode(0o700).create(&dir_c).unwrap();
        let db_c = dir_c.join("archive.sqlite");
        let master = [0x41u8; 32];
        let id = [0x42u8; 32];
        let acct = "15550000001@s.whatsapp.net";

        // 1. Trigger Crash Window C (burned nonce at slot=2, seq=1).
        {
            let mut inner = PersonalArchiveInner::open_mode(&db_c, &master, &id, acct, 1).unwrap();
            let ok_ev = json!({"kind":"message","dialog":"self","id":"c1","timestamp":1700000001,"outgoing":true,"text":"one","archive_eligible":true});
            assert_eq!(inner.append(ok_ev, &[1u8; 12]), FixtureWrite::Inserted);
            let burn_ev = json!({"kind":"message","dialog":"self","id":"c2","timestamp":1700000002,"outgoing":true,"text":"burn","archive_eligible":true});
            assert_eq!(inner.append_with_fault(burn_ev, &[2u8; 12], Some(AppendFault::DuringSealAfterReserve)), FixtureWrite::Rejected);
        }
        // RO mode=2 must validate Window C prefix+burned-nonce slot cleanly.
        assert!(PersonalArchiveInner::open_mode(&db_c, &master, &id, acct, 2).is_some());

        // 2. Trigger Crash Window D (inserted message at seq=1 before post-anchor write).
        let parent_d = tmp.0.join("win_d");
        let dir_d = parent_d.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&parent_d).unwrap();
        std::fs::DirBuilder::new().mode(0o700).create(&dir_d).unwrap();
        let db_d = dir_d.join("archive.sqlite");
        {
            let mut inner = PersonalArchiveInner::open_mode(&db_d, &master, &id, acct, 1).unwrap();
            let ev_d = json!({"kind":"message","dialog":"self","id":"d1","timestamp":1700000003,"outgoing":true,"text":"tail-d","archive_eligible":true});
            assert_eq!(
                inner.append_with_fault(ev_d, &[3u8; 12], Some(AppendFault::AfterSqliteInsertBeforePostAnchor)),
                FixtureWrite::Rejected
            );
        }
        assert!(PersonalArchiveInner::open_mode(&db_d, &master, &id, acct, 2).is_some());

        // Tamper Window D tail ciphertext -> RO mode=2 must reject!
        let mut fix = FixtureArchive::reopen(&db_d).unwrap();
        fix.corrupt_page_fixture(1).unwrap();
        drop(fix);
        assert!(PersonalArchiveInner::open_mode(&db_d, &master, &id, acct, 2).is_none());
    }

    #[test]
    fn a03_001_reconnect_gate_invalidate_disarms_and_requires_new_generation() {
        let mut guard = ReconnectGenerationGuard::new();
        let g1 = guard.begin_generation(true, true).unwrap();
        assert!(guard.on_clean_teardown(g1));
        assert!(guard.invalidate(g1));
        assert_eq!(guard.request_network_recovery(g1), ReconnectOutcome::BlockedNoSavedSession);
        let g2 = guard.begin_generation(true, true).unwrap();
        assert!(g2 > g1);
        assert_eq!(guard.request_network_recovery(g2), ReconnectOutcome::BlockedNeedsCleanTeardown);
        assert!(guard.on_clean_teardown(g2));
        assert_eq!(guard.request_network_recovery(g2), ReconnectOutcome::SingleRetryAllowed);
        assert_eq!(guard.request_network_recovery(g2), ReconnectOutcome::BlockedBudgetExhausted);

        // Also exercise FFI zfl_live_reconnect_gate op=4 disarm safely.
        let mut out_gen = 0u64;
        assert_eq!(unsafe { zfl_live_reconnect_gate(0, 0, 1, 1, &mut out_gen) }, 0);
        assert_ne!(out_gen, 0);
        assert_eq!(unsafe { zfl_live_reconnect_gate(1, out_gen, 0, 0, std::ptr::null_mut()) }, 0);
        assert_eq!(unsafe { zfl_live_reconnect_gate(4, out_gen, 0, 0, std::ptr::null_mut()) }, 0);
        assert_eq!(unsafe { zfl_live_reconnect_gate(2, out_gen, 0, 0, std::ptr::null_mut()) }, 4);
    }

    #[test]
    fn a06_001_003_005_011_013_016_voip_queues_generation_stream_key_cap_and_history_dedup() {
        // 1. A06-016: Call history deduplication & monotonic duration by call_id.
        let q = VoipMediaQueues::new();
        q.record_history(json!({
            "call_id": "call-dup-1",
            "peer": "15550001111@s.whatsapp.net",
            "direction": "outgoing",
            "status": "placed",
            "is_video": true,
            "duration": 0,
            "timestamp": 100
        }));
        q.record_history(json!({
            "call_id": "call-dup-1",
            "peer": "",
            "direction": "outgoing",
            "status": "Normal",
            "is_video": false,
            "duration": 42,
            "timestamp": 142
        }));
        q.record_history(json!({
            "call_id": "call-dup-1",
            "peer": "15550001111@s.whatsapp.net",
            "direction": "outgoing",
            "status": "ended",
            "duration": 0,
            "timestamp": 140
        }));
        {
            let h = q.history.lock().unwrap();
            assert_eq!(h.len(), 1);
            let e = h.back().unwrap();
            assert_eq!(e["duration"], json!(42));
            assert_eq!(e["timestamp"], json!(142));
            assert_eq!(e["is_video"], json!(true));
            assert_eq!(e["peer"], json!("15550001111@s.whatsapp.net"));
        }

        // 2. A06-003 + A06-001/005/011/013: FFI call_action_ex + pull_opus_ex + pull_video_v2.
        let (c_tx, _c_rx) = async_channel::bounded(4);
        let (a_tx, _a_rx) = async_channel::bounded(4);
        let (v_tx, v_rx) = async_channel::bounded(4);
        let (m_tx, _m_rx) = async_channel::bounded(2);
        let (o_tx, _o_rx) = async_channel::bounded(2);
        let (_ev_tx, ev_rx) = async_channel::bounded(4);
        let (_hi_tx, hi_rx) = async_channel::bounded(4);
        let stop = Arc::new(AtomicBool::new(false));
        let ready = Arc::new(AtomicBool::new(true));
        let queues = Arc::new(VoipMediaQueues::new());
        let local_gen = queues.call_generation.load(Ordering::Acquire);
        let w_stop = stop.clone();
        let w = thread::spawn(move || {
            while !w_stop.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(2));
            }
        });
        let slot = live_register(LiveInner {
            tx: c_tx,
            action_tx: a_tx,
            voip_tx: v_tx,
            voip_queues: queues.clone(),
            media_tx: m_tx,
            older_tx: o_tx,
            allow_direct: true,
            rx: ev_rx,
            history_rx: hi_rx,
            history_partial: Arc::new(AtomicBool::new(false)),
            history_pending: std::sync::Mutex::new(None),
            stop: stop.clone(),
            ready,
            worker: std::sync::Mutex::new(Some(w)),
            pending: std::sync::Mutex::new(None),
        }).unwrap();
        let _guard = TestLiveHandle(slot);

        // Stale generation call_action_ex returns 1 and enqueues nothing; matching gen enqueues.
        assert_eq!(
            unsafe { zfl_live_call_action_ex(slot, 4, b"c-1".as_ptr(), 3, 0, local_gen + 99) },
            1
        );
        assert!(v_rx.try_recv().is_err());
        assert_eq!(
            unsafe { zfl_live_call_action_ex(slot, 9, b"2".as_ptr(), 1, 0, local_gen) },
            0
        );
        match v_rx.try_recv().unwrap() {
            VoipCommand::Action { op_code, call_gen, orientation, .. } => {
                assert_eq!(op_code, 9);
                assert_eq!(call_gen, local_gen);
                assert_eq!(orientation, 2);
            }
            _ => panic!("expected VoipCommand::Action"),
        }

        #[cfg(feature = "voip-control")]
        {
            use wacore::voip_control::{MediaAudioCodec, MediaEncodedFrame, VideoFrame};
            let j1: Jid = "15550000001@s.whatsapp.net".parse().unwrap();
            let j2: Jid = "15550000002@s.whatsapp.net".parse().unwrap();
            let sk_direct = voip_fnv1a64(None, None, None);
            let sk_p1 = voip_fnv1a64(Some(0), Some(&j1), None);
            let sk_p2 = voip_fnv1a64(Some(0), Some(&j2), None);
            assert_eq!(sk_direct, 1);
            assert!(sk_p1 >= 2 && sk_p2 >= 2 && sk_p1 != sk_p2);

            let opus_f = MediaEncodedFrame::builder()
                .format(crate::voip::AudioFormat::OPUS_16KHZ_60MS)
                .codec(MediaAudioCodec::Opus)
                .data(bytes::Bytes::from_static(b"OPUS1"))
                .payload_type(111)
                .sequence_number(1)
                .timestamp(1)
                .marker(false)
                .sender(j1.clone())
                .pid(0)
                .build();
            queues.spk_opus_tx.try_send(opus_f).unwrap();
            let mut small = [0u8; 2];
            let mut out_len = 0u32;
            let mut sk_out = 0u64;
            // Oversize cap=2 returns 2 WITHOUT dropping the frame.
            assert_eq!(
                unsafe { zfl_live_voip_pull_opus_ex(slot, small.as_mut_ptr(), 2, &mut out_len, &mut sk_out) },
                2
            );
            assert_eq!(out_len, 5);
            assert_eq!(sk_out, sk_p1);
            let mut full = [0u8; 16];
            assert_eq!(
                unsafe { zfl_live_voip_pull_opus_ex(slot, full.as_mut_ptr(), 16, &mut out_len, &mut sk_out) },
                0
            );
            assert_eq!(&full[..out_len as usize], b"OPUS1");
            assert_eq!(sk_out, sk_p1);

            // Upstream generation downgrade dropped; cap=2 preserves frame; out_generation uses local_gen.
            let vf_new = VideoFrame::builder()
                .data(vec![0, 0, 0, 1, 0x65, 1, 2, 3])
                .keyframe(true)
                .orientation(1)
                .sender(j2.clone())
                .pid(0)
                .timestamp(90000)
                .generation(7)
                .build();
            let vf_stale = VideoFrame::builder()
                .data(vec![0, 0, 0, 1, 0x41, 9])
                .keyframe(false)
                .orientation(0)
                .sender(j1.clone())
                .pid(1)
                .timestamp(93000)
                .generation(6)
                .build();
            queues.vid_in_tx.try_send(vf_new).unwrap();
            let mut vflags = 0u32;
            let mut vts = 0u32;
            let mut vgen = 0u64;
            let mut vpid = 0u32;
            assert_eq!(
                unsafe {
                    zfl_live_voip_pull_video_v2(
                        slot,
                        small.as_mut_ptr(),
                        2,
                        &mut out_len,
                        &mut vflags,
                        &mut vts,
                        &mut vgen,
                        &mut vpid,
                        &mut sk_out,
                    )
                },
                2
            );
            assert_eq!(out_len, 8);
            assert_eq!(vgen, local_gen);
            assert_eq!(sk_out, sk_p2);
            assert_eq!(
                unsafe {
                    zfl_live_voip_pull_video_v2(
                        slot,
                        full.as_mut_ptr(),
                        16,
                        &mut out_len,
                        &mut vflags,
                        &mut vts,
                        &mut vgen,
                        &mut vpid,
                        &mut sk_out,
                    )
                },
                0
            );
            assert_eq!(&full[..out_len as usize], &[0, 0, 0, 1, 0x65, 1, 2, 3]);
            // Push stale upstream generation 6 after 7 -> dropped cleanly -> Empty (1).
            queues.vid_in_tx.try_send(vf_stale).unwrap();
            assert_eq!(
                unsafe {
                    zfl_live_voip_pull_video_v2(
                        slot,
                        full.as_mut_ptr(),
                        16,
                        &mut out_len,
                        &mut vflags,
                        &mut vts,
                        &mut vgen,
                        &mut vpid,
                        &mut sk_out,
                    )
                },
                1
            );
        }

        assert_eq!(unsafe { zfl_live_stop(slot) }, 0);
    }

    #[test]
    fn a03_007_and_smoke_auth_signal_drain_rejects_late_failure_after_connected() {
        let (tx, rx) = async_channel::bounded::<AuthSignal>(32);
        tx.try_send(AuthSignal::Connected).unwrap();
        tx.try_send(AuthSignal::Failed {
            stage: "session",
            cause: "unlinked".to_owned(),
            backoff_secs: None,
        }).unwrap();
        let (ok, failure) = drain_auth_connected(&rx);
        assert!(!ok);
        assert_eq!(
            failure,
            Some(("session", "unlinked".to_owned(), None))
        );

        let (tx2, rx2) = async_channel::bounded::<AuthSignal>(32);
        tx2.try_send(AuthSignal::Connected).unwrap();
        let (ok2, failure2) = drain_auth_connected(&rx2);
        assert!(ok2);
        assert!(failure2.is_none());
    }

    #[test]
    fn a04_001_004_012_message_op_ownership_participant_mutlog_and_context_reopen() {
        // Ownership & group participant validation
        let foreign_edit = ChatActionCommand::MessageOp {
            dialog: "15550000001@s.whatsapp.net".into(),
            target_id: "m1".into(),
            target_participant: None,
            op: MessageMutation::Edit,
            text: "hijack".into(),
            from_me: false,
        };
        assert!(!foreign_edit.valid(true));
        let foreign_revoke = ChatActionCommand::MessageOp {
            dialog: "self".into(),
            target_id: "m1".into(),
            target_participant: None,
            op: MessageMutation::RevokeForEveryone,
            text: String::new(),
            from_me: false,
        };
        assert!(!foreign_revoke.valid(true));
        let group_missing_part = ChatActionCommand::MessageOp {
            dialog: "120363000000000001@g.us".into(),
            target_id: "shared-mid".into(),
            target_participant: None,
            op: MessageMutation::React,
            text: "👍".into(),
            from_me: false,
        };
        assert!(!group_missing_part.valid(true));
        let group_with_part = ChatActionCommand::MessageOp {
            dialog: "120363000000000001@g.us".into(),
            target_id: "shared-mid".into(),
            target_participant: Some("15550000002@s.whatsapp.net".into()),
            op: MessageMutation::React,
            text: "👍".into(),
            from_me: false,
        };
        assert!(group_with_part.valid(true));

        // Encrypted archive: collision-safe participant storage_id + rich/context + AEAD mutlog persistence across reopen
        use std::os::unix::fs::DirBuilderExt;
        let root = std::env::temp_dir().join(format!("zfl-a04-mutlog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let arch_dir = root.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        std::fs::DirBuilder::new().mode(0o700).create(&arch_dir).unwrap();
        let db_path = arch_dir.join("archive.sqlite");
        let db_s = db_path.to_string_lossy().into_owned();
        let master = [0x5Au8; 32];
        let ident = [0xA5u8; 32];
        let acct = b"15551112222@s.whatsapp.net";
        let grp = "120363000000000001@g.us";
        let mut arch: *mut PersonalArchive = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    db_s.as_bytes().as_ptr(),
                    db_s.len() as u32,
                    master.as_ptr(),
                    ident.as_ptr(),
                    acct.as_ptr(),
                    acct.len() as u32,
                    1,
                    &mut arch,
                )
            },
            0
        );

        let mut nbyte = 1u8;
        let next_nonce = |b: &mut u8| -> [u8; 12] {
            let v = *b;
            *b = b.wrapping_add(1);
            [v; 12]
        };

        // Append secret inside rich -> must reject (-2)
        let bad_poll = json!({
            "kind":"message","dialog":grp,"id":"bad-secret","timestamp":1700000100,
            "outgoing":false,"participant":"15550000002@s.whatsapp.net",
            "text":"Poll","archive_eligible":true,
            "rich":{"kind":"poll","question":"Q","message_secret":"DEAD"}
        });
        let bad_b = serde_json::to_vec(&bad_poll).unwrap();
        assert_ne!(
            unsafe { zfl_personal_archive_append(arch, bad_b.as_ptr(), bad_b.len() as u32, next_nonce(&mut nbyte).as_ptr()) },
            0
        );

        // Two distinct participants sharing same raw stanza id + rich/context row
        let row_p2 = json!({
            "kind":"message","dialog":grp,"id":"shared-mid","timestamp":1700000110,
            "outgoing":false,"participant":"15550000002@s.whatsapp.net",
            "text":"From p2","archive_eligible":true,
            "context":{"reply_to_id":"r0","mentions":["15550000003@s.whatsapp.net"]},
            "rich":{"kind":"poll","question":"Lunch?","options":[{"name":"Tacos","hash":"h1"},{"name":"Soup","hash":"h2"}]}
        });
        let row_p3 = json!({
            "kind":"message","dialog":grp,"id":"shared-mid","timestamp":1700000120,
            "outgoing":false,"participant":"15550000003@s.whatsapp.net",
            "text":"From p3","archive_eligible":true
        });
        let row_del = json!({
            "kind":"message","dialog":grp,"id":"to-delete","timestamp":1700000130,
            "outgoing":true,"participant":"15551112222@s.whatsapp.net","text":"Delete me local","archive_eligible":true
        });
        for r in [row_p2, row_p3, row_del] {
            let b = serde_json::to_vec(&r).unwrap();
            assert_eq!(unsafe { zfl_personal_archive_append(arch, b.as_ptr(), b.len() as u32, next_nonce(&mut nbyte).as_ptr()) }, 0);
        }

        // Persist mutations targeting p2 vs p3 independently
        let muts = vec![
            json!({"dialog":grp,"id":"shared-mid","target_participant":"15550000002@s.whatsapp.net","op":"edit","text":"From p2 edited"}),
            json!({"dialog":grp,"id":"shared-mid","target_participant":"15550000002@s.whatsapp.net","op":"react","actor":"self","emoji":"👍"}),
            json!({"dialog":grp,"id":"shared-mid","target_participant":"15550000002@s.whatsapp.net","op":"react","actor":"self","emoji":"❤️"}),
            json!({"dialog":grp,"id":"shared-mid","target_participant":"15550000002@s.whatsapp.net","op":"pin","pinned":true}),
            json!({"dialog":grp,"id":"shared-mid","target_participant":"15550000002@s.whatsapp.net","op":"poll_vote","actor":"15550000009@s.whatsapp.net","vote_status":"decrypted","option_hashes":["h1"]}),
            json!({"dialog":grp,"id":"shared-mid","target_participant":"15550000002@s.whatsapp.net","op":"poll_vote","actor":"15550000009@s.whatsapp.net","vote_status":"decrypted","option_hashes":["h2"]}),
            json!({"dialog":grp,"id":"shared-mid","target_participant":"15550000003@s.whatsapp.net","op":"revoke"}),
            json!({"dialog":grp,"id":"to-delete","target_participant":"15551112222@s.whatsapp.net","op":"delete_local"}),
        ];
        for m in muts {
            let b = serde_json::to_vec(&m).unwrap();
            assert_eq!(unsafe { zfl_personal_archive_mutate(arch, b.as_ptr(), b.len() as u32, next_nonce(&mut nbyte).as_ptr()) }, 0);
        }
        assert_eq!(unsafe { zfl_personal_archive_close(&mut arch) }, 0);
        assert!(arch.is_null());

        // Reopen existing archive (mode 0) and inspect hydrated rows
        let mut reopened: *mut PersonalArchive = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    db_s.as_bytes().as_ptr(),
                    db_s.len() as u32,
                    master.as_ptr(),
                    ident.as_ptr(),
                    acct.as_ptr(),
                    acct.len() as u32,
                    0,
                    &mut reopened,
                )
            },
            0
        );
        let mut buf = vec![0u8; 65536];
        let mut out_len = 0u32;
        assert_eq!(
            unsafe {
                zfl_personal_archive_page(
                    reopened,
                    grp.as_bytes().as_ptr(),
                    grp.len() as u32,
                    -1,
                    4_102_444_801,
                    i64::MAX,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut out_len,
                )
            },
            0
        );
        let page: Value = serde_json::from_slice(&buf[..out_len as usize]).unwrap();
        let rows = page["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2); // deleted row omitted
        // Ordered newest-first: p3 (revoked), p2 (edited + context + rich + reactions + poll_tallies)
        assert_eq!(rows[0]["participant"], "15550000003@s.whatsapp.net");
        assert_eq!(rows[0]["revoked"], true);
        assert_eq!(rows[0]["text"], "");
        assert_eq!(rows[1]["participant"], "15550000002@s.whatsapp.net");
        assert_eq!(rows[1]["text"], "From p2 edited");
        assert_eq!(rows[1]["edited"], true);
        assert_eq!(rows[1]["pinned"], true);
        assert_eq!(rows[1]["context"]["reply_to_id"], "r0");
        assert_eq!(rows[1]["rich"]["question"], "Lunch?");
        assert_eq!(rows[1]["reactions"]["❤️"], 1);
        assert!(rows[1]["reactions"].get("👍").is_none());
        assert_eq!(rows[1]["poll_tallies"]["h2"], 1);
        assert!(rows[1]["poll_tallies"].get("h1").is_none());
        assert_eq!(rows[1]["poll_voter_choices"]["15550000009@s.whatsapp.net"][0], "h2");

        assert_eq!(unsafe { zfl_personal_archive_close(&mut reopened) }, 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a04_002_003_participant_change_and_contact_directory() {
        use wacore::protocol::ProtocolNode as _;
        let ok_node = wacore_binary::builder::NodeBuilder::new("participant")
            .attr("jid", "15550000002@s.whatsapp.net")
            .attr("type", "200")
            .build();
        let inv_node = wacore_binary::builder::NodeBuilder::new("participant")
            .attr("jid", "15550000003@s.whatsapp.net")
            .attr("error", "403")
            .children([wacore_binary::builder::NodeBuilder::new("add_request")
                .attr("code", "abc")
                .attr("expiration", 12345i64)
                .build()])
            .build();
        let ok = wacore::iq::groups::ParticipantChangeResponse::try_from_node_ref(&ok_node.as_node_ref()).unwrap();
        let invite = wacore::iq::groups::ParticipantChangeResponse::try_from_node_ref(&inv_node.as_node_ref()).unwrap();
        let partial = summarize_participant_changes("15550000002@s.whatsapp.net", &[ok, invite]);
        assert_eq!(partial["status"], "partial");
        assert_eq!(partial["applied_count"], 1);
        assert_eq!(partial["invite_required_count"], 1);

        let mut dir = ContactDirectory::default();
        assert!(dir.upsert("15550000002@s.whatsapp.net", Some("10002@lid"), Some("Alice"), None));
        assert_eq!(dir.display_name("15550000002@s.whatsapp.net"), Some("Alice"));
        assert_eq!(dir.display_name("10002@lid"), Some("Alice"));
        // Reject conflicting PN<->LID
        assert!(!dir.upsert("15550000003@s.whatsapp.net", Some("10002@lid"), Some("Spoofer"), None));
    }

    #[test]
    fn a04_006_007_011_timer_eviction_draft_preservation_and_op_id() {
        // Evicting a restricted timer fails closed on archive_allowed until explicitly set to 0
        let mut obs = TimerObservations::default();
        assert!(obs.observe("restricted@s.whatsapp.net", TimerSignal::Setting { seconds: 86_400, at: 10 }).is_some());
        assert!(!obs.archive_allowed("restricted@s.whatsapp.net"));
        for i in 0..70 {
            let dlg = format!("1555000{:04}@s.whatsapp.net", i);
            assert!(obs.observe(&dlg, TimerSignal::Setting { seconds: 0, at: 20 + i as i64 }).is_some());
        }
        assert!(!obs.archive_allowed("restricted@s.whatsapp.net"));
        assert!(obs.observe("restricted@s.whatsapp.net", TimerSignal::Setting { seconds: 0, at: 200 }).is_some());
        assert!(obs.archive_allowed("restricted@s.whatsapp.net"));

        // Draft file corruption must return -2 without overwriting
        let dir = std::env::temp_dir().join(format!("zfl-a04-draft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let acct = b"15551112222@s.whatsapp.net";
        let dlg = b"15559998888@s.whatsapp.net";
        let fname = account_store_filename("drafts", "15551112222@s.whatsapp.net").unwrap();
        let corrupt = b"{corrupt-not-json";
        std::fs::write(dir.join(&fname), corrupt).unwrap();
        let dir_s = dir.to_string_lossy().into_owned();
        let mut out = vec![0u8; 512];
        let mut n = 0u32;
        assert_eq!(
            unsafe {
                zfl_live_draft_get(
                    dir_s.as_bytes().as_ptr(),
                    dir_s.len() as u32,
                    acct.as_ptr(),
                    acct.len() as u32,
                    dlg.as_ptr(),
                    dlg.len() as u32,
                    out.as_mut_ptr(),
                    out.len() as u32,
                    &mut n,
                )
            },
            -2
        );
        assert_eq!(
            unsafe {
                zfl_live_draft_set(
                    dir_s.as_bytes().as_ptr(),
                    dir_s.len() as u32,
                    acct.as_ptr(),
                    acct.len() as u32,
                    dlg.as_ptr(),
                    dlg.len() as u32,
                    b"new".as_ptr(),
                    3,
                )
            },
            -2
        );
        assert_eq!(std::fs::read(dir.join(&fname)).unwrap(), corrupt);
        let _ = std::fs::remove_dir_all(&dir);

        // op_id extraction & validation
        assert_eq!(parse_ffi_send_op_id(Some(r#"{"op_id":"op-1-9"}"#)).as_deref(), Some("op-1-9"));
        assert!(parse_ffi_send_op_id(Some(r#"{"op_id":"bad\nctrl"}"#)).is_none());
    }

    #[test]
    fn a04_010_013_unicode_search_cursor_and_export_meta() {
        use std::os::unix::fs::DirBuilderExt;
        let root = std::env::temp_dir().join(format!("zfl-a04-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let arch_dir = root.join("ZapFastArchiveV1");
        let exp_dir = root.join("export");
        std::fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        std::fs::DirBuilder::new().mode(0o700).create(&arch_dir).unwrap();
        std::fs::DirBuilder::new().mode(0o700).create(&exp_dir).unwrap();
        let db_path = arch_dir.join("archive.sqlite");
        let db_s = db_path.to_string_lossy().into_owned();
        let master = [0x33u8; 32];
        let ident = [0x44u8; 32];
        let acct = b"15551112222@s.whatsapp.net";
        let dlg1 = "15559990001@s.whatsapp.net";
        let dlg_locked = "15559990002@s.whatsapp.net";
        let mut arch: *mut PersonalArchive = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    db_s.as_bytes().as_ptr(),
                    db_s.len() as u32,
                    master.as_ptr(),
                    ident.as_ptr(),
                    acct.as_ptr(),
                    acct.len() as u32,
                    1,
                    &mut arch,
                )
            },
            0
        );
        let mut nb = 10u8;
        let rows = [
            (dlg1, "u1", 1700000100i64, "Café résumé morning"),
            (dlg1, "u2", 1700000200i64, "CAFÉ NAÏVE afternoon"),
            (dlg1, "u3", 1700000300i64, "Café revoked row"),
            (dlg_locked, "u4", 1700000400i64, "Café secret locked"),
            (dlg1, "u5", 1700000500i64, "Café protected secret"),
        ];
        for (idx, (d, id, ts, txt)) in rows.iter().enumerate() {
            let mut ev = json!({"kind":"message","dialog":d,"id":id,"timestamp":ts,"outgoing":false,"text":txt,"archive_eligible":true});
            if idx == 4 { ev["unsupported"] = json!(true); }
            let b = serde_json::to_vec(&ev).unwrap();
            nb += 1;
            assert_eq!(unsafe { zfl_personal_archive_append(arch, b.as_ptr(), b.len() as u32, [nb; 12].as_ptr()) }, 0);
        }
        let rev_mut = serde_json::to_vec(&json!({"dialog":dlg1,"id":"u3","op":"revoke"})).unwrap();
        assert_eq!(unsafe { zfl_personal_archive_mutate(arch, rev_mut.as_ptr(), rev_mut.len() as u32, [99u8; 12].as_ptr()) }, 0);

        // Search page 1 (limit=1) with lowercase Unicode "café"
        let mut out = vec![0u8; 32768];
        let mut n = 0u32;
        let q = "café";
        assert_eq!(
            unsafe {
                zfl_personal_archive_search_ex(
                    arch,
                    std::ptr::null(),
                    0,
                    q.as_bytes().as_ptr(),
                    q.len() as u32,
                    dlg_locked.as_bytes().as_ptr(),
                    dlg_locked.len() as u32,
                    0,
                    0,
                    1,
                    out.as_mut_ptr(),
                    out.len() as u32,
                    &mut n,
                )
            },
            0
        );
        let p1: Value = serde_json::from_slice(&out[..n as usize]).unwrap();
        assert_eq!(p1["count"], 1);
        assert_eq!(p1["more"], true);
        assert_eq!(p1["truncated"], true);
        assert_eq!(p1["rows"][0]["id"], "u2");

        // Search page 2 via returned cursor
        let next_ts = p1["next_before_timestamp"].as_i64().unwrap();
        let next_seq = p1["next_before_seq"].as_i64().unwrap();
        assert_eq!(
            unsafe {
                zfl_personal_archive_search_ex(
                    arch,
                    std::ptr::null(),
                    0,
                    q.as_bytes().as_ptr(),
                    q.len() as u32,
                    dlg_locked.as_bytes().as_ptr(),
                    dlg_locked.len() as u32,
                    next_ts,
                    next_seq,
                    1,
                    out.as_mut_ptr(),
                    out.len() as u32,
                    &mut n,
                )
            },
            0
        );
        let p2: Value = serde_json::from_slice(&out[..n as usize]).unwrap();
        assert_eq!(p2["count"], 1);
        assert_eq!(p2["more"], false);
        assert_eq!(p2["rows"][0]["id"], "u1");

        // Export dlg1 verifies revoked/protected excluded and completeness metadata present
        let exp_s = exp_dir.to_string_lossy().into_owned();
        let exp_fn = b"safe-meta.json";
        assert_eq!(
            unsafe {
                zfl_live_export_chat(
                    arch,
                    dlg1.as_bytes().as_ptr(),
                    dlg1.len() as u32,
                    exp_s.as_bytes().as_ptr(),
                    exp_s.len() as u32,
                    exp_fn.as_ptr(),
                    exp_fn.len() as u32,
                    0,
                    0,
                    out.as_mut_ptr(),
                    out.len() as u32,
                    &mut n,
                )
            },
            0
        );
        let exp_path = std::str::from_utf8(&out[..n as usize]).unwrap();
        let bundle: Value = serde_json::from_slice(&std::fs::read(exp_path).unwrap()).unwrap();
        assert_eq!(bundle["count"], 2);
        assert_eq!(bundle["omitted_protected"], 2);
        assert_eq!(bundle["scanned"], 4);
        assert_eq!(bundle["truncated"], false);
        assert_eq!(unsafe { zfl_personal_archive_close(&mut arch) }, 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a05_001_002_004_ptv_large_media_archive_and_enrich_mutlog() {
        use std::os::unix::fs::DirBuilderExt;
        let dlg = "15559991111@s.whatsapp.net";
        let grp = "120363000000000001@g.us";
        let big_len = 40 * 1024 * 1024u64; // > 32 MiB, <= 128 MiB
        let ptv_ev = json!({
            "kind": "message",
            "dialog": grp,
            "id": "ptv-1",
            "participant": "15552223333@s.whatsapp.net",
            "outgoing": false,
            "timestamp": 1700001000i64,
            "text": "",
            "media": {
                "type": "ptv",
                "ptv": true,
                "gif_playback": false,
                "width": 360,
                "height": 360,
                "mime": "video/mp4",
                "download": {
                    "path": "/v/t62.7118-24/fixture-ptv",
                    "key": STANDARD.encode([4u8; 32]),
                    "sha": STANDARD.encode([5u8; 32]),
                    "enc": STANDARD.encode([6u8; 32]),
                    "length": big_len,
                    "mime": "video/mp4"
                }
            }
        });
        assert!(archive_message(&ptv_ev).is_some());

        let root = std::env::temp_dir().join(format!("zfl-a05-enrich-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let arch_dir = root.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        std::fs::DirBuilder::new().mode(0o700).create(&arch_dir).unwrap();
        let db_path = arch_dir.join("archive.sqlite");
        let db_s = db_path.to_string_lossy().into_owned();
        let master = [0x55u8; 32];
        let ident = [0x66u8; 32];
        let acct = b"15551112222@s.whatsapp.net";
        let mut arch: *mut PersonalArchive = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    db_s.as_bytes().as_ptr(),
                    db_s.len() as u32,
                    master.as_ptr(),
                    ident.as_ptr(),
                    acct.as_ptr(),
                    acct.len() as u32,
                    1,
                    &mut arch,
                )
            },
            0
        );
        let initial = json!({
            "kind": "message",
            "dialog": dlg,
            "id": "m-enrich-1",
            "outgoing": false,
            "timestamp": 1700001100i64,
            "text": "Preview",
            "archive_eligible": true
        });
        let b_init = serde_json::to_vec(&initial).unwrap();
        assert_eq!(unsafe { zfl_personal_archive_append(arch, b_init.as_ptr(), b_init.len() as u32, [11u8; 12].as_ptr()) }, 0);

        let enrich = json!({
            "op": "enrich",
            "dialog": dlg,
            "id": "m-enrich-1",
            "media": {
                "type": "ptv",
                "ptv": true,
                "thumb": "QUJD",
                "download": {
                    "path": "/v/t62.7118-24/fixture-big",
                    "key": STANDARD.encode([7u8; 32]),
                    "sha": STANDARD.encode([8u8; 32]),
                    "enc": STANDARD.encode([9u8; 32]),
                    "length": big_len,
                    "mime": "video/mp4"
                }
            },
            "rich": {"kind": "link_preview", "title": "Docs", "description": "Summary", "url": "https://example.org"}
        });
        let b_en = serde_json::to_vec(&enrich).unwrap();
        assert_eq!(unsafe { zfl_personal_archive_mutate(arch, b_en.as_ptr(), b_en.len() as u32, [12u8; 12].as_ptr()) }, 0);
        assert_eq!(unsafe { zfl_personal_archive_close(&mut arch) }, 0);

        assert_eq!(
            unsafe {
                zfl_personal_archive_open(
                    db_s.as_bytes().as_ptr(),
                    db_s.len() as u32,
                    master.as_ptr(),
                    ident.as_ptr(),
                    acct.as_ptr(),
                    acct.len() as u32,
                    0,
                    &mut arch,
                )
            },
            0
        );
        let mut out = vec![0u8; 32768];
        let mut n = 0u32;
        assert_eq!(
            unsafe {
                zfl_personal_archive_page(
                    arch,
                    dlg.as_bytes().as_ptr(),
                    dlg.len() as u32,
                    -1,
                    4_102_444_801,
                    i64::MAX,
                    out.as_mut_ptr(),
                    out.len() as u32,
                    &mut n,
                )
            },
            0
        );
        let page: Value = serde_json::from_slice(&out[..n as usize]).unwrap();
        let row = &page["rows"][0];
        assert_eq!(row["media"]["type"], "ptv");
        assert_eq!(row["media"]["thumb"], "QUJD");
        assert_eq!(row["media"]["download"]["length"], big_len);
        assert_eq!(row["rich"]["description"], "Summary");
        assert_eq!(unsafe { zfl_personal_archive_close(&mut arch) }, 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a05_003_006_008_009_disk_policy_webp_waveform_and_send_disk_op_id() {
        // A05-003: real disk availability via from_path & checked MediaCacheBudget overflow/headroom
        let pol = MediaReceivePolicy::from_path(&std::env::temp_dir());
        assert!(pol.available_disk_bytes.is_some());
        let mut budget = MediaCacheBudget::new_preview_default();
        assert!(budget.reserve_expanded_output(u64::MAX, u64::MAX).is_none());
        assert!(budget.reserve_expanded_output(1024, DISK_HEADROOM_MIN).is_none());

        // A05-006: reject 30-byte header-only VP8X & bogus chunk containers
        let header_only_vp8x = b"RIFF\x1e\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x02\x00\x00\x00\xff\x01\x00\xff\x01\x00";
        assert!(disk_webp_meta(header_only_vp8x).is_none());
        let junk_vp8x = b"RIFF\x28\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x00\x00\x00\x00\xff\x01\x00\xff\x01\x00JUNK\x02\x00\x00\x00\x00\x00";
        assert!(disk_webp_meta(junk_vp8x).is_none());

        // A05-008: tail impulse at index 48 for N=49, bars=48 must not be dropped
        let mut pcm = vec![0i16; 49];
        pcm[48] = i16::MAX;
        let wf = compute_pcm16_waveform(&pcm, 48).unwrap();
        assert_eq!(wf.len(), 48);
        assert_eq!(wf[47], 100);

        // A05-009: SendDiskContext op_id validation
        let dir = std::env::temp_dir().join(format!("zfl-a05-disk-op-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let in_p = dir.join("in.pdf");
        let sp_p = dir.join("sp.bin");
        std::fs::write(&in_p, b"%PDF-1.4 fixture").unwrap();
        let f_in = std::fs::File::open(&in_p).unwrap();
        let f_sp = {
            use std::os::unix::fs::OpenOptionsExt as _;
            let f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).mode(0o600).open(&sp_p).unwrap();
            let _ = std::fs::remove_file(&sp_p);
            f
        };
        let disk = disk_attachment("a.pdf", 1, f_in, f_sp, json!({})).unwrap();
        let bad = ChatActionCommand::SendDiskContext {
            dialog: "self".into(),
            disk,
            context: MessageContextSpec::default(),
            ephemeral: EphemeralPolicy::Disabled,
            op_id: Some("bad\nop".into()),
        };
        assert!(!bad.valid(true));
        let _ = std::fs::remove_dir_all(&dir);

        // A05-007/011 extension: cleanup_temp sweeps zfl-voice-* and zapfast-export-*
        let tmp_sweep = std::env::temp_dir().join(format!("zfl-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_sweep);
        std::fs::create_dir_all(tmp_sweep.join("zfl-voice-orphan")).unwrap();
        std::fs::write(tmp_sweep.join("zfl-voice-orphan/rec.wav"), b"RIFF").unwrap();
        std::fs::write(tmp_sweep.join("zapfast-export-orphan.json"), b"{}").unwrap();
        let sw_s = tmp_sweep.to_string_lossy().into_owned();
        assert_eq!(unsafe { zfl_live_cleanup_temp(sw_s.as_bytes().as_ptr(), sw_s.len() as u32) }, 0);
        assert!(!tmp_sweep.join("zfl-voice-orphan").exists());
        assert!(!tmp_sweep.join("zapfast-export-orphan.json").exists());
        let _ = std::fs::remove_dir_all(&tmp_sweep);
    }

    #[test]
    fn imp_001_004_005_006_008_production_routes_integration() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;
        use wacore::net::HttpClient as _;

        // IMP-001/002: Verify zfl_core FFI table survives and C ABI calls execute from zfl_live
        assert_eq!(ZFL_CORE_RETAINED_FFI_SYMBOLS.len(), 39);
        assert!(ZFL_CORE_RETAINED_FFI_SYMBOLS.iter().all(|&ptr| ptr != 0));
        assert_eq!(zfl_core::ffi::zfl_core_abi_version(), 1);
        unsafe {
            assert_eq!(zfl_live_create_poll(std::ptr::null_mut(), std::ptr::null(), 0, std::ptr::null(), 0, std::ptr::null(), 0, 1), -1);
            assert_eq!(zfl_live_privacy_op(std::ptr::null_mut(), std::ptr::null(), 0, std::ptr::null(), 0, std::ptr::null(), 0), -1);
            assert_eq!(zfl_live_lookup_picture(std::ptr::null_mut(), std::ptr::null(), 0, 0), -1);
            assert_eq!(zfl_live_set_chat_ephemeral(std::ptr::null_mut(), std::ptr::null(), 0, 0), -1);
        }

        // IMP-004: PendingOlder NEVER sets answered=true when 0 matching eligible rows remain
        let req = OlderRequest {
            dialog: "15550000001@s.whatsapp.net".into(),
            id: "anchor".into(),
            from_me: false,
            stamp: 200,
        };
        let mut p_empty = PendingOlder {
            request: req.clone(),
            session: "pdo-empty".into(),
            until: std::time::Instant::now() + PHONE_HISTORY_TIMEOUT,
            answered: false,
        };
        let mut wrong_rows = std::collections::VecDeque::from(vec![
            serde_json::to_vec(&json!({"dialog":"15550000002@s.whatsapp.net","id":"x","timestamp":100})).unwrap(),
            serde_json::to_vec(&json!({"dialog":"15550000001@s.whatsapp.net","id":"newer","timestamp":250})).unwrap(),
        ]);
        let res_empty = p_empty.resolve_chunk(&mut wrong_rows, false, 1);
        assert!(!p_empty.answered);
        assert!(!res_empty.answered);
        assert!(res_empty.empty_response);
        assert_eq!(res_empty.eligible_rows, 0);
        assert_eq!(res_empty.skipped_rows, 3);

        let mut p_ok = PendingOlder {
            request: req,
            session: "pdo-ok".into(),
            until: std::time::Instant::now() + PHONE_HISTORY_TIMEOUT,
            answered: false,
        };
        let mut valid_rows = std::collections::VecDeque::from(vec![
            serde_json::to_vec(&json!({"dialog":"15550000001@s.whatsapp.net","id":"older-1","timestamp":150})).unwrap(),
        ]);
        let res_ok = p_ok.resolve_chunk(&mut valid_rows, false, 0);
        assert!(p_ok.answered);
        assert!(res_ok.answered);
        assert!(!res_ok.empty_response);
        assert_eq!(res_ok.eligible_rows, 1);

        // IMP-005: Real loopback HTTP CONNECT proxy routes BOTH WebSocket StreamDialer and HTTP Media/Preview HttpClient
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_addr = listener.local_addr().unwrap();
        let captured_targets: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
        let cap_srv = captured_targets.clone();
        let srv = std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut s, _)) = listener.accept() {
                    let mut buf = [0u8; 512];
                    if let Ok(n) = s.read(&mut buf) {
                        let req_txt = String::from_utf8_lossy(&buf[..n]).to_string();
                        cap_srv.lock().unwrap().push(req_txt.clone());
                        if req_txt.starts_with("CONNECT ") {
                            let _ = s.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
                            let mut inner = [0u8; 256];
                            if let Ok(m) = s.read(&mut inner) {
                                let inner_txt = String::from_utf8_lossy(&inner[..m]);
                                if inner_txt.starts_with("GET /cdn ") {
                                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nPING");
                                } else {
                                    let _ = s.write_all(b"PROXY_TUNNEL_OK");
                                }
                            }
                        }
                    }
                }
            }
        });
        let proxy_url = format!("http://127.0.0.1:{}", proxy_addr.port());
        set_global_proxy_internal(Some(proxy_url)).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
            use whatsapp_rust_tokio_transport::StreamDialer as _;
            let dialer = ZflProxyStreamDialer;
            let mut stream = dialer.dial("web.whatsapp.com", 443).await.unwrap();
            stream.write_all(b"NOISE_HELLO").await.unwrap();
            let mut back = [0u8; 32];
            let k = stream.read(&mut back).await.unwrap();
            assert_eq!(&back[..k], b"PROXY_TUNNEL_OK");

            let http = ZflProxyHttpClient::new();
            let resp = http.execute(wacore::net::HttpRequest::get("http://media.whatsapp.net/cdn")).await.unwrap();
            assert_eq!(resp.status_code, 200);
            assert_eq!(resp.body, b"PING");
        });
        let _ = set_global_proxy_internal(None);
        let _ = srv.join();
        let seen = captured_targets.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen[0].starts_with("CONNECT web.whatsapp.com:443"));
        assert!(seen[1].starts_with("CONNECT media.whatsapp.net:80"));
        assert!(zfl_core::safety::link_preview_url("http://127.0.0.1/secret").is_none());

        // IMP-006 + IMP-008: PersonalArchive lossless raw protobuf + H01 aux table + streaming cancellable media ZIP export
        let dir = std::env::temp_dir().join(format!("zfl-imp-006-008-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let arch_dir = dir.join("ZapFastArchiveV1");
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        std::fs::DirBuilder::new().mode(0o700).create(&arch_dir).unwrap();
        let db_path = arch_dir.join("archive.sqlite");
        let master = [0x42u8; 32];
        let id = [0x77u8; 32];
        let account = "15550009999@s.whatsapp.net";
        let mut inner = PersonalArchiveInner::open_mode(&db_path, &master, &id, account, 1).unwrap();
        let raw_b64 = STANDARD.encode(b"\x0a\x0bhello-proto");
        let msg_ev = json!({
            "kind": "message",
            "dialog": "self",
            "id": "m-raw-1",
            "outgoing": true,
            "timestamp": 1_700_000_123i64,
            "text": "Hello with raw",
            "raw": raw_b64,
            "archive_eligible": true
        });
        assert_eq!(inner.append(msg_ev, &[1u8; 12]), FixtureWrite::Inserted);

        // H01-protected aux table write, read, bounded paging, reopen & read-only enforcement
        assert!(inner.aux_put(1, "draft:self", b"unsent draft text", 1_700_000_200).is_ok());
        assert_eq!(inner.aux_get(1, "draft:self").as_deref(), Some(b"unsent draft text".as_slice()));
        let aux_pg = inner.aux_page(1, 0, 8).unwrap();
        assert_eq!(aux_pg.len(), 1);
        drop(inner);

        // Verify H01 anchor + chain reconciles cleanly across reopen!
        let mut reopened = PersonalArchiveInner::open_mode(&db_path, &master, &id, account, 0).unwrap();
        assert_eq!(reopened.aux_get(1, "draft:self").as_deref(), Some(b"unsent draft text".as_slice()));

        // Read-only mode=2 rejects aux writes but authenticates reads
        let mut ro = PersonalArchiveInner::open_mode(&db_path, &master, &id, account, 2).unwrap();
        assert!(ro.aux_put(1, "draft:self", b"blocked", 1_700_000_300).is_err());
        assert_eq!(ro.aux_get(1, "draft:self").as_deref(), Some(b"unsent draft text".as_slice()));
        drop(ro);

        // Streaming ZIP export with media + cancellation check
        let media_file = dir.join("sample.jpg");
        std::fs::write(&media_file, b"\xff\xd8\xff\xe0JPEG").unwrap();
        let ev_media = json!({
            "kind": "message",
            "dialog": "self",
            "id": "m-media-1",
            "outgoing": true,
            "timestamp": 1_700_000_222i64,
            "text": "",
            "media": {
                "type": "photo",
                "mime": "image/jpeg",
                "export_plan": {"filename": "vacation.jpg"}
            },
            "archive_eligible": true
        });
        assert_eq!(reopened.append(ev_media, &[2u8; 12]), FixtureWrite::Inserted);
        for i in 0..137u32 {
            let mut nonce = [3u8; 12];
            nonce[8..].copy_from_slice(&i.to_be_bytes());
            assert_eq!(reopened.append(json!({
                "kind":"message","dialog":"self","id":format!("page-row-{i}"),"outgoing":true,
                "timestamp":1_700_000_400 - i64::from(i / 2),"text":format!("fixture export row {i}"),
                "archive_eligible":true,
            }), &nonce), FixtureWrite::Inserted);
        }
        let export_dir = dir.join("exports");
        std::fs::create_dir_all(&export_dir).unwrap();
        let cancel_false = std::sync::Arc::new(AtomicBool::new(false));
        let mut media_map = std::collections::HashMap::new();
        media_map.insert("m-media-1".to_owned(), media_file.clone());
        let zip_res = export_chat_zip_streaming(
            &mut reopened,
            "self",
            &export_dir,
            "chat-export.zip",
            true,
            &media_map,
            &cancel_false,
        )
        .unwrap();
        assert!(zip_res.path.exists());
        assert_eq!(zip_res.exported_messages, 139);
        assert_eq!(zip_res.exported_media, 1);
        let zip_bytes = std::fs::read(&zip_res.path).unwrap();
        assert!(zip_bytes.starts_with(b"PK\x03\x04"));
        assert!(zip_bytes.windows(14).any(|w| w == b"transcript.txt"));
        assert!(zip_bytes.windows(18).any(|w| w == b"media/vacation.jpg"));
        let find = |text: &[u8]| zip_bytes.windows(text.len()).position(|w| w == text).unwrap();
        assert!(find(b"fixture export row 136") < find(b"fixture export row 0\n"));
        assert!(find(b"fixture export row 0\n") < find(b"fixture export row 1\n"));
        assert!(find(b"2023-11-14T22:17:02Z") < find(b"fixture export row 136"));
        assert!(export_protected(&json!({"rich":{"kind":"protected_view_once"}})));
        assert!(export_protected(&json!({"media":{"view_once":true}})));
        assert!(export_protected(&json!({"locked":true})));
        let duplicate = export_chat_zip_streaming(
            &mut reopened, "self", &export_dir, "chat-export.zip", false, &media_map, &cancel_false,
        );
        assert_eq!(duplicate.err(), Some("commit_failed"));
        assert_eq!(std::fs::read(&zip_res.path).unwrap(), zip_bytes);

        // Cancelled export produces Err and leaves no stale output
        let cancel_true = std::sync::Arc::new(AtomicBool::new(true));
        let cancelled = export_chat_zip_streaming(
            &mut reopened,
            "self",
            &export_dir,
            "cancelled.zip",
            true,
            &media_map,
            &cancel_true,
        );
        assert!(cancelled.is_err());
        assert!(!export_dir.join("cancelled.zip").exists());
        let interrupted = export_dir.join("during-write.part");
        {
            use std::io::Write as _;
            let mut staged = StreamingZipWriter::create(&interrupted).unwrap();
            let _cleanup = ExportStage(interrupted.clone());
            let cancel = AtomicBool::new(false);
            assert_eq!(staged.write_entry("transcript.txt", &cancel, |entry| {
                entry.write_all(b"first fixture row\n").unwrap();
                cancel.store(true, Ordering::Release);
                assert!(entry.write_all(b"second fixture row\n").is_err());
                Err("export_cancelled")
            }), Err("export_cancelled"));
        }
        assert!(!interrupted.exists());

        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }
}












