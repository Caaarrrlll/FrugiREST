//! Live engine tests against the local test server. They are ignored by default; run them with
//! the server started:
//!
//!     node test-server/server.mjs
//!     cargo test -- --ignored --nocapture

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use frugirest_lib::http::{SendSpec, run_request};
use frugirest_lib::model::{HttpVersion, NameValue};
use serde_json::Value;

const PLAIN: &str = "http://127.0.0.1:4010";
const H2C: &str = "http://127.0.0.1:4011";
const TLS: &str = "https://127.0.0.1:4012";

fn spec(method: &str, url: &str) -> SendSpec {
    SendSpec {
        method: method.into(),
        url: url.into(),
        headers: vec![],
        body: None,
        http_version: HttpVersion::Auto,
        // The test server's TLS port uses a self-signed certificate.
        verify_tls: false,
        stream_mode: None,
    }
}

fn header(name: &str, value: &str, enabled: bool) -> NameValue {
    NameValue {
        name: name.into(),
        value: value.into(),
        enabled,
    }
}

/// Runs a request through the real engine; returns every batch as JSON, as the UI gets it.
fn run_live(spec: &SendSpec, cancel_after: Option<Duration>) -> Vec<Vec<Value>> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(after) = cancel_after {
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(after);
            flag.store(true, Ordering::Relaxed);
        });
    }
    let mut batches = Vec::new();
    run_request(spec, &cancel, &mut |batch| {
        batches.push(
            batch
                .iter()
                .map(|event| serde_json::to_value(event).unwrap())
                .collect(),
        );
        true
    });
    batches
}

fn of_kind(batches: &[Vec<Value>], kind: &str) -> Vec<Value> {
    batches
        .iter()
        .flatten()
        .filter(|event| event["kind"] == kind)
        .cloned()
        .collect()
}

fn raw_text(batches: &[Vec<Value>]) -> String {
    of_kind(batches, "chunk")
        .iter()
        .map(|event| event["text"].as_str().unwrap())
        .collect()
}

/// The single `End` event, which must be the very last event.
fn end(batches: &[Vec<Value>]) -> Value {
    let ends = of_kind(batches, "end");
    assert_eq!(ends.len(), 1, "exactly one end event");
    assert_eq!(batches.last().unwrap().last().unwrap()["kind"], "end");
    ends[0].clone()
}

fn assert_complete(batches: &[Vec<Value>]) {
    let end = end(batches);
    assert_eq!(end["outcome"], "complete", "{end}");
}

