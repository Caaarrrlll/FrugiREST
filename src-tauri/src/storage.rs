//! Reading and writing the JSON files from `model`.

use std::fs;
use std::io::Write;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::model::SCHEMA_VERSION;

/// Reads a JSON file. Refuses files written by a newer FrugiREST (higher `schemaVersion`), so
/// an older build never loads, and then overwrites, data it doesn't understand.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("{} is not valid JSON: {error}", path.display()))?;

    let version = value
        .get("schemaVersion")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| format!("{} has no schemaVersion", path.display()))?;
    if version > u64::from(SCHEMA_VERSION) {
        return Err(format!(
            "{} was written by a newer FrugiREST (schema {version}, this build reads up to \
             {SCHEMA_VERSION}); update the app to open it",
            path.display()
        ));
    }

    serde_json::from_value(value)
        .map_err(|error| format!("{} has an unexpected format: {error}", path.display()))
}

/// Writes a JSON file atomically: 2-space indent and a trailing newline, written to a
/// temporary file next to the target and then renamed over it, so a crash never leaves a
/// half-written file.
pub fn write_json<T: Serialize>(path: &Path, data: &T) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(data)
        .map_err(|error| format!("cannot serialise {}: {error}", path.display()))?;
    text.push('\n');

    let mut temp_name = path.as_os_str().to_owned();
    temp_name.push(".tmp");
    let temp_path = Path::new(&temp_name);

    let write_temp = || -> std::io::Result<()> {
        let mut file = fs::File::create(temp_path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    };
    if let Err(error) = write_temp() {
        let _ = fs::remove_file(temp_path);
        return Err(format!("cannot write {}: {error}", path.display()));
    }

    fs::rename(temp_path, path).map_err(|error| {
        let _ = fs::remove_file(temp_path);
        format!("cannot replace {}: {error}", path.display())
    })
}
