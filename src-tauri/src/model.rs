//! File formats of a space and of the local app folder. See docs/file-formats.md.
//!
//! Every file has a `schemaVersion`. Field order in the structs is the order written to disk,
//! and maps are `BTreeMap`, so files are stable and diff well.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Schema version written to every file. Bump it, and add a migration, when a format changes
/// in a way older builds can't read.
pub const SCHEMA_VERSION: u32 = 1;

fn schema_version() -> u32 {
    SCHEMA_VERSION
}

fn yes() -> bool {
    true
}

// ---- Space folder (shareable, no values) ----

/// `<space>/space.json`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    /// Stable GUID, also the key for local values in `environments.json`. Never changes when
    /// the space is renamed or moved.
    pub id: String,
    pub name: String,
    /// File stem of the environment selected when the space opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_environment: Option<String>,
    /// Space-level global variables (keys only).
    #[serde(default)]
    pub globals: Vec<VariableKey>,
}

/// `<space>/environments/<stem>.json`. The file stem is the environment's id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    pub name: String,
    #[serde(default)]
    pub variables: Vec<VariableKey>,
}

/// A variable name without its value. Values live in the app folder or the secrets store.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableKey {
    pub key: String,
    /// Secret values go to the secrets store instead of `environments.json`.
    #[serde(default)]
    pub secret: bool,
}

/// Optional `folder.json` in `<space>/collections/` (the root) and in any grouping folder
/// below it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    /// Display name. Empty means the folder's own name (and is always empty for the root).
    #[serde(default)]
    pub name: String,
    /// Child controller files and folders, by file name, in display order. Children not
    /// listed come after, sorted by name.
    #[serde(default)]
    pub order: Vec<String>,
    /// Sent with every request below this folder, before the controller's and request's own.
    #[serde(default)]
    pub headers: Vec<NameValue>,
    #[serde(default)]
    pub auth: Auth,
}

/// A controller: `<folder>/<Name>.json` with all its requests, in display order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    pub name: String,
    /// Sent with every request in this controller, before the request's own headers.
    #[serde(default)]
    pub headers: Vec<NameValue>,
    #[serde(default)]
    pub auth: Auth,
    #[serde(default)]
    pub requests: Vec<Request>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// Stable GUID: history and workflows keep pointing at the request when it is renamed or
    /// moved to another controller.
    pub id: String,
    pub name: String,
    /// Sent exactly as written: standard, `QUERY` or any custom token.
    pub method: String,
    /// As typed, with `{{variables}}` unresolved. The source of truth for query parameters.
    pub url: String,
    #[serde(default)]
    pub headers: Vec<NameValue>,
    #[serde(default)]
    pub body: Body,
    #[serde(default)]
    pub auth: Auth,
    #[serde(default)]
    pub options: RequestOptions,
}

/// A header or form field. Kept as a list, not a map: order, duplicates and the name's exact
/// casing all matter on the wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NameValue {
    pub name: String,
    pub value: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Body {
    #[default]
    None,
    /// Text body. `language` only picks the editor's highlighting; the `Content-Type` header
    /// is a normal, visible header row.
    Raw {
        language: RawLanguage,
        text: String,
    },
    FormUrlEncoded {
        fields: Vec<NameValue>,
    },
    Multipart {
        parts: Vec<MultipartPart>,
    },
    /// Whole body read from a file at send time.
    File {
        path: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RawLanguage {
    Json,
    Xml,
    Text,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultipartPart {
    pub name: String,
    #[serde(flatten)]
    pub content: MultipartContent,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MultipartContent {
    Text { value: String },
    File { path: String },
}

/// Credentials are usually `{{variables}}` pointing at secret variables, so no secret value
/// has to be stored in the space.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Auth {
    /// Use the nearest parent folder's auth.
    #[default]
    Inherit,
    None,
    Basic {
        username: String,
        password: String,
    },
    Bearer {
        token: String,
    },
    ApiKey {
        name: String,
        value: String,
        location: ApiKeyLocation,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApiKeyLocation {
    Header,
    Query,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestOptions {
    #[serde(default)]
    pub http_version: HttpVersion,
    /// `None` uses the app setting (on by default). `Some(false)` turns TLS verification
    /// off for this request only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_tls: Option<bool>,
    /// `None` detects the stream type from `Content-Type`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_mode: Option<StreamMode>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HttpVersion {
    /// HTTP/2 via ALPN over TLS, otherwise HTTP/1.1.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "http1.1")]
    Http1_1,
    /// Over plain HTTP this is h2c with prior knowledge.
    #[serde(rename = "http2")]
    Http2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StreamMode {
    Sse,
    Ndjson,
    JsonSeq,
    Raw,
}

// ---- App folder (local per user, never shared) ----

/// `<app folder>/environments.json`: local variable values of every space. Secret values are
/// not stored here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalValuesFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    /// Keyed by space id.
    #[serde(default)]
    pub spaces: BTreeMap<String, SpaceValues>,
}

impl Default for LocalValuesFile {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            spaces: BTreeMap::new(),
        }
    }
}

/// `<app folder>/settings.json`: app settings, local per user. More fields come with the
/// settings page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    /// Folder of the space that was open last, reopened on start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_space: Option<String>,
}

impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            last_space: None,
        }
    }
}

impl FolderFile {
    /// An empty folder file. An empty `name` means "use the folder's own name".
    pub fn new(name: &str) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: name.to_string(),
            order: Vec::new(),
            headers: Vec::new(),
            auth: Auth::Inherit,
        }
    }
}

impl ControllerFile {
    pub fn new(name: &str) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: name.to_string(),
            headers: Vec::new(),
            auth: Auth::Inherit,
            requests: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceValues {
    /// Global variable key to value.
    #[serde(default)]
    pub globals: BTreeMap<String, String>,
    /// Environment file stem, then variable key to value.
    #[serde(default)]
    pub environments: BTreeMap<String, BTreeMap<String, String>>,
}
