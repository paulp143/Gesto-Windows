//! One request over HTTPS with WinHTTP. This is the only network code of Gesto: no cookies, no
//! sign-in, no redirects, no retries.

use std::ffi::c_void;
use std::ptr;
use std::time::{Duration, Instant};

use gesto_core::{HttpAnswer, ReleaseVersion, UpdateRequest};
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_DISABLE_REDIRECTS,
    WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_CUSTOM,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_RETRY_AFTER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR, w};

/// How long finding the server, connecting and sending may take, each.
const CONNECT_TIMEOUT_MS: i32 = 10_000;
/// How long the server may stay silent.
const ANSWER_TIMEOUT_MS: i32 = 30_000;
/// How much is read at a time.
const CHUNK: usize = 16 * 1024;
/// Longest header that is read, in UTF-16 units.
const HEADER_CAPACITY: usize = 4096;
/// Longest time for an answer to a request without a known size: the data of a release and the
/// signature.
const ANSWER_DEADLINE: Duration = Duration::from_secs(60);
/// Longest time for a setup file. Slow connections must get through it.
const SETUP_DEADLINE: Duration = Duration::from_secs(30 * 60);

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchError {
    /// No connection, a time limit, or a certificate that does not hold.
    Unreachable,
    /// The answer is longer than the request allows.
    TooLarge,
}

impl From<windows::core::Error> for FetchError {
    fn from(_: windows::core::Error) -> Self {
        Self::Unreachable
    }
}

/// Sends `request` and reads the whole answer. It blocks until then.
pub fn get(request: &UpdateRequest, progress: impl FnMut(usize)) -> Result<HttpAnswer, FetchError> {
    let (host, path) = split(&request.url).ok_or(FetchError::Unreachable)?;
    fetch(host, INTERNET_DEFAULT_HTTPS_PORT, &path, request, progress)
}

/// Host and path of an address. Only plain HTTPS addresses without a port or user name.
fn split(url: &str) -> Option<(&str, String)> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let is_plain = !host.is_empty()
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'));
    is_plain.then(|| (host, format!("/{path}")))
}

