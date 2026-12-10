pub mod http;
pub mod model;
pub mod storage;
pub mod stream;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::http::SendSpec;
use crate::stream::StreamEvent;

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Running::default())
        .invoke_handler(tauri::generate_handler![send_request, cancel_request])
        .run(tauri::generate_context!())
        .expect("error while running FrugiREST");
}
