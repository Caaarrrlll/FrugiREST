pub mod http;
pub mod model;
pub mod names;
pub mod spaces;
pub mod storage;
pub mod stream;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::http::SendSpec;
use crate::model::{ControllerFile, FolderFile, SettingsFile};
use crate::spaces::{LoadedSpace, SpaceSummary};
use crate::stream::StreamEvent;

// ---- Requests ----

/// Cancel flags of the requests in flight, by the id the UI gave them.
#[derive(Default)]
struct Running(Mutex<HashMap<u32, Arc<AtomicBool>>>);

/// Starts a request on its own thread and returns at once. Events arrive in batches on
/// `on_event`; the last one is always `End`.
#[tauri::command]
fn send_request(
    app: AppHandle,
    running: State<'_, Running>,
    id: u32,
    spec: SendSpec,
    on_event: Channel<Vec<StreamEvent>>,
) {
    let cancel = Arc::new(AtomicBool::new(false));
    running.0.lock().unwrap().insert(id, cancel.clone());

    std::thread::spawn(move || {
        http::run_request(&spec, &cancel, &mut |batch| on_event.send(batch).is_ok());
        app.state::<Running>().0.lock().unwrap().remove(&id);
    });
}

/// Asks a running request to stop. Returns false when it had already finished.
#[tauri::command]
fn cancel_request(running: State<'_, Running>, id: u32) -> bool {
    match running.0.lock().unwrap().get(&id) {
        Some(cancel) => {
            cancel.store(true, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

// ---- Folders ----

/// For tests and development only: keeps both folders below this one (`spaces`, `app`), so
/// a test run never touches the user's real spaces or settings.
const DATA_DIR_OVERRIDE: &str = "FRUGIREST_DATA_DIR";

/// Where new spaces go: `<Documents>/FrugiREST/spaces`. Configurable with the settings page.
fn spaces_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os(DATA_DIR_OVERRIDE) {
        return Ok(PathBuf::from(dir).join("spaces"));
    }
    let documents = app
        .path()
        .document_dir()
        .map_err(|error| error.to_string())?;
    Ok(documents.join("FrugiREST").join("spaces"))
}

/// The app folder: `%LOCALAPPDATA%\FrugiREST` (or the OS equivalent).
fn app_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os(DATA_DIR_OVERRIDE) {
        return Ok(PathBuf::from(dir).join("app"));
    }
    let local = app
        .path()
        .local_data_dir()
        .map_err(|error| error.to_string())?;
    Ok(local.join("FrugiREST"))
}

fn read_settings(app: &AppHandle) -> SettingsFile {
    app_dir(app)
        .and_then(|dir| storage::read_json(&dir.join("settings.json")))
        .unwrap_or_default()
}

fn write_settings(app: &AppHandle, settings: &SettingsFile) -> Result<(), String> {
    let dir = app_dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    storage::write_json(&dir.join("settings.json"), settings)
}

/// A space path from the UI, checked to be a space in the spaces folder.
fn space(app: &AppHandle, path: &str) -> Result<PathBuf, String> {
    spaces::check_space(&spaces_dir(app)?, Path::new(path))
}

// ---- Spaces ----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SpaceList {
    spaces_folder: String,
    spaces: Vec<SpaceSummary>,
    last_space: Option<String>,
}

#[tauri::command(async)]
fn list_spaces(app: AppHandle) -> Result<SpaceList, String> {
    let dir = spaces_dir(&app)?;
    Ok(SpaceList {
        spaces: spaces::list_spaces(&dir)?,
        spaces_folder: dir.display().to_string(),
        last_space: read_settings(&app).last_space,
    })
}

#[tauri::command(async)]
fn create_space(app: AppHandle, name: String) -> Result<SpaceSummary, String> {
    spaces::create_space(&spaces_dir(&app)?, &name)
}

#[tauri::command(async)]
fn rename_space(app: AppHandle, path: String, name: String) -> Result<SpaceSummary, String> {
    spaces::rename_space(&spaces_dir(&app)?, Path::new(&path), &name)
}

#[tauri::command(async)]
fn delete_space(app: AppHandle, path: String) -> Result<(), String> {
    spaces::delete_space(&spaces_dir(&app)?, Path::new(&path))
}

/// Loads a whole space and remembers it as the one to reopen on start.
#[tauri::command(async)]
fn open_space(app: AppHandle, path: String) -> Result<LoadedSpace, String> {
    let dir = space(&app, &path)?;
    let loaded = spaces::load_space(&dir)?;

    let mut settings = read_settings(&app);
    if settings.last_space.as_deref() != Some(path.as_str()) {
        settings.last_space = Some(path);
        write_settings(&app, &settings)?;
    }
    Ok(loaded)
}

// ---- Collection items (paths relative to the space's collections folder) ----

#[tauri::command(async)]
fn save_controller(
    app: AppHandle,
    space_path: String,
    path: String,
    controller: ControllerFile,
) -> Result<(), String> {
    spaces::save_controller(&space(&app, &space_path)?, &path, &controller)
}

#[tauri::command(async)]
fn save_folder(
    app: AppHandle,
    space_path: String,
    path: String,
    folder: FolderFile,
) -> Result<(), String> {
    spaces::save_folder(&space(&app, &space_path)?, &path, &folder)
}

#[tauri::command(async)]
fn create_controller(
    app: AppHandle,
    space_path: String,
    folder: String,
    name: String,
) -> Result<String, String> {
    spaces::create_controller(&space(&app, &space_path)?, &folder, &name)
}

#[tauri::command(async)]
fn create_folder(
    app: AppHandle,
    space_path: String,
    parent: String,
    name: String,
) -> Result<String, String> {
    spaces::create_folder(&space(&app, &space_path)?, &parent, &name)
}

#[tauri::command(async)]
fn rename_item(
    app: AppHandle,
    space_path: String,
    path: String,
    name: String,
) -> Result<String, String> {
    spaces::rename_item(&space(&app, &space_path)?, &path, &name)
}

#[tauri::command(async)]
fn move_item(
    app: AppHandle,
    space_path: String,
    path: String,
    to_folder: String,
) -> Result<String, String> {
    spaces::move_item(&space(&app, &space_path)?, &path, &to_folder)
}

#[tauri::command(async)]
fn delete_item(app: AppHandle, space_path: String, path: String) -> Result<(), String> {
    spaces::delete_item(&space(&app, &space_path)?, &path)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Running::default())
        .invoke_handler(tauri::generate_handler![
            send_request,
            cancel_request,
            list_spaces,
            create_space,
            rename_space,
            delete_space,
            open_space,
            save_controller,
            save_folder,
            create_controller,
            create_folder,
            rename_item,
            move_item,
            delete_item,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FrugiREST");
}
