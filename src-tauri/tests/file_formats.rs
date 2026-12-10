//! The example space in docs/examples is the reference for the file formats. Each file must
//! read without error and write back byte-for-byte identical, so the on-disk format can't
//! change by accident.

use std::fs;
use std::path::{Path, PathBuf};

use frugirest_lib::model::{
    Auth, Body, EnvironmentFile, FolderFile, HttpVersion, LocalValuesFile, RequestFile, SpaceFile,
};
use frugirest_lib::storage::{read_json, write_json};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/examples")
}

/// A fresh, empty folder for one test.
fn temp_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("frugirest-test-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Reads an example file, writes it again and checks the bytes are unchanged.
fn assert_round_trip<T: Serialize + DeserializeOwned>(relative: &str) -> T {
    let source = examples().join(relative);
    let data: T = read_json(&source).unwrap();

    let target = temp_dir(&relative.replace(['/', '.'], "-")).join("out.json");
    write_json(&target, &data).unwrap();

    let expected = fs::read_to_string(&source).unwrap().replace("\r\n", "\n");
    let written = fs::read_to_string(&target).unwrap();
    assert_eq!(written, expected, "{relative} changed on round trip");
    data
}

#[test]
fn space_round_trips() {
    let space: SpaceFile = assert_round_trip("users-api/space.json");
    assert_eq!(space.default_environment.as_deref(), Some("dev"));
    assert!(
        space
            .globals
            .iter()
            .any(|key| key.key == "uploadKey" && key.secret)
    );
}

#[test]
fn environments_round_trip() {
    let dev: EnvironmentFile = assert_round_trip("users-api/environments/dev.json");
    assert!(
        dev.variables
            .iter()
            .any(|key| key.key == "token" && key.secret)
    );
    assert_round_trip::<EnvironmentFile>("users-api/environments/prod.json");
}

#[test]
fn folders_round_trip() {
    let root: FolderFile = assert_round_trip("users-api/collections/folder.json");
    assert_eq!(root.auth, Auth::None);

    let users: FolderFile = assert_round_trip("users-api/collections/users/folder.json");
    assert_eq!(users.order[0], "search-users.json");
    assert!(matches!(users.auth, Auth::Bearer { .. }));
}

#[test]
fn requests_round_trip() {
    let search: RequestFile = assert_round_trip("users-api/collections/users/search-users.json");
    assert_eq!(search.method, "QUERY");
    assert!(matches!(search.body, Body::Raw { .. }));

    let create: RequestFile = assert_round_trip("users-api/collections/users/create-user.json");
    assert!(!create.headers[1].enabled);
    assert_eq!(create.options.verify_tls, Some(false));
    assert_eq!(create.options.http_version, HttpVersion::Http1_1);

    let upload: RequestFile = assert_round_trip("users-api/collections/users/upload-avatar.json");
    assert!(matches!(upload.body, Body::Multipart { ref parts } if parts.len() == 2));
}

#[test]
fn local_values_round_trip() {
    let values: LocalValuesFile = assert_round_trip("app-folder/environments.json");
    let space = &values.spaces["3f9c2a7e5b1d4c8a9e6f0b2d4a7c1e3f"];
    assert_eq!(
        space.environments["dev"]["baseUrl"],
        "https://dev.example.org"
    );
}

#[test]
fn missing_optional_fields_get_defaults() {
    let path = temp_dir("defaults").join("request.json");
    fs::write(
        &path,
        r#"{ "schemaVersion": 1, "name": "Ping", "method": "GET", "url": "https://example.org" }"#,
    )
    .unwrap();

    let request: RequestFile = read_json(&path).unwrap();
    assert!(request.headers.is_empty());
    assert_eq!(request.body, Body::None);
    assert_eq!(request.auth, Auth::Inherit);
    assert_eq!(request.options.http_version, HttpVersion::Auto);
    assert_eq!(request.options.verify_tls, None);
}

#[test]
fn newer_schema_is_refused() {
    let path = temp_dir("newer").join("space.json");
    fs::write(
        &path,
        r#"{ "schemaVersion": 99, "id": "x", "name": "Future" }"#,
    )
    .unwrap();

    let error = read_json::<SpaceFile>(&path).unwrap_err();
    assert!(error.contains("newer FrugiREST"), "{error}");
}

#[test]
fn missing_schema_version_is_refused() {
    let path = temp_dir("unversioned").join("space.json");
    fs::write(&path, r#"{ "id": "x", "name": "No version" }"#).unwrap();

    let error = read_json::<SpaceFile>(&path).unwrap_err();
    assert!(error.contains("no schemaVersion"), "{error}");
}

#[test]
fn write_replaces_file_and_leaves_no_temp_file() {
    let dir = temp_dir("atomic");
    let path = dir.join("environments.json");
    fs::write(&path, "old content").unwrap();

    write_json(&path, &LocalValuesFile::default()).unwrap();

    let written = fs::read_to_string(&path).unwrap();
    assert_eq!(written, "{\n  \"schemaVersion\": 1,\n  \"spaces\": {}\n}\n");
    let names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["environments.json"]);
}
