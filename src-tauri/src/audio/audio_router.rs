use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::audio::audio_buffer::{FrameRingProducer, RingBufferStats, create_frame_ring_buffer};
use crate::audio::audio_state::{
    EngineSettings, EngineStatus, EngineTelemetry, OutputDeviceRuntimeState, OutputPlaybackStatus,
    OutputTargetConfig,
};
use crate::audio::capture::{CaptureTelemetry, LoopbackCaptureSession};
use crate::audio::device_manager::{
    AudioDeviceInfo, DeviceConnectionState, DeviceSnapshot, enumerate_render_devices,
};
use crate::audio::errors::AudioError;
use crate::audio::playback::{OutputControlBlock, OutputPlaybackWorker};
use crate::safety::{
    SafetyVerificationReport, SystemAudioSnapshot, capture_system_snapshot,
    verify_snapshots_unchanged,
};

struct ActiveOutputEntry {
    config: OutputTargetConfig,
    controls: Arc<OutputControlBlock>,
    worker: Option<OutputPlaybackWorker>,
    ring_stats: Arc<RingBufferStats>,
}

struct FanoutSink {
    device_id: String,
    producer: FrameRingProducer,
}

/// Validates target output selections against the primary Windows default device.
pub fn validate_targets(
    primary_id: &str,
    targets: &[OutputTargetConfig],
) -> Result<Vec<OutputTargetConfig>, AudioError> {
    if targets.is_empty() {
        return Err(AudioError::InvalidConfig(
            "Select at least one additional output device before starting".to_string(),
        ));
    }

    let mut seen = std::collections::HashSet::new();
    let mut validated = Vec::with_capacity(targets.len());

    for target in targets {
        target.validate()?;
        if target.device_id == primary_id {
            return Err(AudioError::FeedbackLoopPrevented(primary_id.to_string()));
        }
        if seen.insert(target.device_id.clone()) {
            validated.push(target.clone());
        }
    }

    Ok(validated)
}

/// Coordinates WASAPI loopback capture, lock-free fan-out, multi-device playback, and system safety checks.
pub struct AudioRouter {
    status: EngineStatus,
    settings: EngineSettings,
    primary_device_id: Option<String>,
    primary_device_name: Option<String>,
    capture_session: Option<LoopbackCaptureSession>,
    capture_telemetry: Option<Arc<CaptureTelemetry>>,
    capture_rate: u32,
    capture_channels: u16,
    fanout_sinks: Arc<Mutex<Vec<FanoutSink>>>,
    outputs: HashMap<String, ActiveOutputEntry>,
    output_order: Vec<String>,
    pre_start_snapshot: Option<SystemAudioSnapshot>,
    last_safety_report: Option<SafetyVerificationReport>,
    last_error: Option<String>,
}

impl Default for AudioRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioRouter {
    pub fn new() -> Self {
        Self {
            status: EngineStatus::Idle,
            settings: EngineSettings::default(),
            primary_device_id: None,
            primary_device_name: None,
            capture_session: None,
            capture_telemetry: None,
            capture_rate: 0,
            capture_channels: 0,
            fanout_sinks: Arc::new(Mutex::new(Vec::new())),
            outputs: HashMap::new(),
            output_order: Vec::new(),
            pre_start_snapshot: None,
            last_safety_report: None,
            last_error: None,
        }
    }

    pub fn settings(&self) -> &EngineSettings {
        &self.settings
    }

    pub fn update_settings(&mut self, settings: EngineSettings) -> Result<(), AudioError> {
        settings.validate()?;
        self.settings = settings.clone();
        for entry in self.outputs.values() {
            entry.controls.set_buffer_ms(settings.buffer_ms);
            entry
                .controls
                .set_drift_enabled(settings.drift_compensation);
        }
        Ok(())
    }

