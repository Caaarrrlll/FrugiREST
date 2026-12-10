//! The example space in docs/examples is the reference for the file formats. Each file must
//! read without error and write back byte-for-byte identical, so the on-disk format can't
//! change by accident.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use frugirest_lib::model::{
    Auth, Body, ControllerFile, EnvironmentFile, FolderFile, HttpVersion, LocalValuesFile,
    SpaceFile,
};
use frugirest_lib::storage::{read_json, write_json};
use serde::Serialize;
use serde::de::DeserializeOwned;

const SPACE_ID: &str = "0b6e2f4a-8c1d-4e7b-9a3f-5d2c6e8b1f47";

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
    let space: SpaceFile = assert_round_trip("Document-System/space.json");
    assert_eq!(space.id, SPACE_ID);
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
    let dev: EnvironmentFile = assert_round_trip("Document-System/environments/dev.json");
    assert!(
        dev.variables
            .iter()
            .any(|key| key.key == "token" && key.secret)
    );
    assert_round_trip::<EnvironmentFile>("Document-System/environments/prod.json");
}

#[test]
fn folders_round_trip() {
    let root: FolderFile = assert_round_trip("Document-System/collections/folder.json");
    assert_eq!(root.order[0], "Folder-management.json");
    assert!(matches!(root.auth, Auth::Bearer { .. }));

    let admin: FolderFile = assert_round_trip("Document-System/collections/Admin/folder.json");
    assert!(matches!(admin.auth, Auth::Basic { .. }));
}

#[test]
fn controllers_round_trip() {
    let folders: ControllerFile =
        assert_round_trip("Document-System/collections/Folder-management.json");
    assert_eq!(folders.name, "Folder management");
    assert_eq!(folders.requests.len(), 2);
    let create = &folders.requests[1];
    assert_eq!(create.method, "POST");
    assert!(!create.headers[1].enabled);
    assert_eq!(create.options.verify_tls, Some(false));
    assert_eq!(create.options.http_version, HttpVersion::Http1_1);

    let documents: ControllerFile =
        assert_round_trip("Document-System/collections/Document-management.json");
    assert_eq!(documents.requests[0].method, "QUERY");
    assert!(matches!(documents.requests[0].body, Body::Raw { .. }));
    assert!(matches!(
        documents.requests[1].body,
        Body::Multipart { ref parts } if parts.len() == 2
    ));

    assert_round_trip::<ControllerFile>("Document-System/collections/Admin/Users.json");
}

#[test]
fn request_ids_are_unique_across_the_space() {
    let mut ids = BTreeSet::new();
    for path in [
        "Document-System/collections/Folder-management.json",
        "Document-System/collections/Document-management.json",
        "Document-System/collections/Admin/Users.json",
    ] {
        let controller: ControllerFile = read_json(&examples().join(path)).unwrap();
        for request in controller.requests {
            assert!(
                ids.insert(request.id.clone()),
                "duplicate id {}",
                request.id
            );
        }
    }
}

#[test]
fn local_values_round_trip() {
    let values: LocalValuesFile = assert_round_trip("app-folder/environments.json");
    let space = &values.spaces[SPACE_ID];
    assert_eq!(
        space.environments["dev"]["baseUrl"],
        "https://dev.example.org"
    );
}

#[test]
fn missing_optional_fields_get_defaults() {
    let path = temp_dir("defaults").join("Ping.json");
    fs::write(
        &path,
        r#"{ "schemaVersion": 1, "name": "Ping", "requests": [
            { "id": "x", "name": "Ping", "method": "GET", "url": "https://example.org" }
        ] }"#,
    )
    .unwrap();

    let controller: ControllerFile = read_json(&path).unwrap();
    assert!(controller.headers.is_empty());
    assert_eq!(controller.auth, Auth::Inherit);

    let request = &controller.requests[0];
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
