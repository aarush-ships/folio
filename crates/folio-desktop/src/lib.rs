//! Folio native shell. The whole UI is the Rust/WebAssembly `folio-ui` bundle;
//! this crate only hosts it and grants local save-dialog / file-write access.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!());
    if let Err(err) = result {
        eprintln!("Folio failed to start: {err}");
        std::process::exit(1);
    }
}