    /// Starts WASAPI loopback capture on the current Windows default playback endpoint
    /// and begins duplicated playback on all validated secondary output devices.
    pub fn start(
        &mut self,
        targets: Vec<OutputTargetConfig>,
        settings: Option<EngineSettings>,
    ) -> Result<EngineTelemetry, AudioError> {
        if self.capture_session.is_some() {
            self.stop()?;
        }

        if let Some(next_settings) = settings {
            next_settings.validate()?;
            self.settings = next_settings;
        }

        if targets.is_empty() {
            return Err(AudioError::InvalidConfig(
                "Select at least one additional output device before starting".to_string(),
            ));
        }
        for target in &targets {
            target.validate()?;
        }

        self.status = EngineStatus::Initializing;
        self.last_error = None;
        self.last_safety_report = None;

        let safety_before = capture_system_snapshot()?;
        self.pre_start_snapshot = Some(safety_before);

        let devices_snapshot = enumerate_render_devices()?;
        let primary = devices_snapshot
            .default_device
            .clone()
            .ok_or(AudioError::NoDefaultPlaybackDevice)?;

        let validated = match validate_targets(&primary.id, &targets) {
            Ok(v) => v,
            Err(err) => {
                self.status = EngineStatus::Error;
                self.last_error = Some(err.to_string());
                return Err(err);
            }
        };

        self.primary_device_id = Some(primary.id.clone());
        self.primary_device_name = Some(primary.name.clone());

        let fanout_ref = Arc::clone(&self.fanout_sinks);
        let capture = match LoopbackCaptureSession::start(
            Some(primary.id.clone()),
            true,
            move |samples, _rate, _channels| {
                if let Ok(mut sinks) = fanout_ref.lock() {
                    for sink in sinks.iter_mut() {
                        sink.producer.push_frames(samples);
                    }
                }
            },
            |err| {
                log::error!("Loopback capture runtime error: {err}");
            },
        ) {
            Ok(session) => session,
            Err(err) => {
                self.status = EngineStatus::Error;
                self.last_error = Some(err.to_string());
                return Err(err);
            }
        };

        self.capture_rate = capture.format.sample_rate;
        self.capture_channels = capture.format.channels;
        self.capture_telemetry = Some(Arc::clone(&capture.telemetry));
        self.capture_session = Some(capture);
        self.status = EngineStatus::CapturingAudio;

        self.outputs.clear();
        self.output_order.clear();
        if let Ok(mut sinks) = self.fanout_sinks.lock() {
            sinks.clear();
        }

        let device_map: HashMap<String, AudioDeviceInfo> = devices_snapshot
            .devices
            .into_iter()
            .map(|d| (d.id.clone(), d))
            .collect();

        for target in validated {
            let device_name = device_map
                .get(&target.device_id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| target.device_id.clone());
            self.spawn_output_entry(target, device_name);
        }

        self.recompute_engine_status();
        Ok(self.telemetry())
    }

    fn spawn_output_entry(&mut self, config: OutputTargetConfig, device_name: String) {
        let cap_ms = (self.settings.buffer_ms + config.delay_ms + 220).max(320);
        let cap_frames = ((self.capture_rate as u64 * cap_ms as u64) / 1000) as usize;
        let (producer, consumer, ring_stats) =
            create_frame_ring_buffer(cap_frames, self.capture_channels as usize);

        let controls = Arc::new(OutputControlBlock::new(
            config.device_id.clone(),
            device_name,
            config.volume,
            config.muted,
            config.delay_ms,
            self.settings.buffer_ms,
            self.settings.drift_compensation,
        ));

        let worker_result = OutputPlaybackWorker::start(
            Arc::clone(&controls),
            consumer,
            self.capture_rate,
            self.capture_channels,
            |dev_id, status, reason| {
                log::warn!("Output '{dev_id}' transitioned to {status:?}: {reason}");
            },
        );

        match worker_result {
            Ok(worker) => {
                if let Ok(mut sinks) = self.fanout_sinks.lock() {
                    sinks.push(FanoutSink {
                        device_id: config.device_id.clone(),
                        producer,
                    });
                }
                if !self.output_order.contains(&config.device_id) {
                    self.output_order.push(config.device_id.clone());
                }
                self.outputs.insert(
                    config.device_id.clone(),
                    ActiveOutputEntry {
                        config,
                        controls,
                        worker: Some(worker),
                        ring_stats,
                    },
                );
            }
            Err(err) => {
                controls.set_status(OutputPlaybackStatus::Error);
                controls.set_error(Some(err.to_string()));
                if !self.output_order.contains(&config.device_id) {
                    self.output_order.push(config.device_id.clone());
                }
                self.outputs.insert(
                    config.device_id.clone(),
                    ActiveOutputEntry {
                        config,
                        controls,
                        worker: None,
                        ring_stats,
                    },
                );
            }
        }
    }

