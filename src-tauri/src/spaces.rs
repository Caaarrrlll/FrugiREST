//! Spaces and their collections on disk (see docs/file-formats.md).
//!
//! Plain functions on paths, so they can be tested without the app. Item paths inside a space
//! are relative to its `collections` folder and use `/`, e.g. `Admin/Users.json`; every one is
//! checked to stay inside the space. Deleting moves things to the system's recycle bin.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::model::{ControllerFile, FolderFile, SCHEMA_VERSION, SpaceFile};
use crate::names::{file_stem, free_path};
use crate::storage::{read_json, write_json};

const SPACE_FILE: &str = "space.json";
const FOLDER_FILE: &str = "folder.json";
const COLLECTIONS: &str = "collections";
const ENVIRONMENTS: &str = "environments";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceSummary {
    pub id: String,
    pub name: String,
    pub path: String,
}

/// A whole space, read in one go.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedSpace {
    pub path: String,
    pub space: SpaceFile,
    pub root: FolderNode,
    /// Files that could not be read, with the reason. They are left untouched on disk.
    pub problems: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderNode {
    /// Relative path; empty for the collections root.
    pub path: String,
    /// Display name: `folder.json`'s name, else the folder's own name.
    pub name: String,
    /// `folder.json`, or an empty one when the folder has none.
    pub folder: FolderFile,
    pub children: Vec<TreeNode>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TreeNode {
    Folder(FolderNode),
    Controller(ControllerNode),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerNode {
    pub path: String,
    pub controller: ControllerFile,
}

// ---- Spaces ----

/// Every space in `spaces_dir` (folders with a readable `space.json`), sorted by name.
pub fn list_spaces(spaces_dir: &Path) -> Result<Vec<SpaceSummary>, String> {
    fs::create_dir_all(spaces_dir).map_err(|error| io_error(spaces_dir, error))?;
    let entries = fs::read_dir(spaces_dir).map_err(|error| io_error(spaces_dir, error))?;

    let mut spaces = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(space) = read_json::<SpaceFile>(&path.join(SPACE_FILE)) {
            spaces.push(SpaceSummary {
                id: space.id,
                name: space.name,
                path: path.display().to_string(),
            });
        }
    }
    spaces.sort_by_key(|space| space.name.to_lowercase());
    Ok(spaces)
}

pub fn create_space(spaces_dir: &Path, name: &str) -> Result<SpaceSummary, String> {
    let name = required_name(name)?;
    fs::create_dir_all(spaces_dir).map_err(|error| io_error(spaces_dir, error))?;
    let dir = free_path(spaces_dir, &file_stem(name), "", None);

    for sub in [COLLECTIONS, ENVIRONMENTS] {
        let path = dir.join(sub);
        fs::create_dir_all(&path).map_err(|error| io_error(&path, error))?;
    }
    let space = SpaceFile {
        schema_version: SCHEMA_VERSION,
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        default_environment: None,
        globals: Vec::new(),
    };
    write_json(&dir.join(SPACE_FILE), &space)?;

    Ok(SpaceSummary {
        id: space.id,
        name: space.name,
        path: dir.display().to_string(),
    })
}

/// Renames a space and its folder. Local values stay linked: they are keyed by the space id.
pub fn rename_space(spaces_dir: &Path, path: &Path, name: &str) -> Result<SpaceSummary, String> {
    let name = required_name(name)?;
    let path = check_space(spaces_dir, path)?;
    let mut space: SpaceFile = read_json(&path.join(SPACE_FILE))?;
    space.name = name.to_string();
    write_json(&path.join(SPACE_FILE), &space)?;

    let target = free_path(spaces_dir, &file_stem(name), "", Some(&path));
    if target != path {
        fs::rename(&path, &target).map_err(|error| io_error(&path, error))?;
    }
    Ok(SpaceSummary {
        id: space.id,
        name: space.name,
        path: target.display().to_string(),
    })
}

/// Moves a whole space to the recycle bin.
pub fn delete_space(spaces_dir: &Path, path: &Path) -> Result<(), String> {
    let path = check_space(spaces_dir, path)?;
    trash::delete(&path).map_err(|error| format!("cannot delete {}: {error}", path.display()))
}

/// A space folder from the UI must be directly inside `spaces_dir` and contain `space.json`,
/// so a request from the webview can never point the backend at other folders.
pub fn check_space(spaces_dir: &Path, path: &Path) -> Result<PathBuf, String> {
    let inside = fs::canonicalize(spaces_dir)
        .ok()
        .zip(fs::canonicalize(path).ok())
        .is_some_and(|(root, space)| space.parent() == Some(root.as_path()));
    if !inside || !path.join(SPACE_FILE).is_file() {
        return Err(format!(
            "{} is not a space in {}",
            path.display(),
            spaces_dir.display()
        ));
    }
    Ok(path.to_path_buf())
}

// ---- Loading ----

pub fn load_space(space_dir: &Path) -> Result<LoadedSpace, String> {
    let space: SpaceFile = read_json(&space_dir.join(SPACE_FILE))?;
    let collections = space_dir.join(COLLECTIONS);
    fs::create_dir_all(&collections).map_err(|error| io_error(&collections, error))?;

    let mut problems = Vec::new();
    let root = load_folder(&collections, "", &mut problems);
    Ok(LoadedSpace {
        path: space_dir.display().to_string(),
        space,
        root,
        problems,
    })
}

fn load_folder(dir: &Path, relative: &str, problems: &mut Vec<String>) -> FolderNode {
    let folder_file = dir.join(FOLDER_FILE);
    let folder = if folder_file.is_file() {
        read_json(&folder_file).unwrap_or_else(|error| {
            problems.push(error);
            FolderFile::new("")
        })
    } else {
        FolderFile::new("")
    };

    let mut children = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let child = join_relative(relative, &file_name);

        if kind.is_dir() {
            // is_dir() is false for symlinks, so links can't make the tree loop.
            children.push(TreeNode::Folder(load_folder(
                &entry.path(),
                &child,
                problems,
            )));
        } else if kind.is_file() && file_name.ends_with(".json") && file_name != FOLDER_FILE {
            match read_json::<ControllerFile>(&entry.path()) {
                Ok(controller) => children.push(TreeNode::Controller(ControllerNode {
                    path: child,
                    controller,
                })),
                Err(error) => problems.push(error),
            }
        }
    }

    // Listed children first, in `order`; the rest after, by name.
    children.sort_by_key(|child| {
        let file_name = last_part(child_path(child)).to_string();
        let position = folder.order.iter().position(|name| *name == file_name);
        (position.unwrap_or(usize::MAX), file_name.to_lowercase())
    });

    let name = if folder.name.is_empty() {
        last_part(relative).to_string()
    } else {
        folder.name.clone()
    };
    FolderNode {
        path: relative.to_string(),
        name,
        folder,
        children,
    }
}

