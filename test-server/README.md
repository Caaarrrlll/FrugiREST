# Test server

A small local HTTP server for developing FrugiREST and running its live engine tests. It
has streaming endpoints (SSE, NDJSON, JSON text sequences, chunked text), a large body and an
echo endpoint. No dependencies: only Node.js.

## Start

From the repository root:

```powershell
npm run test-server
```

or directly with `node test-server/server.mjs`. Set the `PORT` environment variable to use a
different base port (default `4010`).

## Ports

All ports listen on `127.0.0.1` only.

| Port | Protocol |
|---|---|
| `PORT` (4010) | HTTP/1.1 |
| `PORT + 1` (4011) | HTTP/2 cleartext (h2c, prior knowledge only) |
| `PORT + 2` (4012) | TLS with HTTP/2 and HTTP/1.1 (ALPN), self-signed certificate |

The TLS port needs `openssl` on the `PATH` (Git for Windows includes it). On first start the
server creates a self-signed certificate for `127.0.0.1` and `localhost` in
`test-server/certs/`. That folder is git-ignored; delete it to make a new certificate. Without
`openssl` the TLS port is skipped. In FrugiREST, untick "Verify TLS certificates" in a
request's Options to call it.

## Endpoints

The same on every port.

| Path | Response |
|---|---|
| `/sse?count=50&interval=200` | `text/event-stream`, one `tick` event every `interval` ms. `count=0` streams forever. |
| `/ndjson?count=50&interval=200` | `application/x-ndjson`, one JSON object per line. `interval=0` sends them all at once. |
| `/json-seq?count=50&interval=200` | `application/json-seq` (RFC 7464) records. |
| `/chunked?count=50&interval=200` | `text/plain`, one line per chunk. |
| `/big?mb=50` | A large `text/plain` body, sent as fast as possible. |
| `/echo` | Any method, including `QUERY`: returns the method, path, query, HTTP version, headers (names exactly as received, in order) and body as JSON. |

## Live engine tests

With the server running, from the repository root:

```powershell
cd src-tauri
cargo test --test http_live -- --ignored --test-threads 1
```

CI starts the server and runs the same tests on every push.
