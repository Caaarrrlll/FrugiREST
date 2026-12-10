//! Space and collection operations on real temporary folders.

use std::fs;
use std::path::{Path, PathBuf};

use frugirest_lib::model::{ControllerFile, FolderFile, Request};
use frugirest_lib::spaces::{
    FolderNode, TreeNode, check_space, create_controller, create_folder, create_space, delete_item,
    delete_space, list_spaces, load_space, move_item, rename_item, rename_space, save_controller,
    save_folder,
};
use frugirest_lib::storage::read_json;

/// A fresh, empty spaces folder for one test.
fn spaces_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("frugirest-spaces-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(folder: &FolderNode) -> Vec<String> {
    folder
        .children
        .iter()
        .map(|child| match child {
            TreeNode::Folder(folder) => format!("{}/", folder.name),
            TreeNode::Controller(node) => node.controller.name.clone(),
        })
        .collect()
}

fn request(id: &str, name: &str) -> Request {
    serde_json::from_value(serde_json::json!({
        "id": id, "name": name, "method": "GET", "url": "https://example.org"
    }))
    .unwrap()
}

#[test]
fn create_list_rename_and_delete_spaces() {
    let dir = spaces_dir("lifecycle");
    let created = create_space(&dir, "Document System").unwrap();
    assert!(created.path.ends_with("Document-System"));
    assert_eq!(created.id.len(), 36, "GUID");
    assert!(Path::new(&created.path).join("collections").is_dir());
    assert!(Path::new(&created.path).join("environments").is_dir());

    // Same name again: a second folder, not an overwrite.
    let second = create_space(&dir, "document system").unwrap();
    assert!(second.path.ends_with("document-system-2"));
    assert_eq!(list_spaces(&dir).unwrap().len(), 2);

    let renamed = rename_space(&dir, Path::new(&second.path), "Billing").unwrap();
    assert!(renamed.path.ends_with("Billing"));
    assert_eq!(renamed.id, second.id, "id survives a rename");

    delete_space(&dir, Path::new(&renamed.path)).unwrap();
    let left = list_spaces(&dir).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].name, "Document System");
}

#[test]
fn space_paths_must_be_spaces_inside_the_spaces_folder() {
    let dir = spaces_dir("check");
    let space = create_space(&dir, "Real").unwrap();
    assert!(check_space(&dir, Path::new(&space.path)).is_ok());

    let outside = spaces_dir("check-outside");
    assert!(check_space(&dir, &outside).is_err());
    assert!(check_space(&dir, &dir).is_err());
    assert!(check_space(&dir, &dir.join("missing")).is_err());

    // A folder in the spaces folder without space.json is not a space.
    fs::create_dir_all(dir.join("Not-a-space")).unwrap();
    assert!(check_space(&dir, &dir.join("Not-a-space")).is_err());
}

#[test]
fn controllers_and_folders_load_in_order() {
    let dir = spaces_dir("tree");
    let space = PathBuf::from(create_space(&dir, "Docs").unwrap().path);

    let folders = create_controller(&space, "", "Folder management").unwrap();
    assert_eq!(folders, "Folder-management.json");
    create_controller(&space, "", "Document management").unwrap();
    let admin = create_folder(&space, "", "Admin tools").unwrap();
    assert_eq!(admin, "Admin-tools");
    let users = create_controller(&space, &admin, "Users").unwrap();
    assert_eq!(users, "Admin-tools/Users.json");

    // No root folder.json yet: sorted by name.
    let loaded = load_space(&space).unwrap();
    assert_eq!(
        names(&loaded.root),
        ["Admin tools/", "Document management", "Folder management"]
    );

    // An explicit order wins; unlisted items follow by name.
    let mut root = FolderFile::new("");
    root.order = vec!["Folder-management.json".into()];
    save_folder(&space, "", &root).unwrap();
    let loaded = load_space(&space).unwrap();
    assert_eq!(
        names(&loaded.root),
        ["Folder management", "Admin tools/", "Document management"]
    );

    // New items join the end of an existing order.
    create_controller(&space, "", "Audit").unwrap();
    let saved: FolderFile = read_json(&space.join("collections/folder.json")).unwrap();
    assert_eq!(saved.order, ["Folder-management.json", "Audit.json"]);

    // Order is now: Folder management, Audit, then the rest by name.
    let TreeNode::Folder(admin_node) = &load_space(&space).unwrap().root.children[2] else {
        panic!("expected the Admin tools folder");
    };
    assert_eq!(admin_node.name, "Admin tools");
    assert_eq!(names(admin_node), ["Users"]);
}

