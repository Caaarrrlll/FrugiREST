//! File and folder names from display names (see docs/file-formats.md, "Names and ids").

use std::path::{Path, PathBuf};

/// Longest name part we create, well inside every file system's limits.
const MAX_LEN: usize = 100;

/// "Folder management" becomes "Folder-management": spaces become hyphens, characters not
/// allowed in file names are removed, capitals are kept.
pub fn file_stem(display: &str) -> String {
    let mut stem = String::new();
    for ch in display.trim().chars() {
        if ch.is_whitespace() {
            if !stem.ends_with('-') {
                stem.push('-');
            }
        } else if !ch.is_control() && !r#"<>:"/\|?*"#.contains(ch) {
            stem.push(ch);
        }
    }

    // Windows drops trailing dots and spaces; leading dots make hidden files elsewhere.
    let mut stem: String = stem
        .trim_matches(|ch| ch == '-' || ch == '.')
        .chars()
        .take(MAX_LEN)
        .collect();
    if stem.is_empty() {
        stem = "Untitled".to_string();
    }
    if is_reserved(&stem) {
        stem.push('_');
    }
    stem
}

/// Names Windows refuses for any file, with or without an extension.
fn is_reserved(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && base.len() == 4
            && base.as_bytes()[3].is_ascii_digit())
}

/// A free path `<dir>/<stem><extension>` (extension with its dot, or empty for a folder).
/// Names are compared without case, as on Windows; a clash gets `-2`, `-3`, ... `keep` is a
/// path that may be reused (the item being renamed, for a case-only rename).
pub fn free_path(dir: &Path, stem: &str, extension: &str, keep: Option<&Path>) -> PathBuf {
    let taken: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| keep != Some(entry.path().as_path()))
                .map(|entry| entry.file_name().to_string_lossy().to_lowercase())
                .collect()
        })
        .unwrap_or_default();

    let mut candidate = format!("{stem}{extension}");
    let mut number = 2;
    while taken.contains(&candidate.to_lowercase()) {
        candidate = format!("{stem}-{number}{extension}");
        number += 1;
    }
    dir.join(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_from_display_names() {
        assert_eq!(file_stem("Folder management"), "Folder-management");
        assert_eq!(file_stem("  Document   System "), "Document-System");
        assert_eq!(file_stem("Users: admin/roles?"), "Users-adminroles");
        assert_eq!(file_stem("v2.0 API."), "v2.0-API");
        assert_eq!(file_stem("Ünïcode ok"), "Ünïcode-ok");
        assert_eq!(file_stem("???"), "Untitled");
        assert_eq!(file_stem("con"), "con_");
        assert_eq!(file_stem("COM1"), "COM1_");
        assert_eq!(file_stem("Comments"), "Comments");
        assert_eq!(file_stem(&"x".repeat(300)).len(), MAX_LEN);
    }

    #[test]
    fn free_path_numbers_clashes_without_case() {
        let dir = std::env::temp_dir().join(format!("frugirest-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Users.json"), "").unwrap();
        std::fs::write(dir.join("users-2.json"), "").unwrap();

        assert_eq!(
            free_path(&dir, "Roles", ".json", None),
            dir.join("Roles.json")
        );
        assert_eq!(
            free_path(&dir, "USERS", ".json", None),
            dir.join("USERS-3.json")
        );
        // Renaming Users.json to "users" may keep its own name.
        let own = dir.join("Users.json");
        assert_eq!(
            free_path(&dir, "users", ".json", Some(&own)),
            dir.join("users.json")
        );
    }
}
