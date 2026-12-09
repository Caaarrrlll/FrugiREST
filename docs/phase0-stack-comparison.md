# Phase 0: stack comparison (Tauri 2 vs Wails v3)

Results of the Phase 0 prototypes (see [ROADMAP.md](../ROADMAP.md)). The prototype code itself
is throwaway and not kept in this repository; this page records what was built, how it was
tested and what was learned.

Date: 2026-11-29. Machine: Windows 11, WebView2 158.

## What was built

The same small app twice, with one shared plain HTML/JS UI (no frontend framework, so the
comparison measures the stack, not a framework):

| | Tauri | Wails |
|---|---|---|
| Versions | Tauri 2.11, Rust 1.98.1, reqwest 0.13.5 | Wails 3.1.0, Go 1.27.4, `net/http` |
| Backend to UI streaming | `tauri::ipc::Channel` | GoStream (`app.HandleStream` + `JSONStream`) |
| Backend calls | `invoke` commands | `Call.ByName` on a bound service |

Features in both:

- Any HTTP method, including `QUERY` and free-text custom methods, with headers and a body.
- Streamed responses parsed in the backend and rendered as they arrive: Server-Sent Events,
  NDJSON / JSON Lines, JSON text sequences (RFC 7464) and raw text. Mode auto-detected from
  `Content-Type`, with a manual override.
- Events batched for up to 8 ms after the first chunk before crossing to the UI.
- Cancel an in-flight request or stream.
- Environments with `{{var}}` substitution (switch, new, duplicate, rename, delete, unresolved
  variables flagged), saved to `%LOCALAPPDATA%` with an atomic write and sorted keys.
- UI keeps the last 1000 rows / 1 MB of raw text, so long streams don't grow memory.

## How it was tested

- **Parser unit tests** in each backend: SSE events split across chunks (comments, CRLF,
  multi-line data, last-event id), NDJSON with split and blank lines, JSON-seq record
  separators, raw text with a UTF-8 character split across chunks, mode detection.
- **Live backend tests** against a local Node test server (SSE, NDJSON, JSON-seq, chunked text,
  50 MB body, and an echo endpoint that reports the method, body and raw request headers with
  their original casing): `QUERY` round trip, header casing, 100k-line NDJSON burst throughput.
- **UI benchmark:** a Node script started each release build with WebView2's DevTools port
  enabled and drove the real UI: picked each example, clicked Send/Cancel, read the stats line,
  and counted animation frames during the run to catch UI stalls (frames over 50 ms).
- **Packaging:** release build plus installers, sizes measured; process memory sampled after
  start.

## Results

| Measure | Tauri | Wails | Target |
|---|---|---|---|
| NSIS installer | 3.1 MB | 6.3 MB (embeds the 1.7 MB WebView2 bootstrapper; Tauri downloads it at install time) | < 20 MB |
| MSI installer | 4.4 MB | not built (Wails offers MSIX instead) | |
| Portable exe | 11.6 MB | 11.4 MB | |
| Process start to UI ready (warm) | 344 ms | 286 ms | < 1 s |
| Backend process memory, private | ~5.5 MB | ~51 MB (Go runtime) | secondary |
| WebView2 processes, private | ~183-193 MB (6 processes) | ~172-179 MB (6 processes) | secondary |
| `QUERY` with body | works | works | must work |
| SSE, 50 events: first item on screen | 21 ms | 27 ms | < 50 ms |
| SSE, 50 events: server-to-screen avg / max | 25 / 32 ms | 19 / 28 ms | |
| NDJSON burst, 100k lines: done / wall | 164 / 436 ms | 175 / 463 ms | |
| NDJSON burst: worst frame gap | 34 ms (0 frames > 50 ms) | 17 ms (0 frames > 50 ms) | no visible lag |
| Raw 50 MB body: done / wall | 160 / 532 ms | 590 / 941 ms | |
| Raw 50 MB body: worst frame gap | 67 ms (1 frame > 50 ms) | 83 ms (2 frames > 50 ms) | |
| Endless SSE for 30 s, then cancel | JS heap back to baseline | JS heap back to baseline | no growth |
| IPC messages for 100k lines (with 8 ms batching) | 52 | 49 | |
| Header name casing sent | **lowercased** | kept as typed | spec-faithful |
| Headers added by the client library | `accept: */*` | `User-Agent: Go-http-client/1.1`, `Accept-Encoding: gzip` | visible or removable |

