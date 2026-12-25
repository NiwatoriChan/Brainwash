//! Pluggable HTTP transport abstraction with a zero-dependency `curl` implementation
//! and an in-memory mock transport for unit tests.

use std::collections::VecDeque;
use std::process::Command;
use std::sync::Mutex;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl HttpMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Patch => "PATCH",
            HttpMethod::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Get,
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn post(url: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Post,
            url: url.into(),
            headers: Vec::new(),
            body: Some(body.into()),
        }
    }

    pub fn patch(url: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Patch,
            url: url.into(),
            headers: Vec::new(),
            body: Some(body.into()),
        }
    }

    pub fn delete(url: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Delete,
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn bearer(mut self, token: &str) -> Self {
        self.headers
            .push(("Authorization".into(), format!("Bearer {}", token.trim())));
        self
    }

    pub fn header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((key.into(), value.into()));
        self
    }

    pub fn json_content(self) -> Self {
        self.header("Content-Type", "application/json")
    }
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

impl HttpResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn ensure_success(&self, context: &str) -> Result<&Self> {
        if self.is_success() {
            Ok(self)
        } else {
            let preview: String = self.body.chars().take(240).collect();
            Err(Error::Sync(format!(
                "{context} failed (HTTP {}): {preview}",
                self.status
            )))
        }
    }
}

/// Abstract synchronous HTTP client used by Google Calendar & Keep sync clients.
pub trait HttpTransport: Send + Sync {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse>;
}

/// Production HTTP transport backed by the system `curl` binary (declared in `shell.nix`).
/// Avoids pulling OpenSSL/ring/rustls crates into the workspace build.
#[derive(Debug, Default, Clone, Copy)]
pub struct CurlTransport;

impl HttpTransport for CurlTransport {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse> {
        const STATUS_MARKER: &str = "\n__BRAINWASH_HTTP_STATUS__:";
        let mut cmd = Command::new("curl");
        cmd.arg("-sS")
            .arg("-X")
            .arg(request.method.as_str())
            .arg("--connect-timeout")
            .arg("10")
            .arg("--max-time")
            .arg("30")
            .arg("-w")
            .arg(format!("{STATUS_MARKER}%{{http_code}}"));

        for (k, v) in &request.headers {
            cmd.arg("-H").arg(format!("{k}: {v}"));
        }
        if let Some(ref body) = request.body {
            cmd.arg("--data-raw").arg(body);
        }
        cmd.arg(&request.url);

        let output = cmd.output().map_err(|e| {
            Error::Sync(format!(
                "failed to execute curl (ensure curl is installed): {e}"
            ))
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(Error::Sync(format!("curl transport error: {}", stderr.trim())));
        }

        let raw = String::from_utf8_lossy(&output.stdout);
        let (body, status_str) = raw
            .rsplit_once(STATUS_MARKER)
            .ok_or_else(|| Error::Sync("missing HTTP status marker from curl".into()))?;
        let status = status_str
            .trim()
            .parse::<u16>()
            .map_err(|e| Error::Sync(format!("invalid HTTP status '{status_str}': {e}")))?;

        Ok(HttpResponse {
            status,
            body: body.to_string(),
        })
    }
}

/// Deterministic FIFO mock HTTP transport for unit tests.
#[derive(Debug, Default)]
pub struct MockTransport {
    responses: Mutex<VecDeque<HttpResponse>>,
    recorded: Mutex<Vec<HttpRequest>>,
}

impl MockTransport {
    pub fn new(responses: Vec<HttpResponse>) -> Self {
        Self {
            responses: Mutex::new(responses.into()),
            recorded: Mutex::new(Vec::new()),
        }
    }

    pub fn push(&self, status: u16, body: impl Into<String>) {
        self.responses
            .lock()
            .expect("mock lock")
            .push_back(HttpResponse {
                status,
                body: body.into(),
            });
    }

    pub fn recorded(&self) -> Vec<HttpRequest> {
        self.recorded.lock().expect("mock lock").clone()
    }
}

impl HttpTransport for MockTransport {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse> {
        self.recorded
            .lock()
            .expect("mock lock")
            .push(request.clone());
        self.responses
            .lock()
            .expect("mock lock")
            .pop_front()
            .ok_or_else(|| Error::Sync("MockTransport ran out of queued responses".into()))
    }
}

/// Minimal percent-encoder for URL query parameters and path segments.
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}