#[test]
fn requests_are_saved_in_their_controller() {
    let dir = spaces_dir("requests");
    let space = PathBuf::from(create_space(&dir, "Docs").unwrap().path);
    let path = create_controller(&space, "", "Folders").unwrap();

    let mut controller = ControllerFile::new("Folders");
    controller.requests = vec![request("b", "Create folder"), request("a", "List folders")];
    save_controller(&space, &path, &controller).unwrap();

    let TreeNode::Controller(node) = &load_space(&space).unwrap().root.children[0] else {
        panic!("expected a controller");
    };
    let order: Vec<&str> = node
        .controller
        .requests
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(order, ["Create folder", "List folders"]);

    assert!(save_controller(&space, "folder.json", &controller).is_err());
    assert!(save_controller(&space, "../space.json", &controller).is_err());
}

#[test]
fn rename_keeps_order_entries_and_handles_case_only_changes() {
    let dir = spaces_dir("rename");
    let space = PathBuf::from(create_space(&dir, "Docs").unwrap().path);
    save_folder(&space, "", &FolderFile::new("")).unwrap();
    let users = create_controller(&space, "", "users").unwrap();

    let renamed = rename_item(&space, &users, "Users").unwrap();
    assert_eq!(renamed, "Users.json");
    let renamed = rename_item(&space, &renamed, "User accounts").unwrap();
    assert_eq!(renamed, "User-accounts.json");

    let root: FolderFile = read_json(&space.join("collections/folder.json")).unwrap();
    assert_eq!(root.order, ["User-accounts.json"]);
    let controller: ControllerFile =
        read_json(&space.join("collections/User-accounts.json")).unwrap();
    assert_eq!(controller.name, "User accounts");

    let folder = create_folder(&space, "", "admin").unwrap();
    assert_eq!(rename_item(&space, &folder, "Admin").unwrap(), "Admin");
}

#[test]
fn move_between_folders_and_delete() {
    let dir = spaces_dir("move");
    let space = PathBuf::from(create_space(&dir, "Docs").unwrap().path);
    let admin = create_folder(&space, "", "Admin").unwrap();
    let nested = create_folder(&space, &admin, "Nested").unwrap();
    let users = create_controller(&space, "", "Users").unwrap();

    let moved = move_item(&space, &users, &admin).unwrap();
    assert_eq!(moved, "Admin/Users.json");
    let admin_folder: FolderFile = read_json(&space.join("collections/Admin/folder.json")).unwrap();
    assert_eq!(admin_folder.order, ["Nested", "Users.json"]);

    assert!(
        move_item(&space, &admin, &nested).is_err(),
        "not into itself"
    );

    delete_item(&space, &moved).unwrap();
    assert!(!space.join("collections/Admin/Users.json").exists());
    let admin_folder: FolderFile = read_json(&space.join("collections/Admin/folder.json")).unwrap();
    assert_eq!(admin_folder.order, ["Nested"]);
}

#[test]
fn unreadable_files_are_reported_not_dropped() {
    let dir = spaces_dir("problems");
    let space = PathBuf::from(create_space(&dir, "Docs").unwrap().path);
    create_controller(&space, "", "Good").unwrap();
    fs::write(space.join("collections/Broken.json"), "{ not json").unwrap();
    fs::write(space.join("collections/notes.txt"), "ignored").unwrap();

    let loaded = load_space(&space).unwrap();
    assert_eq!(names(&loaded.root), ["Good"]);
    assert_eq!(loaded.problems.len(), 1);
    assert!(loaded.problems[0].contains("Broken.json"));
    assert!(
        space.join("collections/Broken.json").exists(),
        "left untouched"
    );
}

#[test]
fn paths_cannot_leave_the_space() {
    let dir = spaces_dir("escape");
    let space = PathBuf::from(create_space(&dir, "Docs").unwrap().path);
    for bad in [
        "../space.json",
        "..",
        "a/../../x.json",
        "/etc/passwd",
        "C:\\x.json",
        "a//b",
    ] {
        assert!(create_controller(&space, bad, "X").is_err(), "{bad}");
        assert!(delete_item(&space, bad).is_err(), "{bad}");
    }
}
