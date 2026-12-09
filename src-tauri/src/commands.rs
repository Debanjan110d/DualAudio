use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::audio::audio_router::AudioRouter;
use crate::audio::audio_state::{EngineSettings, EngineTelemetry, OutputTargetConfig};
use crate::audio::device_manager::{DeviceSnapshot, enumerate_render_devices};
use crate::safety::{SafetyVerificationReport, SystemAudioSnapshot, capture_system_snapshot};

/// Managed application state shared safely across Tauri commands and event hooks.
pub struct AppState {
    pub router: Arc<Mutex<AudioRouter>>,
    pub watcher: Mutex<Option<crate::audio::device_manager::DeviceWatcher>>,
    pub minimize_to_tray: Arc<AtomicBool>,
    pub quit_requested: Arc<AtomicBool>,
}

/// Basic application and backend readiness metadata returned to the frontend.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub platform: String,
    pub engine_status: String,
    pub audio_routing_active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StopDuplicationResult {
    pub telemetry: EngineTelemetry,
    pub safety_report: Option<SafetyVerificationReport>,
}

/// Returns application metadata and current engine summary.
#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    let (engine_status, active) = if let Ok(mut guard) = state.router.lock() {
        let tel = guard.telemetry();
        let active = tel.status != crate::audio::audio_state::EngineStatus::Idle
            && tel.status != crate::audio::audio_state::EngineStatus::Error;
        (format!("{:?}", tel.status).to_lowercase(), active)
    } else {
        ("idle".to_string(), false)
    };

    AppInfo {
        name: "DualAudio".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        engine_status,
        audio_routing_active: active,
    }
}

/// Enumerates Windows playback endpoints without altering system configuration.
#[tauri::command]
pub fn list_audio_devices() -> Result<DeviceSnapshot, String> {
    enumerate_render_devices().map_err(|e| e.to_string())
}

/// Captures a read-only snapshot of Windows default audio endpoints for safety verification.
#[tauri::command]
pub fn get_system_safety_snapshot() -> Result<SystemAudioSnapshot, String> {
    capture_system_snapshot().map_err(|e| e.to_string())
}

/// Starts WASAPI loopback capture on the Windows default device and playback to selected secondary outputs.
#[tauri::command]
pub fn start_duplication(
    app: AppHandle,
    state: State<'_, AppState>,
    targets: Vec<OutputTargetConfig>,
    settings: Option<EngineSettings>,
) -> Result<EngineTelemetry, String> {
    if let Some(ref cfg) = settings {
        state
            .minimize_to_tray
            .store(cfg.minimize_to_tray, Ordering::Release);
    }
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    let telemetry = router.start(targets, settings).map_err(|e| e.to_string())?;
    let _ = app.emit("engine-status", &telemetry);
    Ok(telemetry)
}

/// Stops audio duplication and verifies Windows audio defaults remain unchanged.
#[tauri::command]
pub fn stop_duplication(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StopDuplicationResult, String> {
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    let safety_report = router.stop().map_err(|e| e.to_string())?;
    let telemetry = router.telemetry();
    let _ = app.emit("engine-status", &telemetry);
    Ok(StopDuplicationResult {
        telemetry,
        safety_report,
    })
}

/// Dynamically adds a secondary output while duplication is active.
#[tauri::command]
pub fn add_output_device(
    app: AppHandle,
    state: State<'_, AppState>,
    config: OutputTargetConfig,
) -> Result<EngineTelemetry, String> {
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    let telemetry = router.add_output(config).map_err(|e| e.to_string())?;
    let _ = app.emit("engine-status", &telemetry);
    Ok(telemetry)
}

/// Dynamically removes a secondary output while leaving other outputs running.
#[tauri::command]
pub fn remove_output_device(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: String,
) -> Result<EngineTelemetry, String> {
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    let telemetry = router
        .remove_output(&device_id)
        .map_err(|e| e.to_string())?;
    let _ = app.emit("engine-status", &telemetry);
    Ok(telemetry)
}

/// Updates individual secondary output volume (`0.0..=1.5`).
#[tauri::command]
pub fn set_output_volume(
    state: State<'_, AppState>,
    device_id: String,
    volume: f32,
) -> Result<(), String> {
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    router
        .set_output_volume(&device_id, volume)
        .map_err(|e| e.to_string())
}

/// Mutes or unmutes an individual secondary output device.
#[tauri::command]
pub fn set_output_mute(
    state: State<'_, AppState>,
    device_id: String,
    muted: bool,
) -> Result<(), String> {
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    router
        .set_output_mute(&device_id, muted)
        .map_err(|e| e.to_string())
}

/// Updates individual secondary output sync offset (`0..=500 ms`).
#[tauri::command]
pub fn set_output_delay(
    state: State<'_, AppState>,
    device_id: String,
    delay_ms: u32,
) -> Result<(), String> {
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    router
        .set_output_delay(&device_id, delay_ms)
        .map_err(|e| e.to_string())
}

/// Updates engine buffer, auto-reconnect, clock-drift, and tray behavior settings.
#[tauri::command]
pub fn update_engine_settings(
    state: State<'_, AppState>,
    settings: EngineSettings,
) -> Result<EngineSettings, String> {
    state
        .minimize_to_tray
        .store(settings.minimize_to_tray, Ordering::Release);
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    router
        .update_settings(settings.clone())
        .map_err(|e| e.to_string())?;
    Ok(settings)
}

/// Returns current engine telemetry snapshot.
#[tauri::command]
pub fn get_engine_status(state: State<'_, AppState>) -> Result<EngineTelemetry, String> {
    let mut router = state
        .router
        .lock()
        .map_err(|_| "Audio engine lock poisoned".to_string())?;
    Ok(router.telemetry())
}

/// Stops audio routing and exits DualAudio completely (releasing all background resources).
#[tauri::command]
pub fn quit_app(app: AppHandle, state: State<'_, AppState>) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_result_serializes_cleanly() {
        let res = StopDuplicationResult {
            telemetry: EngineTelemetry::default(),
            safety_report: Some(SafetyVerificationReport {
                unchanged: true,
                differences: Vec::new(),
            }),
        };
        let json = serde_json::to_string(&res).unwrap();
        assert!(json.contains("\"unchanged\":true"));
    }
}
