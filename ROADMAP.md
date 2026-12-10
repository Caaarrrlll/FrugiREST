# FrugiREST roadmap

Repository: https://github.com/Caaarrrlll/FrugiREST (branch `main`).

This is a plan of potential steps, not a commitment. Each phase should ship something usable
before the next one starts. Order inside a phase is a suggestion.

| Phase | Theme |
|---|---|
| 0 | Investigation and decisions |
| 1 | MVP: REST core, streaming, environments and collections |
| 2 | Import and export |
| 3 | Productivity and workflows |
| 4 | Mock APIs |
| 5 | SOAP and OData |
| 6 | Later / maybe |

---

## Phase 0: Investigation and decisions

Goal: pick a stack with evidence, not taste, and settle the remaining open decisions.

1. **Survey existing tools** (Postman, Insomnia, Bruno, Hoppscotch, HTTPie desktop, SoapUI).
   Known so far:
   - Users like how easy it is to set up **environments and collections** in Postman and
     Insomnia (mostly in the paid tiers). This is a core UX target for Phase 1.
   - **Postman Flows** (visual workflows chaining requests) is liked. Check whether Insomnia or
     Bruno have an equivalent; as far as we know they offer collection runners and request
     chaining but no visual flow builder.
   - Common complaints: forced accounts, cloud sync, bloat, telemetry.
   - Visual look: the owner prefers the look of **Bruno and Insomnia** over Postman. Use them as
     the reference for UI design (see [Visual design](#visual-design)).
2. **Spike the UI/runtime stack.** Build the same tiny app in both candidates: send a request,
   render a streamed response (SSE + NDJSON), switch environments. Compare UI responsiveness,
   cold start, installer size, build effort and how well streaming reaches the UI.

   | Stack | Notes |
   |---|---|
   | **Tauri 2** (Rust core + system webview) | **Chosen.** Small binaries, MSI/NSIS/DMG/deb/AppImage bundlers built in, portable exe possible. HTTP via libcurl (`curl` crate): custom methods like QUERY, streamed bodies, exact header casing. Events/channels to push stream chunks to the UI. Webview differs per OS. |
   | **Wails** (Go + system webview) | Worth investigating. Similar size profile, Go `net/http` is solid and streams easily, simpler language, smaller ecosystem. |
   | Electron | **Ruled out.** Heavy, slower start; conflicts with the snappiness goal. |
   | Odin | **Ruled out.** Fast and small, but no HTTP/TLS in its standard library, no app framework (an immediate-mode UI means building text editing, IME and accessibility ourselves), no YAML/OpenAPI/WSDL libraries, pre-1.0, niche contributor pool. |
   | Avalonia (.NET) | Fallback only if both webview stacks fail the spike. |

3. **Confirm the HTTP engine** can:
   - send arbitrary methods (QUERY, PROPFIND, custom) with a body;
   - read the response body incrementally and forward chunks to the UI without buffering it all;
   - cancel an in-flight request or stream cleanly;
   - do HTTP/1.1 + HTTP/2, proxies, client certs and custom CA bundles.
4. **Pick a licence** from the open source / copyleft candidates (see [Decisions](#decisions)).
   Check that all dependencies are compatible with it.
5. **Pick a name.** Check for trademark clashes and free domain / package names.

Exit: decisions recorded in this file, stack spike kept for reference.

**Progress** (details and numbers in [docs/phase0-stack-comparison.md](docs/phase0-stack-comparison.md)):

- [x] Tauri 2 spike built: QUERY/custom methods, streaming (SSE, NDJSON, JSON-seq, raw),
  cancel, environments saved to local app data. Installers 3-4 MB.
- [x] Wails v3.1 spike built with the same UI and features. Installer 6.3 MB (incl. WebView2
  bootstrapper).
- [x] Automated UI benchmark of both: both meet the snappiness targets and are within a few ms
  of each other.
- [x] Hand check of feel (typing, scrolling during bursts) and a 1 h stream memory run: all
  passed, memory flat over 1 h (2026-12-09).
- [ ] Cold start after a reboot (target < 1 s; warm start is ~310-350 ms). Deferred: does not
  block Phase 1; test the spike when convenient, and the real app once it starts.

**Phase 0 done** (2026-12-09), apart from the deferred cold-start check.
- [x] Header casing: libcurl (`curl` crate) keeps names exactly as typed in Rust (verified).
- [x] Stack chosen: **Tauri 2 (Rust) + libcurl**. No end-user drawback: libcurl is linked into
  the exe (no extra DLL or runtime), for both the installer and the portable build.
- [x] libcurl streaming + cancel through a Tauri `Channel`, and the `http2` build (h2c and TLS/ALPN):
  confirmed, see the follow-up section of the comparison doc.
- [ ] **Parked:** macOS and Linux builds. Revisit once the app is in good shape, or when a Mac is
  available.
- [x] Name: FrugiREST.
- [x] Tool survey: [docs/tool-survey.md](docs/tool-survey.md). No free/local tool has a visual
  workflow canvas; Insomnia-style response references are the model for no-code chaining.
- [x] Licence review: [docs/licence-review.md](docs/licence-review.md). All dependencies are compatible
  with both GPL-3.0-or-later and MPL-2.0.
- [x] Licence: **GPL-3.0-or-later** (same as the owner's other projects). `LICENSE` added.

---

## Phase 1: MVP (REST core)

Goal: a fast, usable REST client for daily work, including streaming APIs.

**Progress:**

- [x] App scaffold: Tauri 2 + Angular, CI on Windows.
- [x] File formats for spaces and local values: [docs/file-formats.md](docs/file-formats.md).
- [x] HTTP engine (libcurl): any method with a body, exact headers, wire view, HTTP/1.1, h2c
  and HTTP/2 over TLS, streaming (SSE, NDJSON, JSON-seq, raw), cancel, 8 ms batching with a
  256 KB cap per batch (the transfer pauses until a full batch is sent). Live tests in CI.
- [x] UI layout: top bar, sidebar, request and response panes side by side with a draggable
  divider (dark theme; environment switcher is a placeholder until environments exist).
- [x] Single request and response in the real UI: method (free text with suggestions), URL,
  headers table, raw JSON/XML/text body in CodeMirror, HTTP version / stream mode / TLS
  options, Send/Cancel (Ctrl+Enter). Response: status bar with live counters, raw body
  streamed into CodeMirror (last 4 MB kept), pretty JSON, SSE/NDJSON rows (last 1000 kept)
  that open into highlighted JSON with a copy button, headers, sent request.
- [ ] Rest of the request/response features: params table, form/multipart/file bodies, auth,
  pretty XML/HTML, hex view, save body to file, tee stream to file, SSE auto-reconnect.
- [x] Spaces and collections on disk: space picker in the top bar (create, rename, delete,
  last space remembered in `settings.json`), collection tree in the sidebar (controllers,
  folders and requests: add, rename, duplicate, delete to the Recycle Bin, drag to reorder or
  move), edits save automatically. Inherited folder and controller headers are sent. Files
  that fail to load are listed and left untouched. `FRUGIREST_DATA_DIR` points the app at
  another data folder for tests and development.
- [ ] Environments and `{{variables}}`.
- [ ] Secrets store and first-run setup.
- [ ] Settings and packaging.

### Requests

- Methods: GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS, **QUERY**, plus free-text custom
  method.
- URL with path and query params table (kept in sync with the URL bar).
- Headers table with enable/disable per row.
- Body: none, raw (JSON, XML, text), `x-www-form-urlencoded`, `multipart/form-data`, binary
  file.
- Body allowed on any method; warn (do not block) when semantics say it's unusual.
- Auth: none, Basic, Bearer token, API key (header or query).
- Cancel button for any in-flight request.
- HTTP version per request: **auto** (HTTP/2 via ALPN over TLS, else HTTP/1.1), **force
  HTTP/1.1**, or **force HTTP/2** (including h2c / prior knowledge for plain-HTTP servers).
  The negotiated version is shown with the response. HTTP/3 comes later (Phase 6).

### Responses

- Status, timings (time to first byte and total), size, headers, cookies.
- Body: pretty (JSON/XML/HTML), raw, hex, save to file.
- "Sent request" view showing what actually went on the wire.
- Text selection stays inside the pane it starts in. Dragging or `Ctrl+A` in the response
  body never selects labels, stats or other panes. App chrome (toolbars, labels, stats line)
  is not selectable; only content (bodies, headers, values) is. Found in the Phase 0 hand
  check.

### Streaming responses (base requirement)

Some of our systems return **streams instead of batched results**, as consumed by Angular
frontends (e.g. `HttpClient` with `withFetch()` and progress events, or SSE). The client must
handle these natively:

- Render the body **progressively** as bytes arrive, for any response (chunked
  transfer-encoding or a long-lived body). Never wait for the end before showing data.
- **Server-Sent Events** (`text/event-stream`): parse `event`, `data`, `id`, `retry`; show each
  event as a row with its timestamp; optional auto-reconnect with `Last-Event-ID`.
- **NDJSON / JSON Lines** (`application/x-ndjson`, `application/jsonl`): one row per JSON
  object, each expandable and pretty-printed.
- **JSON text sequences** (`application/json-seq`, RFC 7464): same row view.
- Expanded stream row: the row info (number, time, event name, id) stays on its own line, and
  the pretty-printed payload goes below it in a code block with syntax highlighting and a copy
  button (copies the payload only). Found in the Phase 0 hand check.
- Raw/plain stream view for anything else (text or hex).
- Stop/pause the stream, clear the view, keep or drop history; live counters (events, bytes,
  elapsed time).
- Bounded memory: keep the last N events or MB in the UI, option to tee the full stream to a
  file.
- Auto-detect the stream type from `Content-Type`, with a manual override.

### API spaces, collections and environments

Ease of setup is the main UX goal here; it's what people like most in Postman and Insomnia.

- **API spaces (workspaces):** create, rename, delete, switch. Each space is a folder on disk.
- **Collections:** folders and requests inside a space; drag to reorder; duplicate a request
  or folder in one action. Folder-level headers and auth inherited by children.
- **Environments:**
  - multiple per space, plus space-level globals;
  - quick switcher always visible (dropdown + keyboard shortcut);
  - create from scratch, duplicate an existing one, or "extract to variable" from a selected
    value in a request;
  - side-by-side grid editor (variables as rows, environments as columns) to compare and edit
    all environments at once;
  - `{{variable}}` syntax in URL, headers, body and auth, with autocomplete and resolved value
    on hover; unresolved variables highlighted.
- **Secrets:** variables marked secret are stored outside the space folder, so spaces can be
  shared safely. The user picks the store in settings:
  - **OS keychain** (default for installed builds): Windows Credential Manager, macOS Keychain,
    Linux Secret Service, via the `keyring` crate. No password to remember; tied to the user's
    OS account and machine.
  - **Local encrypted file** (default for the portable build): in the app folder, encrypted with
    a key derived from a master password (Argon2id + an AEAD such as XChaCha20-Poly1305), so
    secrets travel with a portable install. Unlocked once per session.
  - Switching stores moves the existing secrets across.
  - The choice is made in the [first-run setup](#first-run-setup) and can be changed in settings.
- **History:** last N requests per space, local only.

### App

- Basic settings page: app folder location (see [App folder](#app-folder-local-per-user)),
  timeout, follow redirects, TLS verify, proxy (system / manual / none).
- Packaging: Windows installer + portable exe first, then macOS and Linux.

### First-run setup

Shown once, on the first start of both the installed and the portable build, to gather the
choices that should not be guessed. Every answer has a sensible default (one click: "Use
defaults") and can be changed later in settings. Only questions that apply are asked.

- **Secrets store:** OS keychain or local encrypted file. Pre-selected: keychain for the
  installed build, encrypted file for the portable build. Choosing the encrypted file asks for
  a master password here.
- **Spaces folder:** where new spaces (collections and environments) are created. Default
  `<user Documents>/FrugiREST/spaces/`; portable build: a `spaces` folder next to the exe.
- Later, when the features exist: offer to import from Postman / Insomnia / an OpenAPI file
  (Phase 2).

Why in the app and not in the installer: the installer usually runs elevated for a per-machine
install, while these settings are per user, so answers there would land in the wrong profile
and other users on the machine would never be asked. A master password must be set and checked
in the app anyway, silent installs (winget, IT deployment) skip installer pages, and macOS DMG
and Linux AppImage have none. One in-app setup covers every build.

Exit: the author can replace their current client for REST and streaming work.

---

## Phase 2: Import and export

- **OpenAPI 3.0 / 3.1 and Swagger 2.0 import** from file or URL, JSON or YAML.
  - Generate a collection: one folder per tag, one request per operation.
  - Fill path/query/header params, example bodies (from `example` / `examples` or generated
    from schema), auth from `securitySchemes`.
  - Create an environment from `servers` (with server variables).
  - Resolve `$ref`, including external refs; guard against cycles and huge specs.
  - Re-import / sync: show a diff of added, changed and removed operations; never overwrite
    user edits silently.
- **cURL** import (paste) and export ("copy as cURL").
- **Postman collection v2.1** and **Insomnia v4** import, so users can migrate.
- **HAR** import (from browser dev tools).
- **Code snippet export**: cURL first; others (fetch, Angular `HttpClient`, Python requests,
  C# HttpClient) later.
- **Export** a space or collection as a single portable file.
  - Environment values are **stripped on export** by default: keys kept, values set to empty
    strings. Including values is an explicit opt-in per export, and secrets are never included.
- **Import diff (space over existing space):** when importing a space or collection that already
  exists locally, show what changed before applying anything.
  - Summary of added, changed, removed and moved requests, folders, environments and workflows.
  - Per-request field diff (URL, method, headers, params, body, auth), with JSON bodies diffed
    structurally rather than as text.
  - Environments: compare keys only (new / removed keys); local values are never overwritten.
  - Accept or reject each change, or all at once; a backup of the old state is kept until the
    user confirms.
  - Same diff view is reused for OpenAPI re-import / sync above.

---

## Phase 3: Productivity and workflows

### Workflows (inspired by Postman Flows)

Build in two steps to keep it simple:

1. **Sequential workflows:** an ordered list of steps (requests from the space), each able to
   extract values from the previous response (JSONPath / XPath / header / regex) into
   variables, with simple conditions (status, value equals) and "repeat for each item" over a
   list or a data file (CSV/JSON). Runs with a live log of each step.
2. **Visual canvas** (later in the phase, only if step 1 proves useful): the same workflow model
   shown and edited as a node graph. The canvas is a view over the same saved JSON, not a
   separate engine.

### Other productivity

- More auth: OAuth 2.0 (authorization code + PKCE, client credentials, device code), Digest,
  NTLM/Negotiate (common for SOAP and on-prem OData), AWS SigV4, client certificates per host.
- Cookie jar per space, editable.
- Simple assertions (status, header, JSONPath equals) and a collection runner (shares the
  workflow engine).
- Tabs, search across a space, keyboard-first navigation, command palette.
- Light/dark theme, adjustable font size.
- Response diff between two runs.

---

## Phase 4: Mock APIs

Let users run the app as a local API so a frontend (e.g. an Angular dev server) can be built
against it before the real backend exists.

- Local HTTP server on `localhost:<port>` (user-chosen port, bound to loopback by default;
  binding to other interfaces is an explicit opt-in with a warning).
- Start/stop per mock, several mocks at once on different ports, live request log.
- **Mock definition file** in YAML (human-written, so YAML's readability wins here over parse
  speed). Per endpoint: method, path with params (`/users/{id}`), response status code,
  headers, body (inline or from file), optional delay.
  - Multiple responses per endpoint, picked by a simple match rule (query param, header, body
    field) or by a request header such as `X-Mock-Response: 404`.
  - Simple templating in bodies (path params, query values, request body fields, now/uuid).
- **Generate a mock from an imported OpenAPI spec** (Phase 2), using its examples and schemas.
- **RAML 1.0 import:** optional, lower priority. RAML is largely superseded by OpenAPI; check
  demand before building.
- **Streaming mocks:** serve SSE and NDJSON streams with a set interval between events, so
  streaming frontends can be tested (ties in with the Phase 1 streaming work).
- CORS handled automatically (configurable allowed origins) so a browser frontend on another
  localhost port can call the mock.
- Hot reload when the mock file changes.

---

## Phase 5: SOAP and OData

### SOAP

- Import **WSDL** (file or URL), list services, ports and operations.
- Generate sample SOAP envelopes from the XSD types.
- SOAP 1.1 (`text/xml` + `SOAPAction` header) and SOAP 1.2 (`application/soap+xml` with
  `action` parameter).
- Pretty XML request/response, fault detection and display.
- Later: WS-Security (UsernameToken, timestamp), MTOM attachments.

### OData

Primarily v4, read support for v2/v3 later.

- Load `$metadata` (CSDL XML, and CSDL JSON for v4.01), browse entity sets, entities,
  navigation properties, functions and actions.
- Query builder for system query options: `$filter`, `$select`, `$expand`, `$orderby`,
  `$top`, `$skip`, `$count`, `$search`, `$apply`. Builder writes the URL; the URL stays editable.
- Follow `@odata.nextLink` for paging.
- `$batch` requests (multipart and JSON batch).
- Headers handled: `OData-Version`, `OData-MaxVersion`, `Prefer` (e.g. `odata.maxpagesize`,
  `return=minimal`), ETag / `If-Match` for updates.
- Streamed OData responses rendered progressively (reuses Phase 1 streaming).

---

## Phase 6: Later / maybe

Only once there is a real need.

- Pre-request and test **scripting** (sandboxed JS, e.g. QuickJS). Big surface; decide carefully.
- **GraphQL** (schema introspection, query editor, subscriptions over SSE/WebSocket).
- **WebSocket** and **gRPC** (including gRPC server streaming).
- **HTTP/3** (QUIC), as a per-request version option next to HTTP/1.1 and HTTP/2, plus
  `Alt-Svc` discovery. Rust: reqwest's `http3` feature (built on quinn, still marked unstable).
  Go: not in `net/http`; needs quic-go or `golang.org/x/net` work. Pull forward if needed.
- **Space sync via git:** share a space through a git remote from inside the app.
  - Built on the plain-file layout and the Phase 2 import diff: pull shows the same diff view
    before applying; push shows what will be sent.
  - Environment values are **always stripped** before commit: keys kept, values empty. Local
    values live in a per-user overlay outside the synced folder, so they can't leak by mistake.
  - Pre-commit check that refuses to push if any environment file or request contains a value
    marked secret.
  - Simple flows only (pull, review, apply, commit, push); conflicts resolved in the diff view.
  - Explore sync ideas that avoid git conflicts on shared controller files, e.g. merging per
    request (by request id) instead of per text line, so two people editing different
    endpoints of one controller never conflict.
    Use the system `git` or a library (`git2` / `go-git`), decided when we get there.
- CLI runner for CI that runs collections and workflows from the same plain files.
- Proxy capture (record traffic into a collection).
- Auto-update channel (opt-in) for installer builds.
- **Generate model types from a response** (timing: owner decides). After calling an API,
  export a type that matches the JSON response body, to copy or save to a file:
  - **Angular / TypeScript:** `interface`.
  - **.NET (C#):** both `record` and `class` (with properties), user picks.
  - **Java:** `class` (fields with getters/setters).
  - Nested objects become their own named types; arrays become typed lists/arrays; `null` or
    missing values make a field optional/nullable. Names are converted to each language's
    conventions, with the original JSON name kept through the language's attribute where it
    differs (e.g. `[JsonPropertyName]`, `@JsonProperty`).
  - Option to merge several responses (or every item of an array) so fields that appear only
    sometimes are marked optional.
  - Later: generate from OpenAPI schemas (Phase 2 imports) instead of a sample response.

---

## Cross-cutting concerns

### Standards to follow

| Area | Reference |
|---|---|
| HTTP semantics, methods, status codes | RFC 9110 |
| HTTP/1.1 messaging (incl. chunked transfer) | RFC 9112 |
| HTTP/2 | RFC 9113 |
| QUERY method | IETF draft `draft-ietf-httpbis-safe-method-w-body` (track until it becomes an RFC) |
| URIs | RFC 3986 |
| Cookies | RFC 6265 (and 6265bis draft) |
| Problem details (`application/problem+json`) | RFC 9457 (render nicely) |
| Server-Sent Events | WHATWG HTML Living Standard, "Server-sent events" |
| NDJSON / JSON Lines | ndjson spec, jsonlines.org |
| JSON text sequences | RFC 7464 |
| OpenAPI | 3.0.x, 3.1.x; Swagger 2.0 |
| RAML | 1.0 (optional, Phase 4) |
| SOAP | SOAP 1.1 (W3C Note), SOAP 1.2 (W3C Rec), WSDL 1.1 |
| OData | OData v4.0 / v4.01 (OASIS); v2/v3 for legacy services |

### QUERY method notes

- Safe and idempotent like GET, but carries a body describing the query.
- Clients must send `Content-Type` for the body; servers may advertise support via
  `Accept-Query`. Show that header when present.
- Responses may be cacheable; treat the request as retry-safe.
- Spec is still a draft: keep the behaviour isolated enough to adjust when it is finalised.

### Storage model

**JSON** for all app-managed files. It parses noticeably faster than YAML (simpler grammar,
faster parsers in both Rust and Go; the main Rust YAML crate `serde_yaml` is also no longer
maintained). Pretty-printed with a fixed field order, JSON still diffs well in git. The
trade-off is no comments in these files.

Requests are stored **one file per controller** (all endpoints of e.g. `Folder-management.json`
in one file), which is concise and matches OpenAPI tags in Phase 2 imports. Trade-off,
accepted: two people editing different endpoints of the same controller in git are more likely
to get a merge conflict than with one file per request.

YAML is still read where users write or bring files themselves: OpenAPI imports and Phase 4
mock definitions. Speed matters less there because those files are loaded once.

Layout (field-level formats in [docs/file-formats.md](docs/file-formats.md)):

```
Document-System/                 # space folder, named after the space
    space.json                   # id, name, default env, global variable keys
    environments/
        dev.json                 # variable keys only, no values
        prod.json
    collections/
        folder.json              # optional: order, shared headers/auth
        Folder-management.json   # one controller with all its requests
        Document-management.json
        Admin/                   # optional grouping folder
            folder.json
            Users.json
    workflows/
        login-and-list.json
    mocks/
        users-api.yaml       # user-written mock definition
```

- Secrets stored per user, outside the space folder.
- Environment files in the space folder hold **keys only** (values empty). The user's actual
  values live in a local per-user file. This makes export, import diff and git sync safe by
  default: there is nothing to strip by accident.

#### App folder (local, per user)

Default: the OS's **local, non-roaming** app data folder. Configurable on the settings page.

| OS | Default app folder |
|---|---|
| Windows | `%LOCALAPPDATA%\FrugiREST\` |
| macOS | `~/Library/Application Support/FrugiREST/` |
| Linux | `$XDG_DATA_HOME/FrugiREST/` (falls back to `~/.local/share/FrugiREST/`) |

Why not `Documents`: on managed work PCs, Documents is often redirected by IT policy (OneDrive
Known Folder Move or GPO folder redirection to a network share), so local environment values
would leave the machine. `%APPDATA%` (Roaming) has the same problem on domain PCs with roaming
profiles, so use `%LOCALAPPDATA%`. Note: Go's `os.UserConfigDir()` returns Roaming on Windows;
Tauri's `app_local_data_dir()` returns the Local one.

Spaces (the shareable files) are a different matter: they default to
`<user Documents>/FrugiREST/spaces/` so users can find them and put them in git, and each space
can live anywhere.

```
<app folder>/
    environments.json        # local environment values for all spaces
    history/                 # per-space request history
```

`environments.json` layout, keyed by space id so renaming or moving a space keeps its values:

```json
{
  "schemaVersion": 1,
  "spaces": {
    "<space-id>": {
      "globals": { "apiVersion": "2" },
      "environments": {
        "dev":  { "baseUrl": "https://dev.example.org", "userId": "42" },
        "prod": { "baseUrl": "https://api.example.org" }
      }
    }
  }
}
```

- Secrets are not stored here; they go to the chosen secrets store (OS keychain or encrypted
  file, see Phase 1).
- The path of the app folder itself is kept in a small `settings.json` that always stays in the
  default location above, because it can't live inside the folder it points to.
  In portable mode both files sit next to the exe.
- Changing the app folder in settings offers to move the existing files there, or to use the
  new folder as-is if it already contains an `environments.json`.
- Warn on the settings page when a user-chosen folder is inside a cloud-synced or network
  location (OneDrive, Dropbox, a UNC path), since local values would then leave the machine.
- Stable, sorted keys, 2-space indent, trailing newline, so diffs stay small.
- Schema version field in every file for future migrations.

### Distribution

- **Windows:** MSI or NSIS installer, plus portable zip/exe that keeps data next to the exe
  when a `portable` marker file is present.
- **macOS:** DMG (signed and notarised when possible). **Parked** until the app is in good shape or a
  Mac is available.
- **Linux:** AppImage (portable) plus `.deb`; Flatpak later. **Parked** with macOS. libcurl: system
  library for `.deb`, `static-curl` feature for AppImage.
- Reproducible builds from CI once a repo exists.
- Code signing: **parked** until the CI build pipelines are set up (cost vs SmartScreen /
  Gatekeeper warnings).

### Visual design

Reference look: **Bruno and Insomnia**, preferred over Postman. Clean, uncluttered, dark and
light themes. Concrete design work starts with Phase 1.

### Performance

**Snappiness is the priority.** Low RAM is nice but not a hard requirement. Targets, to verify
in the spike:

- Typing, switching requests, tabs or environments: no visible lag (under ~50 ms).
- Cold start under 1 s on a mid-range machine.
- First stream chunk shown in the UI within ~50 ms of it arriving.
- UI stays responsive with a 50 MB response body, a 5 MB OpenAPI spec, a space with
  1000+ requests, and a stream running for hours.
- Heavy work (parsing, pretty-printing, spec import) off the UI thread.
- Batch stream events to the UI (~8 ms window), and cap raw text per batch (e.g. 256 KB): big
  raw batches caused 50+ ms frames in the Phase 0 libcurl prototype.
- Memory: no hard budget, but no growth over time during long streams (bounded buffers).

### Security

- Imported specs, WSDL, metadata, mock files and responses are untrusted input: no script
  execution, no auto-fetching of external refs without the user knowing, limits on size and
  ref depth.
- XML parsing with external entities disabled (XXE).
- HTML responses previewed in a sandbox with scripts off, or shown as source only.
- TLS verification on by default.
- Mock servers bind to loopback only unless the user opts in.

---

## Decisions

| Topic | Status | Choice / notes |
|---|---|---|
| App name | **Decided** | **FrugiREST** |
| UI / runtime stack | **Decided** | **Tauri 2** (Rust). Wails v3 was the runner-up; Electron and Odin ruled out. See docs/phase0-stack-comparison.md |
| HTTP engine | **Decided** | **libcurl** (`curl` crate): exact header casing, removable default headers, wire-level debug output. Must stream and cancel |
| Storage format | **Decided** | **JSON** (faster parsing); YAML only for user-written mocks and imports |
| Collection layout | **Decided** | One file per controller with all its requests, optional grouping folders; file names from display names; GUID ids for spaces and requests. See docs/file-formats.md |
| Secrets storage | **Decided** | User choice in the first-run setup (changeable in settings): OS keychain (default when installed) or local encrypted file with a master password (default for portable) |
| First-run setup | **Decided** | One in-app setup screen on first start, for installed and portable builds alike (not installer pages). Asks: secrets store, spaces folder |
| Code signing | Parked | Decide when the CI build pipelines are set up |
| Streaming responses | **Decided** | Phase 1 base requirement (SSE, NDJSON, JSON-seq, raw chunked) |
| Workflows | Planned | Phase 3: sequential first, visual canvas later |
| Mock APIs | Planned | Phase 4, YAML definitions, OpenAPI-generated, RAML optional |
| Import diff | Planned | Phase 2, review changes before importing over an existing space |
| Git sync | Later | Phase 6, environment values always stripped (keys only) |
| Environment values in shared files | **Decided** | Never: keys only in space folder |
| Local environment values | **Decided** | `<app folder>/environments.json`, app folder defaults to `%LOCALAPPDATA%\FrugiREST\` (OS equivalent elsewhere), configurable in settings |
| Phase 0 spike location | **Decided** | `spikes/`, local only and git-ignored |
| Scripting | Deferred | Not before Phase 6 |
| Licence | **Decided** | **GPL-3.0-or-later**. The owner keeps the copyright of their own code. Contributions come in under the same licence without a CLA (see Contributions below). Dependencies checked: docs/licence-review.md |
| Git repository | **Created** | https://github.com/Caaarrrlll/FrugiREST (`main`) |
| Frontend framework | **Decided** | **Angular** (current version, signals, zoneless). Bundle size is not a concern for a desktop app loading from disk; hot paths (stream rows, big bodies) use virtualised lists or plain DOM code |
| Code editor (bodies, responses) | **Decided** | **CodeMirror 6**: light, renders only visible lines, easy `{{var}}` extensions, `@codemirror/merge` for the import diff. Big responses go to a read-only, capped viewer |
| Contributions | **Decided** | No CLA. Contributions are licensed GPL-3.0-or-later like the project ("inbound = outbound"), with a DCO sign-off (`git commit -s`). See CONTRIBUTING.md. Consequence: contributed code can only be relicensed with its authors' consent |
