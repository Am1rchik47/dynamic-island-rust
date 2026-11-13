//! A small HTTP client that uses the HTTP stack of Windows.
//!
//! The system does the TLS, the certificates come from the Windows store and
//! nothing has to be compiled: the island talks to the internet without a
//! single extra library.

use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::*;

/// The parts of a web address.
pub struct Url {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    /// The path with the query, as the server wants it.
    pub path: String,
}

impl Url {
    /// Read a web address.
    pub fn parse(url: &str) -> Option<Url> {
        let (secure, rest) = match url.split_once("://") {
            Some(("https", rest)) => (true, rest),
            Some(("http", rest)) => (false, rest),
            _ => return None,
        };
        let (host_port, path) = match rest.find('/') {
            Some(index) => (&rest[..index], &rest[index..]),
            None => (rest, "/"),
        };
        let (host, port) = match host_port.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok()?),
            None => (host_port, if secure { 443 } else { 80 }),
        };
        if host.is_empty() {
            return None;
        }
        Some(Url {
            secure,
            host: host.to_string(),
            port,
            path: path.to_string(),
        })
    }
}

/// Fetch a page and return it as text.
pub fn get(url: &str) -> Option<String> {
    let parsed = Url::parse(url)?;
    unsafe {
        let agent = wide("Atoll/1.0");
        let session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return None;
        }

        // Do not wait forever.
        let timeout: u32 = 8;
        let bytes = timeout.to_ne_bytes();
        let handle = Some(session as *const c_void);
        let _ = WinHttpSetOption(handle, WINHTTP_OPTION_CONNECT_TIMEOUT, Some(bytes.as_slice()));
        let _ = WinHttpSetOption(handle, WINHTTP_OPTION_SEND_TIMEOUT, Some(bytes.as_slice()));
        let _ = WinHttpSetOption(handle, WINHTTP_OPTION_RECEIVE_TIMEOUT, Some(bytes.as_slice()));

        let host = wide(&parsed.host);
        let connect = WinHttpConnect(session, PCWSTR(host.as_ptr()), parsed.port, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let verb = wide("GET");
        let path = wide(&parsed.path);
        let flags = if parsed.secure {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpOpenRequest(
            connect,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let result = (|| -> Option<String> {
            WinHttpSendRequest(request, None, None, 0, 0, 0).ok()?;
            WinHttpReceiveResponse(request, std::ptr::null_mut()).ok()?;

            let mut body = Vec::new();
            let mut buffer = vec![0u8; 8192];
            loop {
                let mut available = 0u32;
                WinHttpQueryDataAvailable(request, &mut available).ok()?;
                if available == 0 {
                    break;
                }
                let mut read = 0u32;
                let want = available.min(buffer.len() as u32) as u32;
                WinHttpReadData(request, buffer.as_mut_ptr() as *mut c_void, want, &mut read).ok()?;
                if read == 0 {
                    break;
                }
                body.extend_from_slice(&buffer[..read as usize]);
                if body.len() > 4 * 1024 * 1024 {
                    break;
                }
            }
            String::from_utf8(body).ok()
        })();

        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);
        result
    }
}

/// Turn a text into a wide string with a zero at the end.
fn wide(text: &str) -> Vec<u16> {
    let mut out: Vec<u16> = text.encode_utf16().collect();
    out.push(0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read() {
        let url = Url::parse("https://api.open-meteo.com/v1/forecast?latitude=1").unwrap();
        assert!(url.secure);
        assert_eq!(url.host, "api.open-meteo.com");
        assert_eq!(url.port, 443);
        assert_eq!(url.path, "/v1/forecast?latitude=1");
    }

    #[test]
    fn plain_http_works_too() {
        let url = Url::parse("http://example.com").unwrap();
        assert!(!url.secure);
        assert_eq!(url.port, 80);
        assert_eq!(url.path, "/");
    }

    #[test]
    fn broken_addresses_are_refused() {
        assert!(Url::parse("ftp://example.com").is_none());
        assert!(Url::parse("example.com").is_none());
    }
}
