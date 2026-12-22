//! The Android app: a window onto `mobile/ui`, and the two calls its screens make to the engine.

use std::sync::Arc;

use lorewright_mobile::{GitHub, Phone};
use tauri::{Manager, State, ipc::Response};

type Engine<'a> = State<'a, Arc<Phone>>;

/// Off the window's thread: a call may wait for the network.
async fn wait<T: Send + 'static>(
    phone: &Engine<'_>,
    f: impl FnOnce(&Phone) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let phone = Arc::clone(phone);
    tauri::async_runtime::spawn_blocking(move || f(&phone))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn call(phone: Engine<'_>, name: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    wait(&phone, move |p| p.call(&name, &args)).await
}

#[tauri::command]
async fn image(phone: Engine<'_>, name: String) -> Result<Response, String> {
    wait(&phone, move |p| p.image(&name)).await.map(Response::new)
}

/// Back on the first screen: close the app.
#[tauri::command]
fn leave(app: tauri::AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(Arc::new(Phone::new(dir, GitHub::default())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, image, leave])
        .run(tauri::generate_context!())
        .expect("the app's window opens");
}
