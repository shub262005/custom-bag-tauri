mod backend;
mod backup;
mod config;
mod job_object;
mod lifecycle;
mod paths;
mod postgres;

use lifecycle::{
    create_backup, delete_backup, export_backup_file, get_backend_url, get_setup_token,
    get_startup_state, list_backups, open_backups_folder, open_logs_folder, restore_backup,
    restore_backup_from_path, retry_startup, spawn_startup, stop_children, ManagedAppState,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{Manager, RunEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let managed_state = ManagedAppState::new();
    let runtime_for_setup = Arc::clone(&managed_state.runtime);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(managed_state)
        .invoke_handler(tauri::generate_handler![
            get_startup_state,
            get_backend_url,
            get_setup_token,
            retry_startup,
            open_logs_folder,
            open_backups_folder,
            list_backups,
            create_backup,
            restore_backup,
            restore_backup_from_path,
            delete_backup,
            export_backup_file,
        ])
        .setup(move |app| {
            spawn_startup(app.handle().clone(), Arc::clone(&runtime_for_setup));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Roopam Bag Mall desktop application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { .. } | RunEvent::Exit = event {
            let state = app_handle.state::<ManagedAppState>();
            if !state.shutdown_started.swap(true, Ordering::SeqCst) {
                stop_children(&state.runtime);
            }
        }
    });
}
