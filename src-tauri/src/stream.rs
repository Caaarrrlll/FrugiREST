//! Response body parsing for the UI: bytes in, events out. Streams are parsed as they arrive,
//! and lines or characters split across network chunks are carried over to the next chunk.

use serde::Serialize;

use crate::model::StreamMode;

/// Sent to the UI in batches (`Vec<StreamEvent>`) over a Tauri channel. Every request ends
/// with exactly one `End`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StreamEvent {
    /// The request head exactly as libcurl wrote it to the wire.
    Sent { text: String },
    /// Status line and headers of the final (non-1xx) response.
    Head {
        status: u16,
        reason: String,
        version: String,
        /// Names exactly as the server sent them, in order.
        headers: Vec<(String, String)>,
        mode: StreamMode,
        ttfb_ms: f64,
    },
    /// Raw body text (`raw` mode).
    Chunk { text: String },
    /// One NDJSON / JSON Lines / JSON text sequence record.
    Item { text: String },
    /// One server-sent event.
    Sse {
        event: String,
        data: String,
        id: String,
    },
    /// Body bytes received so far.
    Progress { bytes: u64 },
    End {
        outcome: Outcome,
        /// Set when `outcome` is `failed`.
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        total_ms: f64,
        bytes: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Complete,
    Cancelled,
    Failed,
}

/// The requested mode wins; otherwise it follows the response's `Content-Type`.
pub fn pick_mode(requested: Option<StreamMode>, content_type: &str) -> StreamMode {
    if let Some(mode) = requested {
        return mode;
    }
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match essence.as_str() {
        "text/event-stream" => StreamMode::Sse,
        "application/x-ndjson"
        | "application/ndjson"
        | "application/jsonl"
        | "application/x-jsonlines" => StreamMode::Ndjson,
        "application/json-seq" => StreamMode::JsonSeq,
        _ => StreamMode::Raw,
    }
}

/// Incremental parser for one response body.
pub struct Parser {
    mode: StreamMode,
    buffer: Vec<u8>,
    sse_event: String,
    sse_data: String,
    sse_id: String,
}

impl Parser {
    pub fn new(mode: StreamMode) -> Self {
        Parser {
            mode,
            buffer: Vec::new(),
            sse_event: String::new(),
            sse_data: String::new(),
            sse_id: String::new(),
        }
    }

    pub fn feed(&mut self, bytes: &[u8], out: &mut Vec<StreamEvent>) {
        self.buffer.extend_from_slice(bytes);

        if self.mode == StreamMode::Raw {
            let text = take_utf8(&mut self.buffer);
            if !text.is_empty() {
                // Merge with the previous raw chunk in the same batch: fewer, bigger strings.
                match out.last_mut() {
                    Some(StreamEvent::Chunk { text: last }) => last.push_str(&text),
                    _ => out.push(StreamEvent::Chunk { text }),
                }
            }
            return;
        }

        while let Some(position) = self.buffer.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=position).collect();
            let line = String::from_utf8_lossy(&line);
            self.line(line.trim_end_matches(['\n', '\r']), out);
        }
    }

    /// Call once the body has ended, to flush what is left in the buffer.
    pub fn finish(&mut self, out: &mut Vec<StreamEvent>) {
        if self.buffer.is_empty() {
            return;
        }
        let rest = std::mem::take(&mut self.buffer);
        let rest = String::from_utf8_lossy(&rest);
        match self.mode {
            StreamMode::Raw => out.push(StreamEvent::Chunk {
                text: rest.into_owned(),
            }),
            // An unterminated last line still counts as a record.
            StreamMode::Ndjson | StreamMode::JsonSeq => self.line(rest.trim_end_matches('\r'), out),
            // Per the SSE spec, an event without its closing blank line is discarded.
            StreamMode::Sse => {}
        }
    }

    fn line(&mut self, line: &str, out: &mut Vec<StreamEvent>) {
        match self.mode {
            StreamMode::Ndjson | StreamMode::JsonSeq => {
                // JSON text sequences (RFC 7464) start each record with RS (0x1E).
                let text = line.trim_start_matches('\u{1e}').trim();
                if !text.is_empty() {
                    out.push(StreamEvent::Item {
                        text: text.to_string(),
                    });
                }
            }
            StreamMode::Sse => self.sse_line(line, out),
            StreamMode::Raw => {}
        }
    }

    /// Server-sent events, following the WHATWG HTML "event stream interpretation" rules.
    fn sse_line(&mut self, line: &str, out: &mut Vec<StreamEvent>) {
        if line.is_empty() {
            let event = std::mem::take(&mut self.sse_event);
            if !self.sse_data.is_empty() {
                let mut data = std::mem::take(&mut self.sse_data);
                data.pop(); // the '\n' added after the last data line
                out.push(StreamEvent::Sse {
                    event: if event.is_empty() {
                        "message".to_string()
                    } else {
                        event
                    },
                    data,
                    id: self.sse_id.clone(),
                });
            }
            return;
        }
        if line.starts_with(':') {
            return; // comment or keep-alive
        }

        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "event" => self.sse_event = value.to_string(),
            "data" => {
                self.sse_data.push_str(value);
                self.sse_data.push('\n');
            }
            "id" if !value.contains('\0') => self.sse_id = value.to_string(),
            _ => {} // "retry" matters only once auto-reconnect exists; unknown fields are ignored
        }
    }
}

