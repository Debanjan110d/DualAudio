use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

use crate::audio::audio_router::AudioRouter;
use crate::audio::audio_state::EngineStatus;
use crate::audio::device_manager::{DeviceWatcher, enumerate_render_devices};
use crate::commands::AppState;

pub mod audio;
mod commands;
pub mod safety;

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn shutdown_and_exit(app: &AppHandle, telemetry_stop: &AtomicBool) {
    telemetry_stop.store(true, Ordering::Release);
    let state = app.state::<AppState>();
    state.quit_requested.store(true, Ordering::Release);
    if let Ok(mut guard) = state.router.lock() {
        let _ = guard.stop();
    }
    if let Ok(mut guard) = state.watcher.lock()
        && let Some(mut watcher) = guard.take()
    {
        watcher.stop();
    }
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let router = Arc::new(Mutex::new(AudioRouter::new()));
    let telemetry_stop = Arc::new(AtomicBool::new(false));
    let telemetry_stop_bg = Arc::clone(&telemetry_stop);
    let telemetry_stop_menu = Arc::clone(&telemetry_stop);
    let telemetry_stop_exit = Arc::clone(&telemetry_stop);
    let minimize_to_tray = Arc::new(AtomicBool::new(true));
    let quit_requested = Arc::new(AtomicBool::new(false));
    let router_bg = Arc::clone(&router);

    let app = tauri::Builder::default()
        .manage(AppState {
            router: Arc::clone(&router),
            watcher: Mutex::new(None),
            minimize_to_tray: Arc::clone(&minimize_to_tray),
            quit_requested: Arc::clone(&quit_requested),
        })
        .setup(move |app| {
            let show_item =
                MenuItem::with_id(app, "tray_show", "Show DualAudio", true, None::<&str>)?;
            let stop_item = MenuItem::with_id(
                app,
                "tray_stop",
                "Stop Audio Duplication",
                true,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItem::with_id(app, "tray_quit", "Quit DualAudio", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &stop_item, &sep, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("dualaudio-tray")
                .menu(&tray_menu)
                .tooltip("DualAudio")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app_handle, event| match event.id().as_ref() {
                    "tray_show" => show_main_window(app_handle),
                    "tray_stop" => {
                        let state = app_handle.state::<AppState>();
                        if let Ok(mut guard) = state.router.lock() {
                            let _ = guard.stop();
                            let tel = guard.telemetry();
                            let _ = app_handle.emit("engine-status", tel);
                        }
                    }
                    "tray_quit" => shutdown_and_exit(app_handle, &telemetry_stop_menu),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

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
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let should_hide = state.minimize_to_tray.load(Ordering::Acquire)
                    && !state.quit_requested.load(Ordering::Acquire);
                if should_hide {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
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
            commands::quit_app,
        ])
        .build(tauri::generate_context!())
        .expect("error while building DualAudio");

    app.run(move |app_handle, event| {
        if let RunEvent::Exit = event {
            telemetry_stop_exit.store(true, Ordering::Release);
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
