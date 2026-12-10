# File formats

How FrugiREST stores spaces and local values on disk. A complete example space is in
[examples/Document-System/](examples/Document-System/), with matching local values in
[examples/app-folder/](examples/app-folder/). Those files are also the test fixtures
(`src-tauri/tests/file_formats.rs`): each must load and save back byte-for-byte unchanged.
The Rust types in `src-tauri/src/model.rs` are the definitive reference.

## General rules

- JSON, UTF-8, 2-space indent, trailing newline.
- Fields are written in a fixed order and maps are sorted by key, so files diff well in git.
- Every file has `schemaVersion` (currently `1`). FrugiREST refuses to open a file with a
  higher version than it knows, so an older build never overwrites newer data. A file without
  `schemaVersion` is refused too.
- Missing optional fields get their defaults, so hand-written files can be short.
- Saving is atomic: the file is written to `<name>.tmp` and then renamed over the original.
- Optional settings that are unset are left out rather than written as `null`.

## Names and ids

- **File and folder names** come from display names: spaces become hyphens, characters that
  are not allowed in file names (`<>:"/\|?*` and control characters) are removed, and capitals
  are kept. "Folder management" becomes `Folder-management.json`, the space "Document System"
  becomes the folder `Document-System`. Names are compared without case (Windows ignores it),
  and a clash gets a number: `Folder-management-2.json`.
- **Ids** are GUIDs (random, version 4), for spaces and for requests. They never change on
  rename or move.

## Space folder (shareable)

A space is a folder that can live anywhere and can be kept in git. It never contains
variable values, only their names. Requests are grouped by controller: one file per
controller holds all its requests.

```
Document-System/
    space.json
    environments/
        dev.json                     # one file per environment; the file stem is its id
        prod.json
    collections/
        folder.json                  # optional: order, shared headers and auth for everything
        Folder-management.json       # a controller and all its requests
        Document-management.json
        Admin/                       # optional grouping folder
            folder.json              # optional: name, order, shared headers and auth
            Users.json
```

### `space.json`

| Field | Type | Notes |
|---|---|---|
| `id` | string | GUID; the key for local values. Never changes on rename or move. |
| `name` | string | Display name. |
| `defaultEnvironment` | string, optional | File stem of the environment selected on open. |
| `globals` | list of variable keys | Space-level variables, available in every environment. |

### `environments/<stem>.json`

| Field | Type | Notes |
|---|---|---|
| `name` | string | Display name. Renaming it does not rename the file, so local values stay linked. |
| `variables` | list of variable keys | |

A **variable key** is `{ "key": "token", "secret": true }`. Secret values go to the secrets
store, all others to `environments.json` in the app folder.

### `folder.json` (optional)

In `collections/` (the root, with an empty `name`) and in any grouping folder below it.
Without it, the folder name is the display name and children are sorted by name.

| Field | Type | Notes |
|---|---|---|
| `name` | string | Display name. |
| `order` | list of strings | Child controller files and folders, by file name, in display order. Children not listed come after, sorted by name. |
| `headers` | list of name/value rows | Sent with every request below, before the controller's and the request's own. |
| `auth` | auth | Used by controllers and requests below that have `inherit`. |

### Controller files (`<Name>.json`)

| Field | Type | Notes |
|---|---|---|
| `name` | string | Display name. |
| `headers` | list of name/value rows | Sent with every request in the controller, after folder headers and before the request's own. |
| `auth` | auth | Defaults to `inherit` (from the folder). |
| `requests` | list of requests | In display order; reordering endpoints changes only this file. |

A **request**:

| Field | Type | Notes |
|---|---|---|
| `id` | string | GUID. History and (later) workflows refer to requests by id. |
| `name` | string | Display name. |
| `method` | string | Sent exactly as written: `GET`, `QUERY`, or any custom token. |
| `url` | string | As typed, with `{{variables}}` unresolved. The params table is built from it. |
| `headers` | list of name/value rows | Order, duplicates and exact casing are kept. |
| `body` | body | See below. Allowed on every method. |
| `auth` | auth | Defaults to `inherit` (from the controller). |
| `options` | object | `httpVersion`: `auto` (default), `http1.1` or `http2`. `verifyTls`: `false` turns TLS verification off for this request; unset uses the app setting. `streamMode`: `sse`, `ndjson`, `json-seq` or `raw`; unset detects it from `Content-Type`. |

A **name/value row** is `{ "name": "Accept", "value": "application/json", "enabled": true }`.
`enabled` defaults to `true`.

**Body** (`type` picks the kind):

| `type` | Fields |
|---|---|
| `none` | (default) |
| `raw` | `language` (`json`, `xml` or `text`, used for highlighting only) and `text`. The `Content-Type` header is a normal header row, so what is sent is always visible. |
| `formUrlEncoded` | `fields`: name/value rows |
| `multipart` | `parts`: each has `name`, `enabled` and either `"kind": "text"` with `value` or `"kind": "file"` with `path` |
| `file` | `path`: the whole body is read from this file when sending |

**Auth** (`type` picks the kind):

| `type` | Fields |
|---|---|
| `inherit` | (default) use the nearest parent's auth: controller, then folders up to the root |
| `none` | |
| `basic` | `username`, `password` |
| `bearer` | `token` |
| `apiKey` | `name`, `value`, `location` (`header` or `query`) |

Credentials are normally `{{variables}}` that point at secret variables, so a space can be
shared without leaking them. Literal values typed into these fields are saved as typed.

Headers are sent in this order: root folder, grouping folders (outer first), controller,
request. Disabled rows are skipped.

## App folder (local, per user)

Never shared, exported or synced. Default location `%LOCALAPPDATA%\FrugiREST\` (see
ROADMAP.md, "App folder").

### `environments.json`

Local values of every space, keyed by space id, so renaming or moving a space keeps its values.
Secret values are not stored here.

```json
{
  "schemaVersion": 1,
  "spaces": {
    "<space id>": {
      "globals": { "apiVersion": "2" },
      "environments": {
        "dev": { "baseUrl": "https://dev.example.org" }
      }
    }
  }
}
```

`environments` is keyed by environment file stem, then by variable key.

### `settings.json`

App settings. For now it only remembers the space that was open last (its folder path), so
the app reopens it on start.

```json
{
  "schemaVersion": 1,
  "lastSpace": "C:\\Users\\<user>\\Documents\\FrugiREST\\spaces\\Document-System"
}
```

### Data folder override (tests and development)

When the `FRUGIREST_DATA_DIR` environment variable is set, the app uses `<dir>/spaces` for
spaces and `<dir>/app` as the app folder, and leaves the real folders alone.

## Not decided yet

- Other settings, history and secrets-store files: defined with those features.
- Disabled query parameters: for now the URL is the only source of query parameters.