fn child_path(node: &TreeNode) -> &str {
    match node {
        TreeNode::Folder(folder) => &folder.path,
        TreeNode::Controller(controller) => &controller.path,
    }
}

// ---- Saving and changing items ----

/// Writes a controller file (all its requests). Used for every request edit.
pub fn save_controller(
    space_dir: &Path,
    relative: &str,
    controller: &ControllerFile,
) -> Result<(), String> {
    let path = item_path(space_dir, relative)?;
    if !is_controller_name(last_part(relative)) {
        return Err(format!("{relative} is not a controller file"));
    }
    write_json(&path, controller)
}

/// Writes a folder's `folder.json` (name, order, shared headers and auth).
pub fn save_folder(space_dir: &Path, relative: &str, folder: &FolderFile) -> Result<(), String> {
    let dir = folder_path(space_dir, relative)?;
    write_json(&dir.join(FOLDER_FILE), folder)
}

/// Creates an empty controller in a folder; returns its path.
pub fn create_controller(space_dir: &Path, folder: &str, name: &str) -> Result<String, String> {
    let name = required_name(name)?;
    let dir = folder_path(space_dir, folder)?;
    let path = free_path(&dir, &file_stem(name), ".json", None);
    write_json(&path, &ControllerFile::new(name))?;
    added_to_folder(&dir, &path)?;
    Ok(join_relative(folder, last_part_of(&path)))
}

/// Creates a grouping folder; returns its path.
pub fn create_folder(space_dir: &Path, parent: &str, name: &str) -> Result<String, String> {
    let name = required_name(name)?;
    let dir = folder_path(space_dir, parent)?;
    let path = free_path(&dir, &file_stem(name), "", None);
    fs::create_dir(&path).map_err(|error| io_error(&path, error))?;
    write_json(&path.join(FOLDER_FILE), &FolderFile::new(name))?;
    added_to_folder(&dir, &path)?;
    Ok(join_relative(parent, last_part_of(&path)))
}

/// Renames a controller or folder (display name and file name); returns the new path.
pub fn rename_item(space_dir: &Path, relative: &str, name: &str) -> Result<String, String> {
    let name = required_name(name)?;
    let path = item_path(space_dir, relative)?;
    let dir = path.parent().unwrap_or(space_dir).to_path_buf();

    let target = if path.is_dir() {
        let folder_file = path.join(FOLDER_FILE);
        let mut folder: FolderFile = if folder_file.is_file() {
            read_json(&folder_file)?
        } else {
            FolderFile::new("")
        };
        folder.name = name.to_string();
        write_json(&folder_file, &folder)?;
        free_path(&dir, &file_stem(name), "", Some(&path))
    } else {
        let mut controller: ControllerFile = read_json(&path)?;
        controller.name = name.to_string();
        write_json(&path, &controller)?;
        free_path(&dir, &file_stem(name), ".json", Some(&path))
    };

    if target != path {
        fs::rename(&path, &target).map_err(|error| io_error(&path, error))?;
        renamed_in_folder(&dir, last_part(relative), Some(last_part_of(&target)))?;
    }
    Ok(join_relative(parent_part(relative), last_part_of(&target)))
}

