//! HTTP engine on libcurl: send a request, stream the response to the UI as it arrives,
//! cancel it at any time.
//!
//! libcurl because it sends header names exactly as typed and lets us remove its default
//! headers. Each request runs on its own thread with curl's multi interface, so one loop
//! handles reading, batching events for the UI, and cancellation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use curl::easy::{Easy2, Handler, HttpVersion as CurlVersion, InfoType, List, SslOpt, WriteError};
use curl::multi::Multi;
use serde::Deserialize;

use crate::model::{HttpVersion, NameValue, StreamMode};
use crate::stream::{Outcome, Parser, StreamEvent, pick_mode};

/// Most events in one batch, so one IPC message never gets huge.
const MAX_BATCH_EVENTS: usize = 2000;
/// Most body bytes in one batch. Above this the transfer pauses until the batch is sent, so a
/// fast, large body can't flood the UI with one huge message (seen as 50+ ms frames).
const MAX_BATCH_BYTES: usize = 256 * 1024;
/// How long to gather events after the first one before sending them to the UI.
const BATCH_WINDOW: Duration = Duration::from_millis(8);
/// Longest the request loop sleeps, which bounds how long a cancel takes to apply.
const POLL: Duration = Duration::from_millis(50);

/// A request ready to send: variables resolved, folder headers and auth already applied.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendSpec {
    pub method: String,
    pub url: String,
    /// Disabled rows are skipped.
    #[serde(default)]
    pub headers: Vec<NameValue>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub http_version: HttpVersion,
    #[serde(default = "verify_by_default")]
    pub verify_tls: bool,
    /// `None` detects the mode from the response's `Content-Type`.
    #[serde(default)]
    pub stream_mode: Option<StreamMode>,
}

fn verify_by_default() -> bool {
    true
}

/// Runs a request to completion, cancellation or failure. `send` gets event batches and
/// returns false when the UI has gone away. The last batch always ends with one `End` event,
/// except when the UI went away.
pub fn run_request(
    spec: &SendSpec,
    cancel: &AtomicBool,
    send: &mut dyn FnMut(Vec<StreamEvent>) -> bool,
) {
    let start = Instant::now();
    let fail = |message: String| StreamEvent::End {
        outcome: Outcome::Failed,
        error: Some(message),
        total_ms: elapsed_ms(start),
        bytes: 0,
    };

    let easy = match build_easy(spec, start) {
        Ok(easy) => easy,
        Err(message) => {
            send(vec![fail(message)]);
            return;
        }
    };

    let multi = Multi::new();
    let mut handle = match multi.add2(easy) {
        Ok(handle) => handle,
        Err(error) => {
            send(vec![fail(error.to_string())]);
            return;
        }
    };

    let mut loop_error = None;
    let mut cancelled = false;
    loop {
        let running = match multi.perform() {
            Ok(running) => running,
            Err(error) => {
                loop_error = Some(error.to_string());
                break;
            }
        };
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }

        let collector = handle.get_mut();
        // A pause always takes the batch, even an empty one (a long partial SSE line), so the
        // byte count resets and the transfer can go on.
        if collector.paused || collector.should_flush() {
            let batch = collector.take_batch();
            if !batch.is_empty() && !send(batch) {
                let _ = multi.remove2(handle);
                return; // window closed or channel dropped: nobody to tell
            }
        }
        if collector.paused {
            // The full batch has been sent; let the body flow again.
            collector.paused = false;
            if let Err(error) = handle.unpause_write() {
                loop_error = Some(curl_error(&error));
                break;
            }
            continue;
        }
        if running == 0 {
            break;
        }

        let timeout = collector
            .time_until_flush()
            .map_or(POLL, |until| until.min(POLL));
        if let Err(error) = multi.wait(&mut [], timeout) {
            loop_error = Some(error.to_string());
            break;
        }
    }

    let mut result = Ok(());
    if !cancelled {
        multi.messages(|message| {
            if let Some(transfer) = message.result_for2(&handle) {
                result = transfer;
            }
        });
    }

    let mut easy = match multi.remove2(handle) {
        Ok(easy) => easy,
        Err(error) => {
            send(vec![fail(error.to_string())]);
            return;
        }
    };
    let collector = easy.get_mut();
    let mut batch = collector.take_batch();
    if !cancelled && let Some(parser) = collector.parser.as_mut() {
        parser.finish(&mut batch);
    }

    let (outcome, error) = if cancelled {
        (Outcome::Cancelled, None)
    } else if let Some(message) = loop_error {
        (Outcome::Failed, Some(message))
    } else if let Err(error) = result {
        (Outcome::Failed, Some(curl_error(&error)))
    } else {
        (Outcome::Complete, None)
    };
    batch.push(StreamEvent::End {
        outcome,
        error,
        total_ms: elapsed_ms(start),
        bytes: collector.bytes,
    });
    send(batch);
}

