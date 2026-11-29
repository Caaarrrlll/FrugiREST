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

Not yet covered: cold start after a reboot, a 1-hour stream memory run, and a human judging
the feel of typing and scrolling during bursts.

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

Still to confirm before Phase 1: libcurl streaming + cancel through a Tauri `Channel`, the
`http2` feature build, and building on macOS and Linux.
