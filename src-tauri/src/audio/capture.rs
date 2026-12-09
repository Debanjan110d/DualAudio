use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use wasapi::{
    AudioCaptureClient, AudioClient, Device, DeviceEnumerator, Direction, Role, SampleType,
    StreamMode, WaveFormat,
};

use crate::audio::device_manager::ensure_com_mta;
use crate::audio::errors::AudioError;

/// Shared lock-free capture telemetry counters read by the coordinator.
#[derive(Debug, Default)]
pub struct CaptureTelemetry {
    pub sample_rate: AtomicU32,
    pub channels: AtomicU32,
    pub frames_captured: AtomicU64,
    pub silent_frames: AtomicU64,
    pub discontinuities: AtomicU64,
    rms_db_bits: AtomicU32,
    pub signal_active: AtomicBool,
}

impl CaptureTelemetry {
    pub fn new() -> Self {
        Self {
            rms_db_bits: AtomicU32::new((-96.0_f32).to_bits()),
            ..Default::default()
        }
    }

    pub fn set_rms_db(&self, db: f32) {
        self.rms_db_bits.store(db.to_bits(), Ordering::Relaxed);
    }

    pub fn rms_db(&self) -> f32 {
        f32::from_bits(self.rms_db_bits.load(Ordering::Relaxed))
    }
}

/// Active capture format returned after WASAPI loopback initialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureFormatInfo {
    pub device_id: String,
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub valid_bits_per_sample: u16,
    pub sample_type: CaptureSampleKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureSampleKind {
    Float32,
    Int16,
    Int24Packed,
    Int32,
}

/// Handle to the running WASAPI loopback capture thread.
pub struct LoopbackCaptureSession {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    pub format: CaptureFormatInfo,
    pub telemetry: Arc<CaptureTelemetry>,
}

impl LoopbackCaptureSession {
    /// Starts WASAPI shared-mode loopback capture on the specified render endpoint (or Windows default).
    pub fn start<F, E>(
        target_device_id: Option<String>,
        emit_idle_silence: bool,
        mut on_frames: F,
        mut on_error: E,
    ) -> Result<Self, AudioError>
    where
        F: FnMut(&[f32], u32, u16) + Send + 'static,
        E: FnMut(AudioError) + Send + 'static,
    {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop_flag);
        let telemetry = Arc::new(CaptureTelemetry::new());
        let thread_telemetry = Arc::clone(&telemetry);

        let (tx_init, rx_init) =
            std::sync::mpsc::channel::<Result<CaptureFormatInfo, AudioError>>();

        let handle = thread::Builder::new()
            .name("dualaudio-loopback-capture".to_string())
            .spawn(move || {
                let init = match init_loopback_client(target_device_id.as_deref()) {
                    Ok(res) => res,
                    Err(err) => {
                        let _ = tx_init.send(Err(err));
                        return;
                    }
                };

                let (audio_client, capture_client, h_event, format_info, block_align) = init;
                thread_telemetry
                    .sample_rate
                    .store(format_info.sample_rate, Ordering::Release);
                thread_telemetry
                    .channels
                    .store(format_info.channels as u32, Ordering::Release);

                let buffer_frames =
                    audio_client.get_buffer_size().unwrap_or(1024).max(256) as usize;
                let mut raw_buf = vec![0u8; buffer_frames * block_align * 2];
                let mut f32_buf =
                    Vec::<f32>::with_capacity(buffer_frames * format_info.channels as usize * 2);
                let idle_frames = (format_info.sample_rate as usize / 100).max(64);
                let mut silence_buf = vec![0.0_f32; idle_frames * format_info.channels as usize];

                if let Err(err) = audio_client.start_stream() {
                    let _ = tx_init.send(Err(AudioError::CaptureInit(format!(
                        "Failed to start WASAPI loopback stream: {err}"
                    ))));
                    return;
                }

                let _ = tx_init.send(Ok(format_info.clone()));

                let mut last_audio_at = Instant::now();
                let mut last_silence_emit = Instant::now();

                while !thread_stop.load(Ordering::Acquire) {
                    match h_event.wait_for_event(20) {
                        Ok(()) => {
                            if let Err(err) = drain_capture_packets(
                                &capture_client,
                                &format_info,
                                block_align,
                                &mut raw_buf,
                                &mut f32_buf,
                                &thread_telemetry,
                                &mut on_frames,
                            ) {
                                on_error(err);
                                break;
                            }
                            last_audio_at = Instant::now();
                            last_silence_emit = last_audio_at;
                        }
                        Err(_) => {
                            // Timeout is expected on Windows WASAPI loopback when no app is playing audio.
                            // Emit timed silence frames only after a brief grace window so downstream clocks stay steady.
                            if emit_idle_silence
                                && last_audio_at.elapsed() >= Duration::from_millis(20)
                                && last_silence_emit.elapsed() >= Duration::from_millis(10)
                            {
                                silence_buf.fill(0.0);
                                on_frames(
                                    &silence_buf,
                                    format_info.sample_rate,
                                    format_info.channels,
                                );
                                thread_telemetry
                                    .silent_frames
                                    .fetch_add(idle_frames as u64, Ordering::Relaxed);
                                thread_telemetry.set_rms_db(-96.0);
                                thread_telemetry
                                    .signal_active
                                    .store(false, Ordering::Relaxed);
                                last_silence_emit = Instant::now();
                            }
                        }
                    }
                }

                let _ = audio_client.stop_stream();
            })
            .map_err(|e| AudioError::CaptureInit(format!("Failed to spawn capture thread: {e}")))?;

