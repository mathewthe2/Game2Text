#[tauri::command]
fn ping() -> String {
    "Hello from the Game2Text Rust backend.".to_string()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ping])
        .run(tauri::generate_context!())
        .expect("error while running Game2Text");
}
