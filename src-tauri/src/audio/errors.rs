use thiserror::Error;

/// Structured error type for DualAudio's Windows Core Audio / WASAPI engine.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Failed to initialize Windows COM audio subsystem: {0}")]
    ComInit(String),

    #[error("Failed to enumerate Windows audio devices: {0}")]
    Enumeration(String),

    #[error("Audio device not found or unavailable: {0}")]
    DeviceNotFound(String),

    #[error("Audio device '{0}' is disconnected or invalidated")]
    DeviceDisconnected(String),

    #[error("Cannot route audio back into the active Windows default playback device ({0})")]
    FeedbackLoopPrevented(String),

    #[error("No active Windows default playback device is available")]
    NoDefaultPlaybackDevice,

    #[error("Failed to initialize WASAPI loopback capture: {0}")]
    CaptureInit(String),

    #[error("WASAPI loopback capture stream interrupted: {0}")]
    CaptureStream(String),

    #[error("Failed to initialize WASAPI playback on '{device}': {reason}")]
    PlaybackInit { device: String, reason: String },

    #[error("WASAPI playback error on '{device}': {reason}")]
    PlaybackStream { device: String, reason: String },

    #[error("Audio format conversion or resampling error: {0}")]
    FormatConversion(String),

    #[error("Invalid audio engine configuration: {0}")]
    InvalidConfig(String),

    #[error("System safety check failed: {0}")]
    SafetyViolation(String),
}
