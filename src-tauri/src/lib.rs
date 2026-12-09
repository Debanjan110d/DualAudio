use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{Emitter, Manager, RunEvent};

use crate::audio::audio_router::AudioRouter;
use crate::audio::audio_state::EngineStatus;
use crate::audio::device_manager::{DeviceWatcher, enumerate_render_devices};
use crate::commands::AppState;

pub mod audio;
mod commands;
pub mod safety;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let router = Arc::new(Mutex::new(AudioRouter::new()));
    let telemetry_stop = Arc::new(AtomicBool::new(false));
    let telemetry_stop_bg = Arc::clone(&telemetry_stop);
    let router_bg = Arc::clone(&router);

    let app = tauri::Builder::default()
        .manage(AppState {
            router: Arc::clone(&router),
            watcher: Mutex::new(None),
        })
        .setup(move |app| {
            let app_handle_watch = app.handle().clone();
            let router_watch = Arc::clone(&router);

            match DeviceWatcher::start(move || {
                if let Ok(snapshot) = enumerate_render_devices() {
                    if let Ok(mut guard) = router_watch.lock() {
                        guard.handle_devices_changed(&snapshot);
                        let tel = guard.telemetry();
                        let _ = app_handle_watch.emit("engine-status", tel);
                    }
                    let _ = app_handle_watch.emit("devices-changed", snapshot);
                }
            }) {
                Ok(watcher) => {
                    let state = app.state::<AppState>();
                    if let Ok(mut guard) = state.watcher.lock() {
                        *guard = Some(watcher);
                    }
                }
                Err(err) => {
                    log::warn!("Audio device watcher failed to start: {err}");
                }
            }

            // Lightweight telemetry broadcaster: sleeps cleanly when Idle (no active polling work).
            let app_handle_tel = app.handle().clone();
            let _ = std::thread::Builder::new()
                .name("dualaudio-telemetry".to_string())
                .spawn(move || {
                    while !telemetry_stop_bg.load(Ordering::Acquire) {
                        std::thread::sleep(Duration::from_millis(250));
                        if telemetry_stop_bg.load(Ordering::Acquire) {
                            break;
                        }
                        let should_emit = if let Ok(mut guard) = router_bg.lock() {
                            let tel = guard.telemetry();
                            if tel.status != EngineStatus::Idle {
                                Some(tel)
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if let Some(tel) = should_emit {
                            let _ = app_handle_tel.emit("engine-status", tel);
                        }
                    }
                });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::list_audio_devices,
            commands::get_system_safety_snapshot,
            commands::start_duplication,
            commands::stop_duplication,
            commands::add_output_device,
            commands::remove_output_device,
            commands::set_output_volume,
            commands::set_output_mute,
            commands::set_output_delay,
            commands::update_engine_settings,
            commands::get_engine_status,
        ])
        .build(tauri::generate_context!())
        .expect("error while building DualAudio");

    app.run(move |app_handle, event| {
        if let RunEvent::Exit = event {
            telemetry_stop.store(true, Ordering::Release);
            let state = app_handle.state::<AppState>();
            if let Ok(mut guard) = state.router.lock() {
                let _ = guard.stop();
            }
            if let Ok(mut guard) = state.watcher.lock()
                && let Some(mut watcher) = guard.take()
            {
                watcher.stop();
            }
        }
    });
}