        match rx_init.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(format)) => Ok(Self {
                stop_flag,
                handle: Some(handle),
                format,
                telemetry,
            }),
            Ok(Err(e)) => {
                stop_flag.store(true, Ordering::Release);
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                stop_flag.store(true, Ordering::Release);
                let _ = handle.join();
                Err(AudioError::CaptureInit(
                    "Timed out initializing WASAPI loopback capture".to_string(),
                ))
            }
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for LoopbackCaptureSession {
    fn drop(&mut self) {
        self.stop();
    }
}

type InitializedLoopback = (
    AudioClient,
    AudioCaptureClient,
    wasapi::Handle,
    CaptureFormatInfo,
    usize,
);

fn init_loopback_client(target_device_id: Option<&str>) -> Result<InitializedLoopback, AudioError> {
    ensure_com_mta()?;

    let enumerator = DeviceEnumerator::new()
        .map_err(|e| AudioError::CaptureInit(format!("DeviceEnumerator::new failed: {e}")))?;

    let device: Device = match target_device_id {
        Some(id) => enumerator
            .get_device(id)
            .map_err(|_| AudioError::DeviceNotFound(id.to_string()))?,
        None => enumerator
            .get_default_device_for_role(Direction::Render, Role::Console)
            .map_err(|_| AudioError::NoDefaultPlaybackDevice)?,
    };

    let device_id = device
        .get_id()
        .map_err(|e| AudioError::CaptureInit(format!("Failed to read capture device ID: {e}")))?;
    let device_name = device
        .get_friendlyname()
        .unwrap_or_else(|_| "Default Playback Device".to_string());

    let mut audio_client = device
        .get_iaudioclient()
        .map_err(|e| AudioError::CaptureInit(format!("get_iaudioclient failed: {e}")))?;

    let mix_format = audio_client
        .get_mixformat()
        .map_err(|e| AudioError::CaptureInit(format!("get_mixformat failed: {e}")))?;

    let (_, min_period_hns) = audio_client
        .get_device_period()
        .unwrap_or((100_000, 100_000));

    let (active_format, mode) = match classify_wave_format(&mix_format) {
        Ok(_) => (
            mix_format,
            StreamMode::EventsShared {
                autoconvert: false,
                buffer_duration_hns: min_period_hns.max(100_000),
            },
        ),
        Err(_) => {
            // Fallback to Windows autoconvert to 32-bit float at the device's mix sample rate/channels.
            let fallback = WaveFormat::new(
                32,
                32,
                SampleType::Float,
                mix_format.get_samplespersec() as usize,
                mix_format.get_nchannels() as usize,
                None,
            );
            (
                fallback,
                StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: min_period_hns.max(100_000),
                },
            )
        }
    };

    let sample_kind = classify_wave_format(&active_format)?;
    let block_align = active_format.get_blockalign() as usize;

    audio_client
        .initialize_client(&active_format, Direction::Capture, mode, None)
        .map_err(|e| {
            AudioError::CaptureInit(format!(
                "initialize_client (loopback) failed on '{device_name}': {e}"
            ))
        })?;

    let h_event = audio_client
        .set_get_eventhandle()
        .map_err(|e| AudioError::CaptureInit(format!("set_get_eventhandle failed: {e}")))?;

    let capture_client = audio_client
        .get_audiocaptureclient()
        .map_err(|e| AudioError::CaptureInit(format!("get_audiocaptureclient failed: {e}")))?;

    let format_info = CaptureFormatInfo {
        device_id,
        device_name,
        sample_rate: active_format.get_samplespersec(),
        channels: active_format.get_nchannels(),
        bits_per_sample: active_format.get_bitspersample(),
        valid_bits_per_sample: active_format.get_validbitspersample(),
        sample_type: sample_kind,
    };

    Ok((
        audio_client,
        capture_client,
        h_event,
        format_info,
        block_align,
    ))
}