/// Takes the longest valid UTF-8 prefix out of `buffer`, keeping an incomplete trailing
/// character for the next chunk. Invalid bytes are replaced rather than stalling the stream.
fn take_utf8(buffer: &mut Vec<u8>) -> String {
    let valid = match std::str::from_utf8(buffer) {
        Ok(_) => buffer.len(),
        Err(error) if error.error_len().is_none() => error.valid_up_to(),
        Err(_) => {
            let text = String::from_utf8_lossy(buffer).into_owned();
            buffer.clear();
            return text;
        }
    };
    let rest = buffer.split_off(valid);
    let prefix = std::mem::replace(buffer, rest);
    String::from_utf8(prefix).expect("prefix checked as valid UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_all(mode: StreamMode, chunks: &[&[u8]]) -> Vec<StreamEvent> {
        let mut parser = Parser::new(mode);
        let mut out = Vec::new();
        for chunk in chunks {
            parser.feed(chunk, &mut out);
        }
        parser.finish(&mut out);
        out
    }

    fn items(out: Vec<StreamEvent>) -> Vec<String> {
        out.into_iter()
            .filter_map(|event| match event {
                StreamEvent::Item { text } => Some(text),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sse_events_split_across_chunks() {
        let out = feed_all(
            StreamMode::Sse,
            &[
                b"id: 1\nevent: ti",
                b"ck\ndata: a\ndata: b\n\n: keep-alive\n\ndata: c\r\n\r\n",
            ],
        );
        let events: Vec<(String, String, String)> = out
            .into_iter()
            .filter_map(|event| match event {
                StreamEvent::Sse { event, data, id } => Some((event, data, id)),
                _ => None,
            })
            .collect();
        assert_eq!(
            events,
            vec![
                ("tick".into(), "a\nb".into(), "1".into()),
                ("message".into(), "c".into(), "1".into()),
            ]
        );
    }

    #[test]
    fn sse_drops_unterminated_last_event() {
        let out = feed_all(StreamMode::Sse, &[b"data: complete\n\ndata: cut off"]);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn ndjson_and_json_seq_records() {
        let ndjson = feed_all(
            StreamMode::Ndjson,
            &[b"{\"a\":1}\n{\"a\"", b":2}\n\n{\"a\":3}"],
        );
        let json_seq = feed_all(StreamMode::JsonSeq, &[b"\x1e{\"a\":1}\n\x1e{\"a\":2}\n"]);
        assert_eq!(items(ndjson), vec!["{\"a\":1}", "{\"a\":2}", "{\"a\":3}"]);
        assert_eq!(items(json_seq), vec!["{\"a\":1}", "{\"a\":2}"]);
    }

    #[test]
    fn raw_keeps_split_utf8_characters_and_merges_chunks() {
        let euro = "€".as_bytes(); // 3 bytes
        let out = feed_all(StreamMode::Raw, &[b"price ", &euro[..1], &euro[1..], b"5"]);
        assert_eq!(
            out,
            vec![StreamEvent::Chunk {
                text: "price €5".into()
            }]
        );
    }

    #[test]
    fn mode_from_content_type_or_override() {
        assert_eq!(
            pick_mode(None, "text/event-stream; charset=utf-8"),
            StreamMode::Sse
        );
        assert_eq!(pick_mode(None, "Application/X-NDJSON"), StreamMode::Ndjson);
        assert_eq!(pick_mode(None, "application/json-seq"), StreamMode::JsonSeq);
        assert_eq!(pick_mode(None, "application/json"), StreamMode::Raw);
        assert_eq!(
            pick_mode(Some(StreamMode::Ndjson), "text/plain"),
            StreamMode::Ndjson
        );
    }

    #[test]
    fn end_event_json_shape() {
        let end = StreamEvent::End {
            outcome: Outcome::Cancelled,
            error: None,
            total_ms: 1.5,
            bytes: 10,
        };
        assert_eq!(
            serde_json::to_string(&end).unwrap(),
            r#"{"kind":"end","outcome":"cancelled","totalMs":1.5,"bytes":10}"#
        );
    }
}
