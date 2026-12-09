use std::sync::Mutex;

use tauri::{Emitter, Manager, RunEvent};

use crate::audio::device_manager::{DeviceWatcher, enumerate_render_devices};

pub mod audio;
mod commands;
pub mod safety;

struct AppRuntimeState {
    watcher: Mutex<Option<DeviceWatcher>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(AppRuntimeState {
            watcher: Mutex::new(None),
        })
        .setup(|app| {
            let app_handle = app.handle().clone();
            match DeviceWatcher::start(move || {
                if let Ok(snapshot) = enumerate_render_devices() {
                    let _ = app_handle.emit("devices-changed", snapshot);
                }
            }) {
                Ok(watcher) => {
                    let state = app.state::<AppRuntimeState>();
                    if let Ok(mut guard) = state.watcher.lock() {
                        *guard = Some(watcher);
                    }
                }
                Err(err) => {
                    log::warn!("Audio device watcher failed to start: {err}");
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::list_audio_devices,
            commands::get_system_safety_snapshot
        ])
        .build(tauri::generate_context!())
        .expect("error while building DualAudio");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            let state = app_handle.state::<AppRuntimeState>();
            if let Ok(mut guard) = state.watcher.lock()
                && let Some(mut watcher) = guard.take()
            {
                watcher.stop();
            }
        }
    });
}
