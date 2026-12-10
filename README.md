# FrugiREST

A lightweight, local-first desktop API client for REST (including the HTTP `QUERY` method and
streaming responses), with SOAP and OData planned. No account, no cloud sync, no telemetry.

Early development: see [ROADMAP.md](ROADMAP.md) for the plan.

## Stack

Tauri 2 (Rust) with libcurl as the HTTP engine, and an Angular frontend.

## Development

Needs Node.js 24+, Rust (stable) and the Tauri CLI (`cargo install tauri-cli`).

```powershell
npm install
cargo tauri dev      # run the app with hot reload
cargo tauri build    # release exe plus MSI and NSIS installers
```

Checks (the same ones CI runs):

```powershell
npm run build
npx ng test --watch=false
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Live engine tests need the local test server (streaming endpoints, echo, HTTP/2 and TLS ports;
see [test-server/README.md](test-server/README.md)). Start it in one terminal, run the tests in
another:

```powershell
npm run test-server
```

```powershell
cd src-tauri
cargo test --test http_live -- --ignored --test-threads 1
```

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). Contributions: see [CONTRIBUTING.md](CONTRIBUTING.md).
