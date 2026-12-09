use serde::Serialize;

use crate::audio::device_manager::{DeviceSnapshot, enumerate_render_devices};
use crate::safety::{SystemAudioSnapshot, capture_system_snapshot};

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

/// Returns application metadata and verifies Rust IPC connectivity.
#[tauri::command]
pub fn get_app_info() -> AppInfo {
    AppInfo {
        name: "DualAudio".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        engine_status: "idle".to_string(),
        audio_routing_active: false,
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

#[cfg(test)]
mod tests {
    use super::get_app_info;

    #[test]
    fn app_info_reports_idle_state() {
        let info = get_app_info();
        assert_eq!(info.name, "DualAudio");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.engine_status, "idle");
        assert!(!info.audio_routing_active);
    }
}
