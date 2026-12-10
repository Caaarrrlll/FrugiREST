// Local test server for FrugiREST development and the live engine tests: streaming endpoints
// plus an echo endpoint.
// No dependencies. Run: node server.mjs   (PORT env var overrides the default 4010)
//
//   PORT       HTTP/1.1
//   PORT + 1   HTTP/2 cleartext (h2c, prior knowledge)
//   PORT + 2   TLS with ALPN h2 + http/1.1, self-signed certificate in ./certs
//
//   /sse?count=50&interval=200       text/event-stream     (count=0 means endless)
//   /ndjson?count=50&interval=200    application/x-ndjson  (interval=0 means burst)
//   /json-seq?count=50&interval=200  application/json-seq
//   /chunked?count=50&interval=200   text/plain, one line per chunk
//   /big?mb=50                       large text/plain body, sent as fast as possible
//   /echo                            any method (incl. QUERY): returns method, headers, body

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import http2 from "node:http2";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HOST = "127.0.0.1";
const PORT = Number(process.env.PORT ?? 4010);

// -------------------------------------------------------------------------------------------
// Helpers
// -------------------------------------------------------------------------------------------

function intParam(url, name, fallback) {
    const value = Number.parseInt(url.searchParams.get(name) ?? "", 10);
    return Number.isNaN(value) ? fallback : value;
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// Resolves when the socket can take more data, or when the client went away.
function drained(res) {
    return new Promise((resolve) => {
        const done = () => {
            res.off("drain", done);
            res.off("close", done);
            resolve();
        };
        res.on("drain", done);
        res.on("close", done);
    });
}

function payload(n) {
    return { n, ts: Date.now(), message: `event ${n}` };
}

// -------------------------------------------------------------------------------------------
// Endpoints
// -------------------------------------------------------------------------------------------

async function stream(res, contentType, url, format) {
    const count = intParam(url, "count", 50);
    const interval = intParam(url, "interval", 200);

    let closed = false;
    res.on("close", () => {
        closed = true;
    });

    res.writeHead(200, {
        "Content-Type": contentType,
        "Cache-Control": "no-cache",
    });

    for (let n = 1; (count === 0 || n <= count) && !closed; n++) {
        if (!res.write(format(n))) {
            await drained(res);
        }
        if (interval > 0) {
            await sleep(interval);
        }
    }
    res.end();
}

async function big(res, url) {
    const megabytes = intParam(url, "mb", 50);
    const line = "x".repeat(1023) + "\n";
    const chunk = line.repeat(64); // 64 KB

    let closed = false;
    res.on("close", () => {
        closed = true;
    });

    res.writeHead(200, {
        "Content-Type": "text/plain; charset=utf-8",
        "Content-Length": String(megabytes * 16 * chunk.length),
    });

    for (let i = 0; i < megabytes * 16 && !closed; i++) {
        if (!res.write(chunk)) {
            await drained(res);
        }
    }
    res.end();
}

async function echo(req, res, url) {
    const parts = [];
    for await (const part of req) {
        parts.push(part);
    }

    // rawHeaders keeps the casing and order the client actually sent.
    const headers = [];
    for (let i = 0; i < req.rawHeaders.length; i += 2) {
        headers.push([req.rawHeaders[i], req.rawHeaders[i + 1]]);
    }

    const body = JSON.stringify(
        {
            method: req.method,
            path: url.pathname,
            query: Object.fromEntries(url.searchParams),
            httpVersion: req.httpVersion,
            headers,
            body: Buffer.concat(parts).toString("utf8"),
        },
        null,
        2,
    );

    res.writeHead(200, {
        "Content-Type": "application/json",
        "Accept-Query": "application/json",
    });
    res.end(body);
}

// -------------------------------------------------------------------------------------------
// Server
// -------------------------------------------------------------------------------------------

function handle(req, res) {
    const url = new URL(req.url, `http://${HOST}:${PORT}`);
    console.log(`${new Date().toISOString()} HTTP/${req.httpVersion} ${req.method} ${req.url}`);

    switch (url.pathname) {
        case "/sse":
            return stream(res, "text/event-stream", url, (n) => {
                return `id: ${n}\nevent: tick\ndata: ${JSON.stringify(payload(n))}\n\n`;
            });
        case "/ndjson":
            return stream(res, "application/x-ndjson", url, (n) => {
                return JSON.stringify(payload(n)) + "\n";
            });
        case "/json-seq":
            return stream(res, "application/json-seq", url, (n) => {
                return "\x1e" + JSON.stringify(payload(n)) + "\n";
            });
        case "/chunked":
            return stream(res, "text/plain; charset=utf-8", url, (n) => {
                return `line ${n} at ${new Date().toISOString()}\n`;
            });
        case "/big":
            return big(res, url);
        case "/echo":
            return echo(req, res, url);
        default:
            res.writeHead(404, { "Content-Type": "text/plain" });
            res.end("Endpoints: /sse /ndjson /json-seq /chunked /big /echo\n");
    }
}

// Self-signed certificate for the TLS port, created on first start with openssl (Git for Windows
// has it). Generated locally and git-ignored, never committed.
function loadCertificate() {
    const dir = path.join(path.dirname(fileURLToPath(import.meta.url)), "certs");
    const key = path.join(dir, "key.pem");
    const cert = path.join(dir, "cert.pem");

    if (!fs.existsSync(key)) {
        fs.mkdirSync(dir, { recursive: true });
        const result = spawnSync("openssl", [
            "req", "-x509",
            "-newkey", "rsa:2048",
            "-nodes",
            "-keyout", key,
            "-out", cert,
            "-days", "3650",
            "-subj", "/CN=127.0.0.1",
            "-addext", "subjectAltName=IP:127.0.0.1,DNS:localhost",
        ]);
        if (result.status !== 0) {
            return null;
        }
    }
    return { key: fs.readFileSync(key), cert: fs.readFileSync(cert) };
}

// Same handlers on three ports: HTTP/1.1, HTTP/2 cleartext (h2c, prior knowledge only), and TLS
// offering both HTTP/2 and HTTP/1.1 through ALPN.
http.createServer(handle).listen(PORT, HOST, () => {
    console.log(`HTTP/1.1        http://${HOST}:${PORT}`);
});

http2.createServer(handle).listen(PORT + 1, HOST, () => {
    console.log(`HTTP/2 (h2c)    http://${HOST}:${PORT + 1}`);
});

const certificate = loadCertificate();
if (certificate) {
    http2.createSecureServer({ ...certificate, allowHTTP1: true }, handle).listen(PORT + 2, HOST, () => {
        console.log(`TLS, h2 + 1.1   https://${HOST}:${PORT + 2}  (self-signed)`);
    });
} else {
    console.log("openssl not found: TLS port disabled");
}