    /// Dynamically adds a secondary output while duplication is running.
    pub fn add_output(
        &mut self,
        config: OutputTargetConfig,
    ) -> Result<EngineTelemetry, AudioError> {
        config.validate()?;
        if self.primary_device_id.as_deref() == Some(config.device_id.as_str()) {
            return Err(AudioError::FeedbackLoopPrevented(config.device_id));
        }
        if self.capture_session.is_none() {
            return Err(AudioError::InvalidConfig(
                "Start audio duplication before dynamically adding outputs".to_string(),
            ));
        }

        if self.outputs.contains_key(&config.device_id) {
            self.remove_output(&config.device_id)?;
        }

        let snapshot = enumerate_render_devices()?;
        let device_name = snapshot
            .devices
            .iter()
            .find(|d| d.id == config.device_id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| config.device_id.clone());

        self.spawn_output_entry(config, device_name);
        self.recompute_engine_status();
        Ok(self.telemetry())
    }

    /// Dynamically removes and stops one secondary output without interrupting other outputs.
    pub fn remove_output(&mut self, device_id: &str) -> Result<EngineTelemetry, AudioError> {
        if let Ok(mut sinks) = self.fanout_sinks.lock() {
            sinks.retain(|s| s.device_id != device_id);
        }
        if let Some(mut entry) = self.outputs.remove(device_id)
            && let Some(mut worker) = entry.worker.take()
        {
            worker.stop();
        }
        self.output_order.retain(|id| id != device_id);
        self.recompute_engine_status();
        Ok(self.telemetry())
    }

    pub fn set_output_volume(&mut self, device_id: &str, volume: f32) -> Result<(), AudioError> {
        if !volume.is_finite() || !(0.0..=1.5).contains(&volume) {
            return Err(AudioError::InvalidConfig(format!(
                "Volume ({volume}) must be within 0.0..=1.5"
            )));
        }
        if let Some(entry) = self.outputs.get_mut(device_id) {
            entry.config.volume = volume;
            entry.controls.set_volume(volume);
            Ok(())
        } else {
            Err(AudioError::DeviceNotFound(device_id.to_string()))
        }
    }

    pub fn set_output_mute(&mut self, device_id: &str, muted: bool) -> Result<(), AudioError> {
        if let Some(entry) = self.outputs.get_mut(device_id) {
            entry.config.muted = muted;
            entry.controls.set_muted(muted);
            Ok(())
        } else {
            Err(AudioError::DeviceNotFound(device_id.to_string()))
        }
    }

    pub fn set_output_delay(&mut self, device_id: &str, delay_ms: u32) -> Result<(), AudioError> {
        if delay_ms > 500 {
            return Err(AudioError::InvalidConfig(format!(
                "Sync delay ({delay_ms} ms) cannot exceed 500 ms"
            )));
        }
        if let Some(entry) = self.outputs.get_mut(device_id) {
            entry.config.delay_ms = delay_ms;
            entry.controls.set_delay_ms(delay_ms);
            Ok(())
        } else {
            Err(AudioError::DeviceNotFound(device_id.to_string()))
        }
    }