/// Moves a controller or folder into another folder (at the end); returns the new path.
pub fn move_item(space_dir: &Path, relative: &str, to_folder: &str) -> Result<String, String> {
    let path = item_path(space_dir, relative)?;
    let to_dir = folder_path(space_dir, to_folder)?;
    if to_folder == relative || to_folder.starts_with(&format!("{relative}/")) {
        return Err("a folder can't be moved into itself".to_string());
    }
    let from_dir = path.parent().unwrap_or(space_dir).to_path_buf();
    if from_dir == to_dir {
        return Ok(relative.to_string());
    }

    let file_name = last_part(relative);
    let (stem, extension) = match file_name.strip_suffix(".json") {
        Some(stem) if path.is_file() => (stem, ".json"),
        _ => (file_name, ""),
    };
    let target = free_path(&to_dir, stem, extension, None);
    fs::rename(&path, &target).map_err(|error| io_error(&path, error))?;

    renamed_in_folder(&from_dir, file_name, None)?;
    added_to_folder(&to_dir, &target)?;
    Ok(join_relative(to_folder, last_part_of(&target)))
}

/// Moves a controller or folder to the recycle bin.
pub fn delete_item(space_dir: &Path, relative: &str) -> Result<(), String> {
    let path = item_path(space_dir, relative)?;
    let dir = path.parent().unwrap_or(space_dir).to_path_buf();
    trash::delete(&path).map_err(|error| format!("cannot delete {relative}: {error}"))?;
    renamed_in_folder(&dir, last_part(relative), None)
}

// ---- folder.json order upkeep ----

/// Adds a new child at the end of the folder's order, when the folder has one.
fn added_to_folder(dir: &Path, child: &Path) -> Result<(), String> {
    let folder_file = dir.join(FOLDER_FILE);
    if !folder_file.is_file() {
        return Ok(());
    }
    let mut folder: FolderFile = read_json(&folder_file)?;
    folder.order.push(last_part_of(child).to_string());
    write_json(&folder_file, &folder)
}

/// Renames (`Some`) or removes (`None`) a child in the folder's order.
fn renamed_in_folder(dir: &Path, old: &str, new: Option<&str>) -> Result<(), String> {
    let folder_file = dir.join(FOLDER_FILE);
    if !folder_file.is_file() {
        return Ok(());
    }
    let mut folder: FolderFile = read_json(&folder_file)?;
    match new {
        Some(new) => folder
            .order
            .iter_mut()
            .filter(|name| *name == old)
            .for_each(|name| *name = new.to_string()),
        None => folder.order.retain(|name| name != old),
    }
    write_json(&folder_file, &folder)
}

// ---- Paths ----

/// `<space>/collections/<relative>`, refusing anything that could leave the space: absolute
/// paths, `..`, drive prefixes, empty parts. The item must exist.
fn item_path(space_dir: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.is_empty() {
        return Err("no item given".to_string());
    }
    let path = inside(space_dir, relative)?;
    if !path.exists() {
        return Err(format!("{relative} does not exist"));
    }
    Ok(path)
}

/// Like `item_path`, for a folder; empty means the collections root.
fn folder_path(space_dir: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = inside(space_dir, relative)?;
    if !path.is_dir() {
        return Err(format!("folder {relative:?} does not exist"));
    }
    Ok(path)
}

fn inside(space_dir: &Path, relative: &str) -> Result<PathBuf, String> {
    let mut path = space_dir.join(COLLECTIONS);
    if relative.is_empty() {
        return Ok(path);
    }
    for part in relative.split('/') {
        let mut components = Path::new(part).components();
        let single_normal =
            matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none();
        if part.is_empty() || part.contains('\\') || !single_normal {
            return Err(format!("invalid path {relative:?}"));
        }
        path.push(part);
    }
    Ok(path)
}

fn is_controller_name(file_name: &str) -> bool {
    file_name.ends_with(".json") && file_name != FOLDER_FILE
}

fn join_relative(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

fn last_part(relative: &str) -> &str {
    relative.rsplit('/').next().unwrap_or(relative)
}

fn parent_part(relative: &str) -> &str {
    relative.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn last_part_of(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
}

fn required_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        Err("a name is required".to_string())
    } else {
        Ok(name)
    }
}

fn io_error(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}