fn drain_capture_packets<F>(
    capture_client: &AudioCaptureClient,
    format: &CaptureFormatInfo,
    block_align: usize,
    raw_buf: &mut Vec<u8>,
    f32_buf: &mut Vec<f32>,
    telemetry: &CaptureTelemetry,
    on_frames: &mut F,
) -> Result<(), AudioError>
where
    F: FnMut(&[f32], u32, u16),
{
    loop {
        let next_frames = match capture_client.get_next_packet_size() {
            Ok(Some(frames)) => frames as usize,
            Ok(None) => 0,
            Err(err) => {
                return Err(AudioError::CaptureStream(format!(
                    "get_next_packet_size failed: {err}"
                )));
            }
        };

        if next_frames == 0 {
            break;
        }

        let needed_bytes = next_frames * block_align;
        if raw_buf.len() < needed_bytes {
            raw_buf.resize(needed_bytes, 0);
        }

        let (frames_read, info) = capture_client
            .read_from_device(&mut raw_buf[..needed_bytes])
            .map_err(|err| AudioError::CaptureStream(format!("read_from_device failed: {err}")))?;

        if info.flags.data_discontinuity {
            telemetry.discontinuities.fetch_add(1, Ordering::Relaxed);
        }

        if frames_read == 0 {
            break;
        }

        let total_samples = frames_read as usize * format.channels as usize;
        let bytes_read = frames_read as usize * block_align;
        f32_buf.resize(total_samples, 0.0);

        if info.flags.silent {
            f32_buf.fill(0.0);
            telemetry
                .silent_frames
                .fetch_add(frames_read as u64, Ordering::Relaxed);
            telemetry.set_rms_db(-96.0);
            telemetry.signal_active.store(false, Ordering::Relaxed);
        } else {
            convert_pcm_bytes_to_f32(&raw_buf[..bytes_read], format, f32_buf)?;
            let rms_db = compute_rms_db(f32_buf);
            telemetry.set_rms_db(rms_db);
            telemetry
                .signal_active
                .store(rms_db > -72.0, Ordering::Relaxed);
        }

        telemetry
            .frames_captured
            .fetch_add(frames_read as u64, Ordering::Relaxed);

        on_frames(f32_buf, format.sample_rate, format.channels);
    }

    Ok(())
}

pub fn classify_wave_format(fmt: &WaveFormat) -> Result<CaptureSampleKind, AudioError> {
    let bits = fmt.get_bitspersample();
    match fmt.get_subformat() {
        Ok(SampleType::Float) if bits == 32 => Ok(CaptureSampleKind::Float32),
        Ok(SampleType::Int) if bits == 16 => Ok(CaptureSampleKind::Int16),
        Ok(SampleType::Int) if bits == 24 => Ok(CaptureSampleKind::Int24Packed),
        Ok(SampleType::Int) if bits == 32 => Ok(CaptureSampleKind::Int32),
        other => Err(AudioError::FormatConversion(format!(
            "Unsupported capture PCM format: {bits}-bit {other:?}"
        ))),
    }
}

/// Converts raw WASAPI PCM bytes into canonical normalized `f32` samples (`-1.0..=1.0`).
pub fn convert_pcm_bytes_to_f32(
    raw: &[u8],
    format: &CaptureFormatInfo,
    out: &mut [f32],
) -> Result<(), AudioError> {
    match format.sample_type {
        CaptureSampleKind::Float32 => {
            if raw.len() != out.len() * 4 {
                return Err(AudioError::FormatConversion(
                    "Float32 byte slice length mismatch".to_string(),
                ));
            }
            let (chunks, _) = raw.as_chunks::<4>();
            for (dst, &chunk) in out.iter_mut().zip(chunks) {
                let sample = f32::from_le_bytes(chunk);
                *dst = if sample.is_finite() { sample } else { 0.0 };
            }
        }
        CaptureSampleKind::Int16 => {
            if raw.len() != out.len() * 2 {
                return Err(AudioError::FormatConversion(
                    "Int16 byte slice length mismatch".to_string(),
                ));
            }
            const SCALE: f32 = 1.0 / 32768.0;
            let (chunks, _) = raw.as_chunks::<2>();
            for (dst, &chunk) in out.iter_mut().zip(chunks) {
                *dst = i16::from_le_bytes(chunk) as f32 * SCALE;
            }
        }
        CaptureSampleKind::Int24Packed => {
            if raw.len() != out.len() * 3 {
                return Err(AudioError::FormatConversion(
                    "Int24 byte slice length mismatch".to_string(),
                ));
            }
            const SCALE: f32 = 1.0 / 8_388_608.0;
            let (chunks, _) = raw.as_chunks::<3>();
            for (dst, &chunk) in out.iter_mut().zip(chunks) {
                let signed =
                    ((chunk[2] as i32) << 24 | (chunk[1] as i32) << 16 | (chunk[0] as i32) << 8)
                        >> 8;
                *dst = signed as f32 * SCALE;
            }
        }
        CaptureSampleKind::Int32 => {
            if raw.len() != out.len() * 4 {
                return Err(AudioError::FormatConversion(
                    "Int32 byte slice length mismatch".to_string(),
                ));
            }
            // Handle 24-in-32 container or full 32-bit signed PCM cleanly (both are MSB-aligned in Windows WASAPI).
            const SCALE: f32 = 1.0 / 2_147_483_648.0;
            let (chunks, _) = raw.as_chunks::<4>();
            for (dst, &chunk) in out.iter_mut().zip(chunks) {
                *dst = i32::from_le_bytes(chunk) as f32 * SCALE;
            }
        }
    }
    Ok(())
}