fn build_easy(spec: &SendSpec, start: Instant) -> Result<Easy2<Collector>, String> {
    let method = spec.method.trim();
    if !is_token(method) {
        return Err(format!(
            "invalid method {method:?}: use letters, digits or !#$%&'*+-.^_`|~"
        ));
    }

    let mut easy = Easy2::new(Collector::new(spec.stream_mode, start));
    let setup = |easy: &mut Easy2<Collector>| -> Result<(), curl::Error> {
        easy.url(&spec.url)?;
        easy.verbose(true)?; // needed for the debug callback that captures the sent request head

        match method {
            "HEAD" => easy.nobody(true)?, // curl would otherwise wait for a body
            "GET" if spec.body.is_none() => easy.get(true)?,
            _ => easy.custom_request(method)?,
        }
        if let Some(body) = &spec.body {
            easy.post_fields_copy(body.as_bytes())?;
        }

        easy.http_version(match spec.http_version {
            HttpVersion::Http1_1 => CurlVersion::V11,
            // Plain http:// can only do HTTP/2 with prior knowledge (h2c); https negotiates it.
            HttpVersion::Http2 if spec.url.starts_with("http://") => CurlVersion::V2PriorKnowledge,
            HttpVersion::Http2 => CurlVersion::V2,
            // HTTP/2 over TLS when the server offers it, else HTTP/1.1.
            HttpVersion::Auto => CurlVersion::V2TLS,
        })?;

        if !spec.verify_tls {
            easy.ssl_verify_peer(false)?;
            easy.ssl_verify_host(false)?;
        }
        // Check certificate revocation, but don't fail when the revocation server can't be
        // reached (offline, or a private CA without one).
        easy.ssl_options(SslOpt::new().revoke_best_effort(true))?;

        easy.http_headers(header_list(spec)?)?;
        Ok(())
    };
    setup(&mut easy).map_err(|error| curl_error(&error))?;
    Ok(easy)
}

/// Headers go out exactly as typed. curl's own defaults are removed unless the user set them,
/// so nothing is sent that isn't visible in the request (apart from `Host` and
/// `Content-Length`, which the protocol needs).
fn header_list(spec: &SendSpec) -> Result<List, curl::Error> {
    let enabled: Vec<&NameValue> = spec.headers.iter().filter(|row| row.enabled).collect();
    let user_has = |wanted: &str| {
        enabled
            .iter()
            .any(|row| row.name.trim().eq_ignore_ascii_case(wanted))
    };

    let mut list = List::new();
    for row in &enabled {
        if row.value.is_empty() {
            list.append(&format!("{};", row.name))?; // curl's syntax for an empty value
        } else {
            list.append(&format!("{}: {}", row.name, row.value))?;
        }
    }
    for default in ["Accept", "Expect"] {
        if !user_has(default) {
            list.append(&format!("{default}:"))?;
        }
    }
    if spec.body.is_some() && !user_has("Content-Type") {
        list.append("Content-Type:")?; // curl would add application/x-www-form-urlencoded
    }
    Ok(list)
}