**Summary:** on every UI measure the two are within a few milliseconds of each other and both
meet the snappiness targets. The real differences are header casing (Go keeps it, reqwest
doesn't), backend memory (Rust far lower), large raw bodies (Rust ~3.5x faster here) and
packaging (Tauri builds MSI + NSIS in one command).

Not yet covered: cold start after a reboot.

### Hand check (2026-12-09, Tauri libcurl build, release exe)

All passed. Done by hand on the release exe against the Node test server.

| Check | Result |
|---|---|
| SSE, 50 events (200 ms apart) | Steady rows; first item on screen 32 ms after send; server-to-screen avg 17 / max 30 ms; clicking a row pretty-prints it |
| NDJSON burst, 100k lines | No hitching while scrolling or typing in the URL box |
| Raw 50 MB body | Done in 155 ms, no noticeable stutter |
| Endless SSE, then cancel | Rows stop at once, stats say cancelled |
| Typing in a ~1 MB body (plain textarea) | Responsive. Redo with CodeMirror in Phase 1 |
| Environments: switch, new, duplicate, rename, delete, restart | Fast, and everything kept after restart |
| Sent request view | Header names exactly as typed; `QUERY` and a body on `GET` sent unchanged |
| HTTP version | TLS: auto gives HTTP/2, forced HTTP/1.1 gives HTTP/1.1 |
| Server down | Readable error at once, no hang |
| Process start to UI ready (warm) | 313-351 ms |

**1-hour memory run** (endless SSE at 10 events/s, about 36,000 events; private memory sampled
every 5 min):

| Minutes | App (MB) | WebView2, 6 processes (MB) |
|---|---|---|
| 0 (idle, before send) | 5.8 | 167.6 |
| 5 | 5.6 | 205.9 |
| 30 | 5.9 | 208.6 |
| 45 | 6.9 | 210.2 |
| 60 | 6.9 | 209.8 |

Flat: WebView2 rises once as the 1000-row buffer fills, then holds at 209-210 MB for the last
20 minutes. No steady growth.

UX points found, added to the Phase 1 plan in ROADMAP.md: text selection must stay inside the
pane it starts in, and an expanded stream row should show its payload in a code block with a
copy button, below the row info.

## Findings

1. **`QUERY` and custom methods** work in reqwest (`Method::from_bytes`) and Go
   (`http.NewRequest` accepts any token), body included.
2. **Header name casing.** reqwest/hyper always lowercases names (`X-Custom-Case` arrives as
   `x-custom-case`). Lowercase is legal in HTTP, but it conflicts with the "spec-faithful, show
   what was sent" principle, and some legacy servers care.
   - hyper's `preserve_header_case` does not help: it only replays casing it received, via a
     private extension, so a client can't set casing on a new request.
   - reqwest's `http1_title_case_headers` title-cases everything: not exact either.
   - **libcurl keeps names exactly as given.** Verified with the `curl` crate 0.4.51 (bundled
     libcurl 8.22, built from source with MSVC, no extra setup): `X-Custom-Case` and
     `x-lower-case` arrived unchanged, `QUERY` with a body worked, and curl's own default
     headers can be removed (`Accept:` with no value).
   - Go keeps request casing when names are assigned directly to the `Header` map (not via
     `Header.Add`, which canonicalises), but canonicalises *response* header names.
   - HTTP/2 and HTTP/3 always send lowercase names; that's the protocol, in every stack.
3. **Default headers.** Every client library adds some. Go also requests gzip and
   decompresses transparently, which hides the real body size and encoding. Whatever we use,
   added headers must show in the sent-request view and be removable.
4. **IPC batching matters.** One message per network chunk meant ~100k messages for 100k NDJSON
   lines. Gathering events for up to 8 ms after the first chunk cut that to ~50, with at most
   8 ms added latency.
5. **Streaming plumbing** is good in both. Wails' GoStream cancels the Go context when the UI
   closes the stream, which makes cancellation natural. Tauri's `Channel` is typed and
   ordered; cancellation was done by aborting the request task.
6. **Tooling.** `cargo tauri build` produced MSI and NSIS installers in one step. The Wails v3
   scaffold assumes an npm/Vite frontend; without one it was simpler to call
   `wails3 generate syso`, `go build` and `makensis` directly. Wails ignores
   `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, so DevTools access needed an app option.
7. **TLS builds cleanly** in both on Windows (reqwest 0.13 uses rustls + aws-lc-rs; Go's TLS is
   pure Go).
8. **WebView2 dominates memory** in both (~6 helper processes). That is the cost of any webview
   stack.

## Follow-up: Tauri prototype on libcurl

After the comparison, the Tauri prototype's HTTP engine was switched from reqwest to libcurl
(`curl` crate 0.4.51, bundled libcurl 8.22 with the `http2` feature, nghttp2 1.68) to confirm
the decision below. Design: one thread per request running curl's multi interface; the loop
reads, batches events (8 ms window, flushed immediately for the response head) and checks a
cancel flag every 50 ms at most. Body bytes arrive through the write callback into the
unchanged stream parser.

| Check | Result |
|---|---|
| Wire output for a `QUERY` with 3 custom headers | Exactly the typed names (`X-Custom-Case`, `x-lower-case`), plus only `Host` and `Content-Length`. curl's defaults (`Accept`, `Expect`, form `Content-Type`) are suppressed unless the user sets them |
| Sent-request view | libcurl's debug callback gives the request head byte for byte; shown in the UI |
| Response header names | Kept exactly as the server sent them (reqwest and Go both normalise them) |
| Reason phrase | The server's own text from the status line |
| Cancel during an active stream | Applied ~3 ms after the cancel flag |
| Cancel while the server is silent | Applied ~9 ms after the flag (bounded by the 50 ms poll) |
| HTTP version: auto, plain `http://` | HTTP/1.1 |
| HTTP version: forced 2 on plain `http://` | HTTP/2 via h2c prior knowledge |
| HTTP version: auto, `https://` | HTTP/2 via ALPN |
| HTTP version: forced 1.1, `https://` | HTTP/1.1 |
| 100k NDJSON lines, backend incl. IPC encoding | 258 ms, 48 messages (reqwest: 351 ms, 52) |
| 50 MB raw body, backend | 156 ms, 12 messages |
| Release exe / MSI / NSIS | 8.9 / 3.2 / 2.2 MB (reqwest build: 11.6 / 4.4 / 3.1 MB; rustls + aws-lc are gone, TLS is Windows Schannel) |
| Exe dependencies | Windows system DLLs only; libcurl, nghttp2 and the WebView2 loader are linked in |

UI benchmark on the libcurl build: start to UI ready 357 ms; SSE first item on screen 19 ms,
server-to-screen avg 25 / max 34 ms; 100k NDJSON burst worst frame 34 ms (0 frames > 50 ms);
30 s endless stream flat, JS heap back to baseline after cancel.

One regression to tune in Phase 1: on the 50 MB raw body the bigger batches (raw chunks are
merged per batch) gave 5 frames over 50 ms, against 1 with reqwest. The UI only keeps the last
1 MB of raw text anyway, so the backend should cap a batch's raw text (for example 256 KB) or
forward only the tail and save the full body to disk.

HTTP/2 note: with HTTP/2 the server sees lowercase header names. That is required by the
protocol (RFC 9113), not a library choice; the UI should say so when HTTP/2 is negotiated.

## Decision

Chosen: **Tauri 2, with libcurl (the `curl` crate) as the HTTP engine** instead of reqwest:

- Keeps the Rust advantages measured here: low backend memory, fast large bodies, one-step
  MSI + NSIS packaging.
- Fixes the only real Tauri weakness: exact header casing, plus removable default headers.
- libcurl also brings things a REST/SOAP/OData client needs later: its debug callback exposes
  the exact bytes sent and received (the "sent request" view), mature proxy, NTLM/Negotiate,
  client-certificate and HTTP/2 support, and HTTP/3 in builds that enable it.
- Costs are build-time only: a C dependency (built from source, needs a C compiler on each
  build machine), and its API is blocking, so each request runs on its own thread (or curl's
  multi interface). Streams arrive through the write callback, which maps directly onto the
  existing parser; cancel by returning an error from the progress callback.
- **No end-user cost.** libcurl is compiled and linked into the exe. The test binary imports no
  `libcurl.dll`, only DLLs Windows always has (`ws2_32`, `crypt32`, `secur32`, `bcrypt`, the
  Universal CRT), and TLS uses Windows' built-in Schannel, so there's no OpenSSL to ship. The
  installer and the portable build are the same single exe; WebView2 stays the only runtime
  requirement. macOS has a system libcurl; on Linux the `.deb` declares libcurl as a dependency,
  or the `static-curl` feature bundles it (e.g. for AppImage).

Confirmed in the follow-up above: libcurl streaming and cancel through a Tauri `Channel`, and
the `http2` build. **Parked:** macOS and Linux builds, to revisit once the app is in good shape
or when a Mac is available.
