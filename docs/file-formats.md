# File formats

How FrugiREST stores spaces and local values on disk. A complete example space is in
[examples/users-api/](examples/users-api/), with matching local values in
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

## Space folder (shareable)

A space is a folder that can live anywhere and can be kept in git. It never contains
variable values, only their names.

```
<space>/
    space.json
    environments/
        dev.json             # one file per environment; the file stem is its id
        prod.json
    collections/
        folder.json          # root folder: order of top-level items
        users/
            folder.json      # folder name, order, shared headers and auth
            create-user.json # one request per file
            search-users.json
```

### `space.json`

| Field | Type | Notes |
|---|---|---|
| `id` | string | Stable id; the key for local values. Never changes on rename or move. |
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

### `folder.json`

In `collections/` (the root, with an empty `name`) and in every folder below it.

| Field | Type | Notes |
|---|---|---|
| `name` | string | Display name; the folder on disk can have a different, file-safe name. |
| `order` | list of strings | Child file and folder names in display order. Children not listed come after, sorted by name. Reordering changes only this file. |
| `headers` | list of name/value rows | Sent with every request below, before the request's own headers. |
| `auth` | auth | Used by requests and subfolders below that have `inherit`. |

### Request files

| Field | Type | Notes |
|---|---|---|
| `name` | string | Display name. |
| `method` | string | Sent exactly as written: `GET`, `QUERY`, or any custom token. |
| `url` | string | As typed, with `{{variables}}` unresolved. The params table is built from it. |
| `headers` | list of name/value rows | Order, duplicates and exact casing are kept. |
| `body` | body | See below. Allowed on every method. |
| `auth` | auth | Defaults to `inherit`. |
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
| `inherit` | (default) use the nearest parent folder's auth |
| `none` | |
| `basic` | `username`, `password` |
| `bearer` | `token` |
| `apiKey` | `name`, `value`, `location` (`header` or `query`) |

Credentials are normally `{{variables}}` that point at secret variables, so a space can be
shared without leaking them. Literal values typed into these fields are saved as typed.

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

## Not decided yet

- File and folder naming for new requests (how display names become file-safe names).
- How the space `id` is generated (random, at least 128 bits).
- Settings, history and secrets-store files: defined with those features.
- Disabled query parameters: for now the URL is the only source of query parameters.