/// Like [`get`], for any port, so that a test can answer.
pub(crate) fn fetch(
    host: &str,
    port: u16,
    path: &str,
    request: &UpdateRequest,
    progress: impl FnMut(usize),
) -> Result<HttpAnswer, FetchError> {
    let agent = HSTRING::from(format!("Gesto/{}", ReleaseVersion::RUNNING));
    // SAFETY: The texts are zero-terminated and outlive the call. Without a flag the session is
    // synchronous.
    let session = Handle::new(unsafe {
        WinHttpOpen(
            &agent,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    })?;
    // SAFETY: The session is open.
    unsafe {
        WinHttpSetTimeouts(
            session.0,
            CONNECT_TIMEOUT_MS,
            CONNECT_TIMEOUT_MS,
            CONNECT_TIMEOUT_MS,
            ANSWER_TIMEOUT_MS,
        )
    }?;
    // The registry can change the default of Windows, so the versions are named here.
    session.set(
        WINHTTP_OPTION_SECURE_PROTOCOLS,
        WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    )?;
    let host = HSTRING::from(host);
    // SAFETY: The session is open, and the name is zero-terminated.
    let connection = Handle::new(unsafe { WinHttpConnect(session.0, &host, port, 0) })?;
    let path = HSTRING::from(path);
    // SAFETY: The connection is open, the texts are zero-terminated, and no list of types is given.
    let call = Handle::new(unsafe {
        WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    })?;
    call.set(
        WINHTTP_OPTION_DISABLE_FEATURE,
        WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION,
    )?;
    let headers: Vec<u16> = format!(
        "Accept: {}\r\nX-GitHub-Api-Version: 2022-11-28\r\n",
        request.accept
    )
    .encode_utf16()
    .collect();
    // SAFETY: The request is open, and the headers outlive the call, which passes their length.
    unsafe { WinHttpSendRequest(call.0, Some(&headers), None, 0, 0, 0) }?;
    // SAFETY: The request was sent.
    unsafe { WinHttpReceiveResponse(call.0, ptr::null_mut()) }?;

    let is_rate_limited = call
        .header(WINHTTP_QUERY_RETRY_AFTER, PCWSTR::null())
        .is_some()
        || call
            .header(WINHTTP_QUERY_CUSTOM, w!("x-ratelimit-remaining"))
            .is_some_and(|left| left == "0");
    let deadline = if request.total.is_some() {
        SETUP_DEADLINE
    } else {
        ANSWER_DEADLINE
    };
    let status = call.status()?;
    Ok(HttpAnswer {
        status,
        location: call.header(WINHTTP_QUERY_LOCATION, PCWSTR::null()),
        is_rate_limited,
        // The text of a redirect or an error is not needed, and it may be longer than the limit.
        body: if status == 200 {
            call.body(request.limit, deadline, progress)?
        } else {
            Vec::new()
        },
    })
}

/// A WinHTTP handle. Later ones depend on earlier ones, and Rust drops them in reverse order.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, FetchError> {
        if raw.is_null() {
            return Err(FetchError::Unreachable);
        }
        Ok(Self(raw))
    }

    /// Sets an option that is a number.
    fn set(&self, option: u32, value: u32) -> Result<(), FetchError> {
        // SAFETY: The handle is open, and the bytes outlive the call, which passes their length.
        unsafe {
            WinHttpSetOption(
                Some(self.0.cast_const()),
                option,
                Some(&value.to_ne_bytes()),
            )
        }?;
        Ok(())
    }

    fn status(&self) -> Result<u16, FetchError> {
        let mut status = 0_u32;
        let mut length = size_of::<u32>() as u32;
        // SAFETY: The answer has arrived. The buffer is a live number, and `length` is its size.
        unsafe {
            WinHttpQueryHeaders(
                self.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&raw mut status).cast()),
                &mut length,
                ptr::null_mut(),
            )
        }?;
        u16::try_from(status).map_err(|_| FetchError::Unreachable)
    }

    /// A header of the answer. `None` if there is none.
    fn header(&self, level: u32, name: PCWSTR) -> Option<String> {
        let mut text = vec![0_u16; HEADER_CAPACITY];
        let mut length = size_of_val(text.as_slice()) as u32;
        // SAFETY: The answer has arrived. `length` is the size of the live buffer in bytes, and the
        // name is null or a static text.
        unsafe {
            WinHttpQueryHeaders(
                self.0,
                level,
                name,
                Some(text.as_mut_ptr().cast()),
                &mut length,
                ptr::null_mut(),
            )
        }
        .ok()?;
        // On success `length` counts the bytes without the terminating zero.
        text.get(..length as usize / size_of::<u16>())
            .map(String::from_utf16_lossy)
    }

    /// The content, at most `limit` bytes.
    fn body(
        &self,
        limit: usize,
        deadline: Duration,
        mut progress: impl FnMut(usize),
    ) -> Result<Vec<u8>, FetchError> {
        let started = Instant::now();
        let mut body = Vec::new();
        let mut chunk = vec![0_u8; CHUNK];
        loop {
            let mut read = 0;
            // SAFETY: The answer has arrived, and the buffer is live and `CHUNK` bytes long.
            unsafe { WinHttpReadData(self.0, chunk.as_mut_ptr().cast(), CHUNK as u32, &mut read) }?;
            let part = chunk.get(..read as usize).unwrap_or_default();
            if part.is_empty() {
                return Ok(body);
            }
            if body.len() + part.len() > limit {
                return Err(FetchError::TooLarge);
            }
            body.extend_from_slice(part);
            progress(body.len());
            // The limit of one read does not bound the whole answer, so the time of all reads does.
            if started.elapsed() > deadline {
                return Err(FetchError::Unreachable);
            }
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: The handle was opened by us and is closed only here, on the thread that uses it.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_split_into_host_and_path() {
        assert_eq!(
            split("https://api.github.com/repos/a/b?x=1"),
            Some(("api.github.com", "/repos/a/b?x=1".to_owned()))
        );
    }

    #[test]
    fn other_addresses_are_refused() {
        for url in [
            "http://api.github.com/x",
            "https://api.github.com",
            "https:///x",
            "https://user@api.github.com/x",
            "https://api.github.com:8443/x",
        ] {
            assert_eq!(split(url), None, "{url}");
        }
    }
}