#[test]
#[ignore]
fn query_with_exact_headers_and_wire_view() {
    let mut request = spec("QUERY", &format!("{PLAIN}/echo"));
    request.headers = vec![
        header("Content-Type", "application/json", true),
        header("X-Custom-Case", "Kept", true),
        header("x-lower-case", "kept too", true),
        header("X-Disabled", "never sent", false),
    ];
    request.body = Some("{\"top\":1}".into());
    let batches = run_live(&request, None);
    assert_complete(&batches);

    let echo: Value = serde_json::from_str(&raw_text(&batches)).unwrap();
    let names: Vec<&str> = echo["headers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| pair[0].as_str().unwrap())
        .collect();
    println!("wire:\n{}", of_kind(&batches, "sent")[0]["text"]);

    assert_eq!(echo["method"], "QUERY");
    assert_eq!(echo["body"], "{\"top\":1}");
    // Exactly what the user wrote, plus only what the protocol needs.
    assert_eq!(
        names,
        [
            "Host",
            "Content-Type",
            "X-Custom-Case",
            "x-lower-case",
            "Content-Length"
        ]
    );
    // Response header names keep the server's casing.
    let head = &of_kind(&batches, "head")[0];
    assert!(head["headers"].to_string().contains("Accept-Query"));
}

#[test]
#[ignore]
fn get_with_body_is_sent_unchanged() {
    let mut request = spec("GET", &format!("{PLAIN}/echo"));
    request.body = Some("filter".into());
    let batches = run_live(&request, None);
    assert_complete(&batches);

    let echo: Value = serde_json::from_str(&raw_text(&batches)).unwrap();
    assert_eq!(echo["method"], "GET");
    assert_eq!(echo["body"], "filter");
}

#[test]
#[ignore]
fn sse_ndjson_and_json_seq_modes() {
    for (path, kind, mode) in [
        ("sse", "sse", "sse"),
        ("ndjson", "item", "ndjson"),
        ("json-seq", "item", "json-seq"),
    ] {
        let url = format!("{PLAIN}/{path}?count=20&interval=0");
        let batches = run_live(&spec("GET", &url), None);
        assert_complete(&batches);
        assert_eq!(of_kind(&batches, "head")[0]["mode"], mode, "{path}");
        assert_eq!(of_kind(&batches, kind).len(), 20, "{path}");
    }
}

#[test]
#[ignore]
fn ndjson_burst_of_100k_lines() {
    let start = Instant::now();
    let url = format!("{PLAIN}/ndjson?count=100000&interval=0");
    let batches = run_live(&spec("GET", &url), None);
    assert_complete(&batches);
    let items = of_kind(&batches, "item").len();
    println!(
        "100k NDJSON: {items} items in {} batches, {:.0} ms",
        batches.len(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(items, 100_000);
}

#[test]
#[ignore]
fn big_raw_body_is_split_into_capped_batches() {
    let start = Instant::now();
    let batches = run_live(&spec("GET", &format!("{PLAIN}/big?mb=50")), None);
    assert_complete(&batches);

    let total: usize = raw_text(&batches).len();
    let largest = batches
        .iter()
        .map(|batch| {
            batch
                .iter()
                .filter(|event| event["kind"] == "chunk")
                .map(|event| event["text"].as_str().unwrap().len())
                .sum::<usize>()
        })
        .max()
        .unwrap();
    println!(
        "50 MB raw: {} batches, largest {} KB, {:.0} ms",
        batches.len(),
        largest / 1024,
        start.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(total, 50 * 1024 * 1024);
    assert_eq!(end(&batches)["bytes"], 50 * 1024 * 1024);
    // The cap is checked before each write, so a batch can pass it by at most one write.
    assert!(
        largest <= 256 * 1024 + 64 * 1024,
        "largest batch {largest} bytes"
    );
}

#[test]
#[ignore]
fn endless_sse_cancels_quickly() {
    let start = Instant::now();
    let url = format!("{PLAIN}/sse?count=0&interval=100");
    let batches = run_live(&spec("GET", &url), Some(Duration::from_millis(1000)));
    let took = start.elapsed().as_secs_f64() * 1000.0;

    let events = of_kind(&batches, "sse").len();
    println!("endless SSE cancelled after 1000 ms: returned at {took:.0} ms, {events} events");
    assert!(events >= 5, "events should stream before the cancel");
    assert_eq!(end(&batches)["outcome"], "cancelled");
    assert!(
        took < 1100.0,
        "cancel should apply within one poll interval"
    );
}

#[test]
#[ignore]
fn cancel_while_server_is_silent() {
    // interval=5000: the server sends nothing for 5 s, so only the poll loop can notice.
    let start = Instant::now();
    let url = format!("{PLAIN}/sse?count=2&interval=5000");
    let batches = run_live(&spec("GET", &url), Some(Duration::from_millis(300)));
    let took = start.elapsed().as_secs_f64() * 1000.0;

    assert_eq!(end(&batches)["outcome"], "cancelled");
    assert!(took < 400.0, "returned at {took:.0} ms");
}

#[test]
#[ignore]
fn connection_refused_fails_readably() {
    // Port 9 (discard) is closed on a normal machine.
    let batches = run_live(&spec("GET", "http://127.0.0.1:9/"), None);
    let end = end(&batches);
    println!("error: {}", end["error"]);
    assert_eq!(end["outcome"], "failed");
    assert!(end["error"].as_str().unwrap().contains("connect"));
}

#[test]
#[ignore]
fn tls_verification_on_rejects_self_signed() {
    let mut request = spec("GET", &format!("{TLS}/echo"));
    request.verify_tls = true;
    let batches = run_live(&request, None);
    let end = end(&batches);
    println!("error: {}", end["error"]);
    assert_eq!(end["outcome"], "failed");
}

#[test]
#[ignore]
fn http_versions() {
    let cases = [
        ("auto, plain http", PLAIN, HttpVersion::Auto, "HTTP/1.1"),
        ("force 2, h2c", H2C, HttpVersion::Http2, "HTTP/2"),
        ("auto, TLS (ALPN)", TLS, HttpVersion::Auto, "HTTP/2"),
        ("force 1.1, TLS", TLS, HttpVersion::Http1_1, "HTTP/1.1"),
    ];
    for (name, base, version, expected) in cases {
        let mut request = spec("QUERY", &format!("{base}/echo"));
        request.http_version = version;
        request.body = Some("{}".into());
        let batches = run_live(&request, None);
        assert_complete(&batches);

        let head = &of_kind(&batches, "head")[0];
        let echo: Value = serde_json::from_str(&raw_text(&batches)).unwrap();
        println!("{name}: negotiated {}", head["version"]);
        assert_eq!(head["version"], expected, "{name}");
        assert_eq!(echo["method"], "QUERY", "{name}");
    }
}
