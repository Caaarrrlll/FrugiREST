# CLAUDE.md

Guidance for Claude Code when working in this folder.

## Status

- **Phase:** Phase 1 (MVP) started: Tauri 2 + Angular scaffold at the repo root (`src/`
  Angular, `src-tauri/` Rust), CI in `.github/workflows/ci.yml`. Phase 0 done (only a
  cold-start check after a reboot is still to do). Throwaway prototypes live
  in `spikes/` (Tauri 2 spike, Node test server, UI benchmark; the Wails spike was deleted). `spikes/` is
  **local only and git-ignored**: the repo is for the production app. Results that matter go
  in [docs/phase0-stack-comparison.md](docs/phase0-stack-comparison.md).
- **Name:** **FrugiREST**. (The spikes in `spikes/` still use the old working title
  `rest-client`.)
- **Git:** https://github.com/Caaarrrlll/FrugiREST (branch `main`). Commit and push only when
  asked.
- **Look:** Bruno and Insomnia are the visual reference, preferred over Postman.
- **Plan:** see [ROADMAP.md](ROADMAP.md). Update it when decisions are made or scope changes.

## What we are building

A lightweight desktop API client in the spirit of Postman / Insomnia / Bruno:

- Primary focus: **REST** over HTTP/1.1 and HTTP/2, following the HTTP semantics spec
  (RFC 9110) closely, including methods with bodies and custom methods.
- Must support the **HTTP QUERY method** (IETF draft `draft-ietf-httpbis-safe-method-w-body`):
  safe and idempotent, carries a request body. Treat it as a first-class method, not a custom one.
- **Streaming responses** are a base requirement: progressive rendering of chunked bodies,
  Server-Sent Events, NDJSON / JSON Lines and JSON text sequences (systems that stream instead
  of returning batches, as consumed by Angular frontends).
- Secondary protocols: **SOAP** (1.1 and 1.2, WSDL import) and **OData** (Open Data Protocol,
  v4 first, v2/v3 read support later).
- **Multiple API spaces** (workspaces), each with its own collections, environments and settings.
  Setting up environments and collections must be quick and easy; this is the main UX goal.
- **Multiple environments** per space, with variable resolution. Shared files hold environment
  keys only. Values live in `<app folder>/environments.json` (default `%LOCALAPPDATA%\FrugiREST\`
  or the OS equivalent, configurable in settings); secrets in a separate store. Neither is ever exported or synced.
- **Import diff:** importing a space over an existing one shows what changed before applying.
  Later, optional git-based sync of spaces using the same diff view.
- **Import** of OpenAPI 3.x and Swagger 2.0 specs (file or URL), JSON and YAML.
- Later: **workflows** (request chaining, inspired by Postman Flows) and **mock APIs** served on
  `localhost:<port>` from YAML definitions so frontends can be built against them.
- Distribution as both **installers** and a **standalone / portable** build.

Bare minimum first. Features are added in phases; see the roadmap.

## Principles

- **Snappy first:** the UI must never feel slow. Fast start, no lag on typing or switching,
  heavy work off the UI thread. Low RAM is nice but secondary. Measure it; don't assume it.
- **Stack (decided):** Tauri 2 (Rust) with libcurl (`curl` crate) as the HTTP engine, so header names are
  sent exactly as typed. Wails v3 evaluated as the alternative; Electron and Odin ruled out.
- **Frontend (decided):** Angular (signals, zoneless) with CodeMirror 6 as the code editor.
  Render hot paths (stream rows, big bodies) with virtualised lists or plain DOM code.
- **Storage:** JSON for app-managed files (faster parsing than YAML). YAML only for files users
  write or import (mock definitions, OpenAPI).
- **Licence (decided):** GPL-3.0-or-later (`LICENSE`). Use SPDX `GPL-3.0-or-later` in manifests.
  Every dependency must have a compatible licence.
- **KISS:** plain functions and data, concrete types. No plugin systems, abstraction layers or
  config for fixed values until a second real implementation exists.
- **Local-first:** no account, no cloud sync, no telemetry. Everything works offline.
- **Plain-file storage:** spaces, collections and environments are human-readable files that diff
  well and can be kept in git by the user. Secrets live in a separate, non-shared store.
- **Spec-faithful:** don't silently rewrite user requests (header casing, method names, body on
  GET/QUERY/DELETE). Show what was actually sent on the wire.
- **Security:** treat imported specs and responses as untrusted. Never execute content from them.
  TLS verification on by default; disabling it is an explicit per-request or per-env choice.

## Conventions (until a stack is chosen)

- Docs in Markdown, British English ("licence" noun, "license" verb; official names keep
  their spelling, e.g. "GNU General Public License"). Keep `ROADMAP.md` the single source of
  planning truth.
- Never write details of the owner's own servers, domains, IPs or network into this project.
  Use placeholders such as `<server-ip>`, `<domain>`, `example.org`.
- Scripts and Dockerfiles we author: pretty-printed, one command per line, LF for `.sh`,
  CRLF for `.bat` / `.ps1`.

## Open decisions

Tracked in the "Decisions" section of [ROADMAP.md](ROADMAP.md). None open.
Deferred: scripting (not before Phase 6). Parked: code signing (until CI build pipelines). Contributions: GPL-3.0-or-later with DCO
sign-off, no CLA ([CONTRIBUTING.md](CONTRIBUTING.md)).