/// RFC 9110 method token: one or more `tchar`.
fn is_token(method: &str) -> bool {
    !method.is_empty()
        && method
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

/// libcurl callbacks land here: header lines, body bytes and debug output.
struct Collector {
    requested_mode: Option<StreamMode>,
    start: Instant,
    status: Option<(String, u16, String)>,
    headers: Vec<(String, String)>,
    parser: Option<Parser>,
    bytes: u64,
    pending: Vec<StreamEvent>,
    pending_bytes: usize,
    pending_since: Option<Instant>,
    flush_now: bool,
    /// Set when the write callback paused the transfer because the batch is full.
    paused: bool,
}

impl Collector {
    fn new(requested_mode: Option<StreamMode>, start: Instant) -> Self {
        Collector {
            requested_mode,
            start,
            status: None,
            headers: Vec::new(),
            parser: None,
            bytes: 0,
            pending: Vec::new(),
            pending_bytes: 0,
            pending_since: None,
            flush_now: false,
            paused: false,
        }
    }

    fn mark_pending(&mut self) {
        if !self.pending.is_empty() && self.pending_since.is_none() {
            self.pending_since = Some(Instant::now());
        }
    }

    fn should_flush(&self) -> bool {
        match self.pending_since {
            None => false,
            Some(since) => {
                self.flush_now
                    || self.pending.len() >= MAX_BATCH_EVENTS
                    || since.elapsed() >= BATCH_WINDOW
            }
        }
    }

    fn time_until_flush(&self) -> Option<Duration> {
        self.pending_since
            .map(|since| BATCH_WINDOW.saturating_sub(since.elapsed()))
    }

    fn take_batch(&mut self) -> Vec<StreamEvent> {
        let mut batch = std::mem::take(&mut self.pending);
        if self.parser.is_some() && !batch.is_empty() {
            batch.push(StreamEvent::Progress { bytes: self.bytes });
        }
        self.pending_bytes = 0;
        self.pending_since = None;
        self.flush_now = false;
        batch
    }
}

impl Handler for Collector {
    fn header(&mut self, data: &[u8]) -> bool {
        let line = String::from_utf8_lossy(data);
        let line = line.trim_end_matches(['\r', '\n']);

        if let Some(rest) = line.strip_prefix("HTTP/") {
            // A status line starts a new header block (1xx responses come first).
            let mut parts = rest.splitn(3, ' ');
            let version = format!("HTTP/{}", parts.next().unwrap_or(""));
            let status = parts.next().and_then(|code| code.parse().ok()).unwrap_or(0);
            let reason = parts.next().unwrap_or("").to_string();
            self.status = Some((version, status, reason));
            self.headers.clear();
        } else if line.is_empty() {
            // End of a header block. Only the final (non-1xx) block starts the body.
            if let Some((version, status, reason)) = self.status.clone()
                && status >= 200
                && self.parser.is_none()
            {
                let content_type = self
                    .headers
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
                    .map_or("", |(_, value)| value.as_str());
                let mode = pick_mode(self.requested_mode, content_type);
                self.parser = Some(Parser::new(mode));
                self.pending.push(StreamEvent::Head {
                    status,
                    reason,
                    version,
                    headers: self.headers.clone(),
                    mode,
                    ttfb_ms: elapsed_ms(self.start),
                });
                self.flush_now = true;
                self.mark_pending();
            }
        } else if let Some((name, value)) = line.split_once(':') {
            self.headers
                .push((name.to_string(), value.trim().to_string()));
        }
        true
    }

    fn write(&mut self, data: &[u8]) -> Result<usize, WriteError> {
        if self.pending_bytes >= MAX_BATCH_BYTES {
            // Batch full: libcurl keeps this data and hands it over again after unpausing.
            self.paused = true;
            return Err(WriteError::Pause);
        }
        self.bytes += data.len() as u64;
        self.pending_bytes += data.len();
        if let Some(parser) = self.parser.as_mut() {
            parser.feed(data, &mut self.pending);
            self.mark_pending();
        }
        Ok(data.len())
    }

    fn debug(&mut self, kind: InfoType, data: &[u8]) {
        if let InfoType::HeaderOut = kind {
            self.pending.push(StreamEvent::Sent {
                text: String::from_utf8_lossy(data).into_owned(),
            });
            self.mark_pending();
        }
    }
}

fn elapsed_ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// curl's detail line when it has one ("Failed to connect to ... after 0 ms: Could not connect
/// to server"), which already says more than the generic description.
fn curl_error(error: &curl::Error) -> String {
    match error.extra_description() {
        Some(extra) => extra.to_string(),
        None => error.description().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_tokens() {
        for good in ["GET", "QUERY", "PROPFIND", "M-SEARCH", "x_custom"] {
            assert!(is_token(good), "{good}");
        }
        for bad in ["", "GET POST", "GÉT", "GET\r\n", "(GET)"] {
            assert!(!is_token(bad), "{bad:?}");
        }
    }

    #[test]
    fn invalid_method_fails_without_sending() {
        let spec = SendSpec {
            method: "BAD METHOD".into(),
            url: "http://127.0.0.1:9/".into(),
            headers: vec![],
            body: None,
            http_version: HttpVersion::Auto,
            verify_tls: true,
            stream_mode: None,
        };
        let mut batches = Vec::new();
        run_request(&spec, &AtomicBool::new(false), &mut |batch| {
            batches.push(batch);
            true
        });
        assert!(matches!(
            batches.as_slice(),
            [batch] if matches!(&batch[..], [StreamEvent::End { outcome: Outcome::Failed, .. }])
        ));
    }
}
