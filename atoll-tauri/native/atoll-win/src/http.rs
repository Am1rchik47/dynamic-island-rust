//! The local bridge: a tiny HTTP server that only listens on 127.0.0.1 and
//! only answers calls that carry the island's secret.
//!
//! This is how the AI agents talk to the island. A web page cannot reach it:
//! the server refuses requests that come with an `Origin` or a `Referer`, it
//! wants the right content type, a small body and the secret that only the
//! current Windows user can read.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The biggest body the bridge accepts.
const MAX_BODY: usize = 1_000_000;

/// The header the caller has to send.
pub const TOKEN_HEADER: &str = "x-island-token";

/// What the bridge answers with.
pub type Responder = Arc<dyn Fn(&str, serde_json::Value) -> Option<String> + Send + Sync>;

/// The bridge server.
pub struct BridgeServer {
    port: u16,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    token: String,
}

impl BridgeServer {
    /// Start the server on a port. Returns an error when the port is busy.
    pub fn start(port: u16, token: &str, responder: Responder) -> std::io::Result<BridgeServer> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let token = token.to_string();
        let token_for_server = token.clone();
        let handle = std::thread::Builder::new()
            .name("atoll-bridge".into())
            .spawn(move || {
                listener.set_nonblocking(true).ok();
                let token = token_for_server.clone();
                while !stop_thread.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let token = token.clone();
                            let responder = responder.clone();
                            std::thread::spawn(move || {
                                let _ = handle_connection(stream, &token, responder);
                            });
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(BridgeServer {
            port,
            stop,
            handle: Some(handle),
            token: token.to_string(),
        })
    }

    /// The port the server listens on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The secret the callers have to send.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Stop the server.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for BridgeServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Read one request, check it, and answer it.
fn handle_connection(
    mut stream: TcpStream,
    token: &str,
    responder: Responder,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(120)))?;
    let mut reader = BufReader::new(stream.try_clone()?);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();

    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
        }
        if headers.len() > 64 {
            break;
        }
    }

    let header = |name: &str| -> Option<&str> {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    };

    // A web page must not be able to talk to the bridge.
    if method != "POST" {
        return respond(&mut stream, 403, "");
    }
    if header("origin").is_some() || header("referer").is_some() {
        return respond(&mut stream, 403, "");
    }
    let content_type = header("content-type").unwrap_or("");
    if !content_type.to_ascii_lowercase().starts_with("application/json") {
        return respond(&mut stream, 403, "");
    }
    let sent = header(TOKEN_HEADER).unwrap_or("");
    if !constant_time_eq(sent.as_bytes(), token.as_bytes()) {
        return respond(&mut stream, 403, "");
    }

    let length: usize = header("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if length > MAX_BODY {
        return respond(&mut stream, 413, "");
    }
    let mut body = vec![0u8; length];
    if length > 0 {
        reader.read_exact(&mut body)?;
    }

    let value: serde_json::Value = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
    let answer = responder(&path, value);
    match answer {
        Some(text) => respond(&mut stream, 200, &text),
        None => respond(&mut stream, 200, "{}"),
    }
}

/// Write an answer.
fn respond(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        403 => "Forbidden",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

/// Compare two secrets without telling how much matched.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Read the island's secret from disk, or make a new one.
pub fn load_or_create_token(path: &std::path::Path) -> String {
    if let Ok(text) = std::fs::read_to_string(path) {
        let text = text.trim().to_string();
        if text.len() >= 32 {
            return text;
        }
    }
    let token = random_hex(32);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, &token);
    token
}

/// A random secret as a hex string.
pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    if !fill_random(&mut buffer) {
        // Fall back to something that at least differs between runs.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut state = nanos ^ (std::process::id() as u64) << 32;
        for slot in buffer.iter_mut() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *slot = (state & 0xff) as u8;
        }
    }
    let mut out = String::with_capacity(bytes * 2);
    for byte in buffer {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Fill a buffer with random bytes from the operating system.
fn fill_random(buffer: &mut [u8]) -> bool {
    use windows::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    unsafe {
        // The status is a number: zero or more means success.
        let status = BCryptGenRandom(
            windows::Win32::Security::Cryptography::BCRYPT_ALG_HANDLE(
                std::ptr::null_mut(),
            ),
            buffer,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        );
        status.0 >= 0
    }
}