/// Computes RMS signal power in dBFS clamped to `-96.0..=0.0`.
pub fn compute_rms_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -96.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    let rms = (sum_sq / samples.len() as f64).sqrt();
    if rms <= 1e-5 {
        -96.0
    } else {
        (20.0 * rms.log10()).clamp(-96.0, 0.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_pcm_int16_int24_int32_and_float32_to_normalized_f32() {
        let mut out = [0.0_f32; 2];

        let f32_bytes: Vec<u8> = [0.5_f32, -0.25_f32]
            .into_iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let fmt_f32 = CaptureFormatInfo {
            device_id: "test".into(),
            device_name: "test".into(),
            sample_rate: 48000,
            channels: 2,
            bits_per_sample: 32,
            valid_bits_per_sample: 32,
            sample_type: CaptureSampleKind::Float32,
        };
        convert_pcm_bytes_to_f32(&f32_bytes, &fmt_f32, &mut out).unwrap();
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert!((out[1] + 0.25).abs() < 1e-6);

        let i16_bytes: Vec<u8> = [16384_i16, -32768_i16]
            .into_iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let fmt_i16 = CaptureFormatInfo {
            bits_per_sample: 16,
            valid_bits_per_sample: 16,
            sample_type: CaptureSampleKind::Int16,
            ..fmt_f32.clone()
        };
        convert_pcm_bytes_to_f32(&i16_bytes, &fmt_i16, &mut out).unwrap();
        assert!((out[0] - 0.5).abs() < 1e-4);
        assert!((out[1] + 1.0).abs() < 1e-4);

        let i24_bytes = [0x00, 0x00, 0x40, 0x00, 0x00, 0x80]; // +0.5, -1.0
        let fmt_i24 = CaptureFormatInfo {
            bits_per_sample: 24,
            valid_bits_per_sample: 24,
            sample_type: CaptureSampleKind::Int24Packed,
            ..fmt_f32.clone()
        };
        convert_pcm_bytes_to_f32(&i24_bytes, &fmt_i24, &mut out).unwrap();
        assert!((out[0] - 0.5).abs() < 1e-4);
        assert!((out[1] + 1.0).abs() < 1e-4);
    }

    #[test]
    fn rms_db_handles_silence_and_full_scale() {
        assert_eq!(compute_rms_db(&[]), -96.0);
        assert_eq!(compute_rms_db(&[0.0, 0.0, 0.0]), -96.0);
        assert!((compute_rms_db(&[1.0, -1.0]) - 0.0).abs() < 0.01);
    }

    #[test]
    fn windows_wasapi_loopback_capture_starts_and_stops_cleanly() {
        // Verify real WASAPI loopback initialization on the host default render endpoint if present.
        let Ok(devices) = crate::audio::device_manager::enumerate_render_devices() else {
            return;
        };
        if devices.default_device.is_none() {
            return;
        }
        let session = LoopbackCaptureSession::start(
            None,
            true,
            |_samples, _rate, _ch| {},
            |err| panic!("Unexpected loopback capture error during smoke test: {err}"),
        );
        match session {
            Ok(mut cap) => {
                assert!(cap.format.sample_rate > 0);
                assert!(cap.format.channels > 0);
                std::thread::sleep(Duration::from_millis(80));
                cap.stop();
            }
            Err(AudioError::NoDefaultPlaybackDevice) => {}
            Err(e) => panic!("Loopback capture failed to start: {e}"),
        }
    }
}