    /// Reconciles running capture/playback streams against a fresh Windows `DeviceSnapshot`
    /// when `IMMNotificationClient` signals device add/remove/default change.
    pub fn handle_devices_changed(&mut self, snapshot: &DeviceSnapshot) {
        if self.capture_session.is_none() {
            return;
        }

        let current_default_id = snapshot.default_device.as_ref().map(|d| d.id.as_str());

        // 1. If the Windows default device switched to one of our secondary outputs, stop that secondary output immediately!
        if let Some(def_id) = current_default_id
            && self.outputs.contains_key(def_id)
        {
            log::warn!(
                "Windows default switched to secondary output '{def_id}'; removing target to prevent feedback loop"
            );
            let _ = self.remove_output(def_id);
        }

        // 2. If the primary default device changed, rebind loopback capture cleanly.
        if current_default_id != self.primary_device_id.as_deref() {
            if let Some(mut old_cap) = self.capture_session.take() {
                old_cap.stop();
            }
            if let Some(primary) = &snapshot.default_device {
                self.primary_device_id = Some(primary.id.clone());
                self.primary_device_name = Some(primary.name.clone());
                let fanout_ref = Arc::clone(&self.fanout_sinks);
                match LoopbackCaptureSession::start(
                    Some(primary.id.clone()),
                    true,
                    move |samples, _, _| {
                        if let Ok(mut sinks) = fanout_ref.lock() {
                            for sink in sinks.iter_mut() {
                                sink.producer.push_frames(samples);
                            }
                        }
                    },
                    |err| log::error!("Capture error after default switch: {err}"),
                ) {
                    Ok(cap) => {
                        self.capture_rate = cap.format.sample_rate;
                        self.capture_channels = cap.format.channels;
                        self.capture_telemetry = Some(Arc::clone(&cap.telemetry));
                        self.capture_session = Some(cap);
                        // Rebuild existing outputs against potentially changed capture format.
                        let existing: Vec<(OutputTargetConfig, String)> = self
                            .output_order
                            .iter()
                            .filter_map(|id| {
                                self.outputs
                                    .get(id)
                                    .map(|e| (e.config.clone(), e.controls.device_name.clone()))
                            })
                            .collect();
                        if let Ok(mut sinks) = self.fanout_sinks.lock() {
                            sinks.clear();
                        }
                        self.outputs.clear();
                        for (cfg, name) in existing {
                            self.spawn_output_entry(cfg, name);
                        }
                    }
                    Err(err) => {
                        self.status = EngineStatus::Error;
                        self.last_error = Some(err.to_string());
                        return;
                    }
                }
            } else {
                self.status = EngineStatus::Error;
                self.last_error = Some(AudioError::NoDefaultPlaybackDevice.to_string());
                return;
            }
        }

        // 3. Auto-reconnect disconnected secondary devices when Windows reports them Active again.
        if self.settings.auto_reconnect {
            let active_map: HashMap<&str, &AudioDeviceInfo> = snapshot
                .devices
                .iter()
                .filter(|d| d.state == DeviceConnectionState::Active)
                .map(|d| (d.id.as_str(), d))
                .collect();

            let reconnect_ids: Vec<(OutputTargetConfig, String)> = self
                .output_order
                .iter()
                .filter_map(|id| {
                    let entry = self.outputs.get(id)?;
                    let st = entry.controls.status();
                    if (st == OutputPlaybackStatus::DeviceDisconnected
                        || st == OutputPlaybackStatus::Error)
                        && Some(id.as_str()) != current_default_id
                    {
                        active_map
                            .get(id.as_str())
                            .map(|dev| (entry.config.clone(), dev.name.clone()))
                    } else {
                        None
                    }
                })
                .collect();

            for (cfg, name) in reconnect_ids {
                if let Ok(mut sinks) = self.fanout_sinks.lock() {
                    sinks.retain(|s| s.device_id != cfg.device_id);
                }
                if let Some(mut old) = self.outputs.remove(&cfg.device_id)
                    && let Some(mut w) = old.worker.take()
                {
                    w.stop();
                }
                self.spawn_output_entry(cfg, name);
            }
        }

        self.recompute_engine_status();
    }

    /// Stops loopback capture and all playback streams, releasing all WASAPI resources and verifying system safety.
    pub fn stop(&mut self) -> Result<Option<SafetyVerificationReport>, AudioError> {
        if let Some(mut cap) = self.capture_session.take() {
            cap.stop();
        }
        if let Ok(mut sinks) = self.fanout_sinks.lock() {
            sinks.clear();
        }
        for (_, mut entry) in self.outputs.drain() {
            if let Some(mut worker) = entry.worker.take() {
                worker.stop();
            }
        }
        self.output_order.clear();
        self.capture_telemetry = None;
        self.capture_rate = 0;
        self.capture_channels = 0;
        self.primary_device_id = None;
        self.primary_device_name = None;
        self.status = EngineStatus::Idle;

        if let Some(before) = self.pre_start_snapshot.take()
            && let Ok(after) = capture_system_snapshot()
        {
            let report = verify_snapshots_unchanged(&before, &after);
            if !report.unchanged {
                log::warn!("System safety snapshot delta: {:?}", report.differences);
            }
            self.last_safety_report = Some(report.clone());
            return Ok(Some(report));
        }

        Ok(None)
    }

