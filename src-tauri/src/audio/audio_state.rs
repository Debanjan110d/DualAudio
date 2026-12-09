use serde::{Deserialize, Serialize};

use crate::audio::errors::AudioError;

/// Top-level lifecycle state of the DualAudio routing engine.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EngineStatus {
    Idle,
    Initializing,
    CapturingAudio,
    Playing,
    DeviceDisconnected,
    Reconnecting,
    Error,
}

/// Lifecycle state of an individual secondary output pipeline.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OutputPlaybackStatus {
    Pending,
    Buffering,
    Playing,
    DeviceDisconnected,
    Reconnecting,
    Error,
}

fn default_true() -> bool {
    true
}

/// User-adjustable engine settings persisted in memory / UI state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EngineSettings {
    /// Target jitter buffer duration per secondary output in milliseconds (20..=250).
    pub buffer_ms: u32,
    /// Automatically re-attach a disconnected secondary output when Windows marks it Active again.
    pub auto_reconnect: bool,
    /// Enable gentle clock-drift compensation using buffer fill feedback.
    pub drift_compensation: bool,
    /// Keep DualAudio running in the Windows system tray when the window is closed.
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            buffer_ms: 60,
            auto_reconnect: true,
            drift_compensation: true,
            minimize_to_tray: true,
        }
    }
}

impl EngineSettings {
    pub fn validate(&self) -> Result<(), AudioError> {
        if !(20..=250).contains(&self.buffer_ms) {
            return Err(AudioError::InvalidConfig(format!(
                "buffer_ms ({}) must be between 20 and 250 ms",
                self.buffer_ms
            )));
        }
        Ok(())
    }
}

/// Configuration for one selected secondary output device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutputTargetConfig {
    pub device_id: String,
    pub volume: f32,
    pub muted: bool,
    pub delay_ms: u32,
}

impl OutputTargetConfig {
    pub fn validate(&self) -> Result<(), AudioError> {
        if self.device_id.trim().is_empty() {
            return Err(AudioError::InvalidConfig(
                "Output device_id cannot be empty".to_string(),
            ));
        }
        if !self.volume.is_finite() || !(0.0..=1.5).contains(&self.volume) {
            return Err(AudioError::InvalidConfig(format!(
                "Volume ({}) must be finite and within 0.0..=1.5",
                self.volume
            )));
        }
        if self.delay_ms > 500 {
            return Err(AudioError::InvalidConfig(format!(
                "Sync delay ({} ms) cannot exceed 500 ms",
                self.delay_ms
            )));
        }
        Ok(())
    }
}

/// Runtime telemetry reported for one secondary output stream.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutputDeviceRuntimeState {
    pub device_id: String,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub delay_ms: u32,
    pub status: OutputPlaybackStatus,
    pub sample_rate: u32,
    pub channels: u16,
    pub buffer_fill_percent: f32,
    pub drift_ppm: f32,
    pub underruns: u64,
    pub overruns: u64,
    pub estimated_latency_ms: f32,
    pub last_error: Option<String>,
}

/// Complete live telemetry snapshot emitted to the frontend (never contains raw audio samples).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EngineTelemetry {
    pub status: EngineStatus,
    pub primary_device_id: Option<String>,
    pub primary_device_name: Option<String>,
    pub capture_sample_rate: u32,
    pub capture_channels: u16,
    pub capture_frames_total: u64,
    pub capture_discontinuities: u64,
    pub capture_rms_db: f32,
    pub capture_signal_active: bool,
    pub outputs: Vec<OutputDeviceRuntimeState>,
    pub safety_verified: Option<bool>,
    pub last_error: Option<String>,
}

impl Default for EngineTelemetry {
    fn default() -> Self {
        Self {
            status: EngineStatus::Idle,
            primary_device_id: None,
            primary_device_name: None,
            capture_sample_rate: 0,
            capture_channels: 0,
            capture_frames_total: 0,
            capture_discontinuities: 0,
            capture_rms_db: -96.0,
            capture_signal_active: false,
            outputs: Vec::new(),
            safety_verified: None,
            last_error: None,
        }
    }
}

/// Validates allowed engine lifecycle transitions.
pub fn can_transition(from: EngineStatus, to: EngineStatus) -> bool {
    match (from, to) {
        (a, b) if a == b => true,
        (EngineStatus::Idle, EngineStatus::Initializing) => true,
        (EngineStatus::Initializing, EngineStatus::CapturingAudio) => true,
        (EngineStatus::Initializing, EngineStatus::Playing) => true,
        (EngineStatus::Initializing, EngineStatus::Error) => true,
        (EngineStatus::Initializing, EngineStatus::Idle) => true,
        (EngineStatus::CapturingAudio, EngineStatus::Playing) => true,
        (EngineStatus::CapturingAudio, EngineStatus::DeviceDisconnected) => true,
        (EngineStatus::CapturingAudio, EngineStatus::Error) => true,
        (EngineStatus::CapturingAudio, EngineStatus::Idle) => true,
        (EngineStatus::Playing, EngineStatus::DeviceDisconnected) => true,
        (EngineStatus::Playing, EngineStatus::Reconnecting) => true,
        (EngineStatus::Playing, EngineStatus::Error) => true,
        (EngineStatus::Playing, EngineStatus::Idle) => true,
        (EngineStatus::DeviceDisconnected, EngineStatus::Reconnecting) => true,
        (EngineStatus::DeviceDisconnected, EngineStatus::Playing) => true,
        (EngineStatus::DeviceDisconnected, EngineStatus::Error) => true,
        (EngineStatus::DeviceDisconnected, EngineStatus::Idle) => true,
        (EngineStatus::Reconnecting, EngineStatus::Playing) => true,
        (EngineStatus::Reconnecting, EngineStatus::DeviceDisconnected) => true,
        (EngineStatus::Reconnecting, EngineStatus::Error) => true,
        (EngineStatus::Reconnecting, EngineStatus::Idle) => true,
        (EngineStatus::Error, EngineStatus::Initializing) => true,
        (EngineStatus::Error, EngineStatus::Idle) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_settings_and_output_target_bounds() {
        assert!(EngineSettings::default().validate().is_ok());
        assert!(
            EngineSettings {
                buffer_ms: 10,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            EngineSettings {
                buffer_ms: 300,
                ..Default::default()
            }
            .validate()
            .is_err()
        );

        let valid_target = OutputTargetConfig {
            device_id: "dev-2".to_string(),
            volume: 1.0,
            muted: false,
            delay_ms: 40,
        };
        assert!(valid_target.validate().is_ok());

        assert!(
            OutputTargetConfig {
                volume: 2.5,
                ..valid_target.clone()
            }
            .validate()
            .is_err()
        );
        assert!(
            OutputTargetConfig {
                delay_ms: 600,
                ..valid_target
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn enforces_engine_state_transitions() {
        assert!(can_transition(
            EngineStatus::Idle,
            EngineStatus::Initializing
        ));
        assert!(can_transition(
            EngineStatus::Initializing,
            EngineStatus::Playing
        ));
        assert!(can_transition(EngineStatus::Playing, EngineStatus::Idle));
        assert!(!can_transition(EngineStatus::Idle, EngineStatus::Playing));
    }
}