    fn recompute_engine_status(&mut self) {
        if self.capture_session.is_none() {
            if self.status != EngineStatus::Error {
                self.status = EngineStatus::Idle;
            }
            return;
        }
        if self.outputs.is_empty() {
            self.status = EngineStatus::CapturingAudio;
            return;
        }
        let any_playing = self.outputs.values().any(|e| {
            matches!(
                e.controls.status(),
                OutputPlaybackStatus::Playing
                    | OutputPlaybackStatus::Buffering
                    | OutputPlaybackStatus::Pending
            )
        });
        let any_disconnected = self
            .outputs
            .values()
            .any(|e| e.controls.status() == OutputPlaybackStatus::DeviceDisconnected);

        if any_playing {
            self.status = EngineStatus::Playing;
        } else if any_disconnected {
            self.status = EngineStatus::DeviceDisconnected;
        } else {
            self.status = EngineStatus::Error;
        }
    }

    pub fn telemetry(&mut self) -> EngineTelemetry {
        self.recompute_engine_status();

        let (frames_total, discontinuities, rms_db, signal_active) =
            if let Some(cap) = &self.capture_telemetry {
                (
                    cap.frames_captured
                        .load(std::sync::atomic::Ordering::Relaxed),
                    cap.discontinuities
                        .load(std::sync::atomic::Ordering::Relaxed),
                    cap.rms_db(),
                    cap.signal_active.load(std::sync::atomic::Ordering::Relaxed),
                )
            } else {
                (0, 0, -96.0, false)
            };

        let outputs: Vec<OutputDeviceRuntimeState> = self
            .output_order
            .iter()
            .filter_map(|id| {
                self.outputs.get(id).map(|e| {
                    e.controls.snapshot(
                        e.ring_stats
                            .overruns
                            .load(std::sync::atomic::Ordering::Relaxed),
                    )
                })
            })
            .collect();

        EngineTelemetry {
            status: self.status,
            primary_device_id: self.primary_device_id.clone(),
            primary_device_name: self.primary_device_name.clone(),
            capture_sample_rate: self.capture_rate,
            capture_channels: self.capture_channels,
            capture_frames_total: frames_total,
            capture_discontinuities: discontinuities,
            capture_rms_db: rms_db,
            capture_signal_active: signal_active,
            outputs,
            safety_verified: self.last_safety_report.as_ref().map(|r| r.unchanged),
            last_error: self.last_error.clone(),
        }
    }
}

impl Drop for AudioRouter {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_targets_and_primary_feedback_loop() {
        let empty = validate_targets("primary-id", &[]);
        assert!(matches!(empty, Err(AudioError::InvalidConfig(_))));

        let feedback = validate_targets(
            "primary-id",
            &[OutputTargetConfig {
                device_id: "primary-id".into(),
                volume: 1.0,
                muted: false,
                delay_ms: 0,
            }],
        );
        assert!(matches!(
            feedback,
            Err(AudioError::FeedbackLoopPrevented(_))
        ));
    }

    #[test]
    fn deduplicates_valid_secondary_targets() {
        let targets = vec![
            OutputTargetConfig {
                device_id: "sec-1".into(),
                volume: 0.8,
                muted: false,
                delay_ms: 10,
            },
            OutputTargetConfig {
                device_id: "sec-1".into(),
                volume: 0.5,
                muted: true,
                delay_ms: 0,
            },
            OutputTargetConfig {
                device_id: "sec-2".into(),
                volume: 1.0,
                muted: false,
                delay_ms: 25,
            },
        ];

        let valid = validate_targets("primary-id", &targets).unwrap();
        assert_eq!(valid.len(), 2);
        assert_eq!(valid[0].device_id, "sec-1");
        assert_eq!(valid[1].device_id, "sec-2");
    }

    #[test]
    fn router_stop_on_idle_is_safe_and_idempotent() {
        let mut router = AudioRouter::new();
        assert!(router.stop().is_ok());
        let tel = router.telemetry();
        assert_eq!(tel.status, EngineStatus::Idle);
        assert!(tel.outputs.is_empty());
    }
}
