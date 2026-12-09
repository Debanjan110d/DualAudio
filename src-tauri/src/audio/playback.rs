use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use wasapi::{
    AudioClient, AudioRenderClient, Device, DeviceEnumerator, SampleType, StreamMode, WasapiError,
    WaveFormat,
};
use windows::Win32::Media::Audio::{
    AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_ENDPOINT_CREATE_FAILED,
    AUDCLNT_E_RESOURCES_INVALIDATED, AUDCLNT_E_SERVICE_NOT_RUNNING,
};

use crate::audio::audio_buffer::FrameRingConsumer;
use crate::audio::audio_state::{OutputDeviceRuntimeState, OutputPlaybackStatus};
use crate::audio::device_manager::ensure_com_mta;
use crate::audio::errors::AudioError;
use crate::audio::resampler::{StreamResampler, map_channels};
use crate::audio::synchronization::{DelayLine, SyncController};

/// Lock-free controls and telemetry shared between coordinator/UI commands and one playback worker.
pub struct OutputControlBlock {
    pub device_id: String,
    pub device_name: String,
    volume_bits: AtomicU32,
    muted: AtomicBool,
    delay_ms: AtomicU32,
    buffer_ms: AtomicU32,
    drift_enabled: AtomicBool,
    status_code: AtomicU8,
    sample_rate: AtomicU32,
    channels: AtomicU32,
    buffer_fill_x100: AtomicU32,
    drift_ppm_x10: AtomicI32,
    estimated_latency_x10: AtomicU32,
    underruns: AtomicU64,
    overruns: AtomicU64,
    last_error: std::sync::Mutex<Option<String>>,
}

impl OutputControlBlock {
    pub fn new(
        device_id: String,
        device_name: String,
        volume: f32,
        muted: bool,
        delay_ms: u32,
        buffer_ms: u32,
        drift_enabled: bool,
    ) -> Self {
        Self {
            device_id,
            device_name,
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.5).to_bits()),
            muted: AtomicBool::new(muted),
            delay_ms: AtomicU32::new(delay_ms.min(500)),
            buffer_ms: AtomicU32::new(buffer_ms.clamp(20, 250)),
            drift_enabled: AtomicBool::new(drift_enabled),
            status_code: AtomicU8::new(status_to_u8(OutputPlaybackStatus::Pending)),
            sample_rate: AtomicU32::new(0),
            channels: AtomicU32::new(0),
            buffer_fill_x100: AtomicU32::new(0),
            drift_ppm_x10: AtomicI32::new(0),
            estimated_latency_x10: AtomicU32::new(0),
            underruns: AtomicU64::new(0),
            overruns: AtomicU64::new(0),
            last_error: std::sync::Mutex::new(None),
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume_bits
            .store(volume.clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    pub fn set_delay_ms(&self, delay_ms: u32) {
        self.delay_ms.store(delay_ms.min(500), Ordering::Relaxed);
    }

    pub fn delay_ms(&self) -> u32 {
        self.delay_ms.load(Ordering::Relaxed)
    }

    pub fn set_buffer_ms(&self, buffer_ms: u32) {
        self.buffer_ms
            .store(buffer_ms.clamp(20, 250), Ordering::Relaxed);
    }

    pub fn set_drift_enabled(&self, enabled: bool) {
        self.drift_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_status(&self, status: OutputPlaybackStatus) {
        self.status_code
            .store(status_to_u8(status), Ordering::Release);
    }

    pub fn status(&self) -> OutputPlaybackStatus {
        u8_to_status(self.status_code.load(Ordering::Acquire))
    }

    pub fn set_error(&self, msg: Option<String>) {
        if let Ok(mut guard) = self.last_error.lock() {
            *guard = msg;
        }
    }

    pub fn snapshot(&self, ring_overruns: u64) -> OutputDeviceRuntimeState {
        let last_error = self.last_error.lock().ok().and_then(|g| g.clone());
        OutputDeviceRuntimeState {
            device_id: self.device_id.clone(),
            name: self.device_name.clone(),
            volume: self.volume(),
            muted: self.is_muted(),
            delay_ms: self.delay_ms(),
            status: self.status(),
            sample_rate: self.sample_rate.load(Ordering::Relaxed),
            channels: self.channels.load(Ordering::Relaxed) as u16,
            buffer_fill_percent: self.buffer_fill_x100.load(Ordering::Relaxed) as f32 / 100.0,
            drift_ppm: self.drift_ppm_x10.load(Ordering::Relaxed) as f32 / 10.0,
            underruns: self.underruns.load(Ordering::Relaxed),
            overruns: self.overruns.load(Ordering::Relaxed) + ring_overruns,
            estimated_latency_ms: self.estimated_latency_x10.load(Ordering::Relaxed) as f32 / 10.0,
            last_error,
        }
    }
}

fn status_to_u8(status: OutputPlaybackStatus) -> u8 {
    match status {
        OutputPlaybackStatus::Pending => 0,
        OutputPlaybackStatus::Buffering => 1,
        OutputPlaybackStatus::Playing => 2,
        OutputPlaybackStatus::DeviceDisconnected => 3,
        OutputPlaybackStatus::Reconnecting => 4,
        OutputPlaybackStatus::Error => 5,
    }
}

fn u8_to_status(code: u8) -> OutputPlaybackStatus {
    match code {
        0 => OutputPlaybackStatus::Pending,
        1 => OutputPlaybackStatus::Buffering,
        2 => OutputPlaybackStatus::Playing,
        3 => OutputPlaybackStatus::DeviceDisconnected,
        4 => OutputPlaybackStatus::Reconnecting,
        _ => OutputPlaybackStatus::Error,
    }
}

/// Dedicated WASAPI playback thread handle for a single secondary physical endpoint.
pub struct OutputPlaybackWorker {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    pub controls: Arc<OutputControlBlock>,
}

impl OutputPlaybackWorker {
    pub fn start<E>(
        controls: Arc<OutputControlBlock>,
        mut consumer: FrameRingConsumer,
        src_rate: u32,
        src_channels: u16,
        mut on_disconnect: E,
    ) -> Result<Self, AudioError>
    where
        E: FnMut(String, OutputPlaybackStatus, String) + Send + 'static,
    {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop_flag);
        let thread_controls = Arc::clone(&controls);

        let (tx_init, rx_init) = std::sync::mpsc::channel::<Result<(u32, u16), AudioError>>();

        let handle = thread::Builder::new()
            .name(format!(
                "dualaudio-playback-{}",
                sanitize_thread_name(&controls.device_name)
            ))
            .spawn(move || {
                thread_controls.set_status(OutputPlaybackStatus::Pending);
                let init = match init_render_client(&thread_controls.device_id) {
                    Ok(res) => res,
                    Err(err) => {
                        let msg = err.to_string();
                        thread_controls.set_status(OutputPlaybackStatus::Error);
                        thread_controls.set_error(Some(msg.clone()));
                        let _ = tx_init.send(Err(err));
                        return;
                    }
                };

                let (audio_client, render_client, h_event, dst_rate, dst_channels, buffer_frames) =
                    init;
                thread_controls
                    .sample_rate
                    .store(dst_rate, Ordering::Relaxed);
                thread_controls
                    .channels
                    .store(dst_channels as u32, Ordering::Relaxed);

                let drift_enabled = thread_controls.drift_enabled.load(Ordering::Relaxed);
                let mut resampler = match StreamResampler::new(
                    src_rate,
                    dst_rate,
                    dst_channels as usize,
                    256,
                    drift_enabled,
                ) {
                    Ok(r) => r,
                    Err(err) => {
                        thread_controls.set_status(OutputPlaybackStatus::Error);
                        thread_controls.set_error(Some(err.to_string()));
                        let _ = tx_init.send(Err(err));
                        return;
                    }
                };

                let mut delay_line = DelayLine::new(
                    dst_rate,
                    dst_channels as usize,
                    500,
                    thread_controls.delay_ms(),
                );
                let mut sync_ctrl = SyncController::new(
                    ((src_rate as u64 * thread_controls.buffer_ms.load(Ordering::Relaxed) as u64)
                        / 1000) as usize,
                    3500.0,
                );

                // Pre-allocate real-time scratch buffers outside the render loop.
                let scratch_cap = buffer_frames.max(2048) * 4;
                let mut src_pull_buf = vec![0.0_f32; scratch_cap * src_channels as usize];
                let mut mapped_buf = vec![0.0_f32; scratch_cap * dst_channels as usize];
                let mut resampled_queue =
                    Vec::<f32>::with_capacity(scratch_cap * dst_channels as usize);
                let mut render_f32 = vec![0.0_f32; buffer_frames * dst_channels as usize];
                let mut render_bytes = vec![0_u8; buffer_frames * dst_channels as usize * 4];

                if let Err(err) = audio_client.start_stream() {
                    let msg = format!(
                        "Failed to start WASAPI playback on '{}': {err}",
                        thread_controls.device_name
                    );
                    thread_controls.set_status(OutputPlaybackStatus::Error);
                    thread_controls.set_error(Some(msg.clone()));
                    let _ = tx_init.send(Err(AudioError::PlaybackInit {
                        device: thread_controls.device_name.clone(),
                        reason: msg,
                    }));
                    return;
                }

                thread_controls.set_status(OutputPlaybackStatus::Buffering);
                let _ = tx_init.send(Ok((dst_rate, dst_channels)));

                let mut prebuffered = false;

                while !thread_stop.load(Ordering::Acquire) {
                    if h_event.wait_for_event(50).is_err() {
                        // Event timeout: verify stream didn't invalidate; continue cleanly if idle.
                        if thread_stop.load(Ordering::Acquire) {
                            break;
                        }
                        continue;
                    }

                    let avail_frames = match audio_client.get_available_space_in_frames() {
                        Ok(frames) => frames as usize,
                        Err(err) => {
                            let status = classify_wasapi_disconnect(&err);
                            let msg = format!("WASAPI render error: {err}");
                            thread_controls.set_status(status);
                            thread_controls.set_error(Some(msg.clone()));
                            on_disconnect(thread_controls.device_id.clone(), status, msg);
                            break;
                        }
                    };

                    if avail_frames == 0 {
                        continue;
                    }

                    let target_buf_ms = thread_controls.buffer_ms.load(Ordering::Relaxed);
                    let target_src_frames =
                        ((src_rate as u64 * target_buf_ms as u64) / 1000).max(128) as usize;
                    sync_ctrl.set_target_frames(target_src_frames);

                    // Wait until jitter buffer reaches half target before unmuting initial output.
                    if !prebuffered {
                        if consumer.available_frames() >= target_src_frames / 2 {
                            prebuffered = true;
                            thread_controls.set_status(OutputPlaybackStatus::Playing);
                        } else {
                            let zero_samples = avail_frames * dst_channels as usize;
                            let zero_bytes = zero_samples * 4;
                            if render_bytes.len() < zero_bytes {
                                render_bytes.resize(zero_bytes, 0);
                            }
                            render_bytes[..zero_bytes].fill(0);
                            if let Err(err) =
                                render_client.write_to_device(&render_bytes[..zero_bytes], None)
                            {
                                let status = classify_wasapi_disconnect(&err);
                                let msg = format!("WASAPI render write failed: {err}");
                                thread_controls.set_status(status);
                                thread_controls.set_error(Some(msg.clone()));
                                on_disconnect(thread_controls.device_id.clone(), status, msg);
                                break;
                            }
                            continue;
                        }
                    }

                    // Update dynamic controls lock-free.
                    delay_line.set_delay_ms(thread_controls.delay_ms());
                    let ring_fill_frames = consumer.available_frames();
                    thread_controls
                        .buffer_fill_x100
                        .store((consumer.fill_ratio() * 10_000.0) as u32, Ordering::Relaxed);

                    let wasapi_lat_ms = (buffer_frames as f32 / dst_rate as f32) * 1000.0;
                    let ring_lat_ms = (ring_fill_frames as f32 / src_rate as f32) * 1000.0;
                    let delay_lat_ms = thread_controls.delay_ms() as f32;
                    thread_controls.estimated_latency_x10.store(
                        ((wasapi_lat_ms + ring_lat_ms + delay_lat_ms) * 10.0) as u32,
                        Ordering::Relaxed,
                    );

                    if thread_controls.drift_enabled.load(Ordering::Relaxed) {
                        let (factor, ppm) = sync_ctrl.update(ring_fill_frames);
                        resampler.set_drift_factor(factor);
                        thread_controls
                            .drift_ppm_x10
                            .store((ppm * 10.0) as i32, Ordering::Relaxed);
                    } else {
                        resampler.set_drift_factor(1.0);
                        thread_controls.drift_ppm_x10.store(0, Ordering::Relaxed);
                    }

                    // Pull enough source frames from SPSC ring buffer to supply `avail_frames` output frames.
                    let dst_ch = dst_channels as usize;
                    let src_ch = src_channels as usize;
                    let ratio = dst_rate as f64 / src_rate as f64;
                    let needed_dst_frames =
                        avail_frames.saturating_sub(resampled_queue.len() / dst_ch);
                    let estimated_src_frames = ((needed_dst_frames as f64 / ratio).ceil() as usize
                        + 64)
                        .max(resampler.needed_input_frames());

                    let pull_frames = estimated_src_frames.min(consumer.available_frames());
                    if pull_frames > 0 {
                        let pull_src_samples = pull_frames * src_ch;
                        if src_pull_buf.len() < pull_src_samples {
                            src_pull_buf.resize(pull_src_samples, 0.0);
                        }
                        let read_frames =
                            consumer.pop_frames(&mut src_pull_buf[..pull_src_samples]);
                        if read_frames > 0 {
                            let mapped_samples = read_frames * dst_ch;
                            if mapped_buf.len() < mapped_samples {
                                mapped_buf.resize(mapped_samples, 0.0);
                            }
                            map_channels(
                                &src_pull_buf[..read_frames * src_ch],
                                src_ch,
                                &mut mapped_buf[..mapped_samples],
                                dst_ch,
                            );
                            resampler.push_input(&mapped_buf[..mapped_samples]);
                            let _ = resampler.process_available(&mut resampled_queue);
                        }
                    }

                    let out_samples_needed = avail_frames * dst_ch;
                    if render_f32.len() < out_samples_needed {
                        render_f32.resize(out_samples_needed, 0.0);
                    }

                    let available_out_samples = resampled_queue.len().min(out_samples_needed);
                    if available_out_samples > 0 {
                        render_f32[..available_out_samples]
                            .copy_from_slice(&resampled_queue[..available_out_samples]);
                        resampled_queue.drain(..available_out_samples);
                    }
                    if available_out_samples < out_samples_needed {
                        render_f32[available_out_samples..out_samples_needed].fill(0.0);
                        let missing_frames = (out_samples_needed - available_out_samples) / dst_ch;
                        if missing_frames > 0 {
                            thread_controls
                                .underruns
                                .fetch_add(missing_frames as u64, Ordering::Relaxed);
                        }
                    }

                    // Apply configurable sync offset, mute, and volume + soft clamp.
                    delay_line.process_in_place(&mut render_f32[..out_samples_needed]);
                    apply_gain_and_mute(
                        &mut render_f32[..out_samples_needed],
                        thread_controls.volume(),
                        thread_controls.is_muted(),
                    );

                    let out_bytes_len = out_samples_needed * 4;
                    if render_bytes.len() < out_bytes_len {
                        render_bytes.resize(out_bytes_len, 0);
                    }
                    f32_slice_to_le_bytes(
                        &render_f32[..out_samples_needed],
                        &mut render_bytes[..out_bytes_len],
                    );

                    if let Err(err) =
                        render_client.write_to_device(&render_bytes[..out_bytes_len], None)
                    {
                        let status = classify_wasapi_disconnect(&err);
                        let msg = format!("WASAPI render write failed: {err}");
                        thread_controls.set_status(status);
                        thread_controls.set_error(Some(msg.clone()));
                        on_disconnect(thread_controls.device_id.clone(), status, msg);
                        break;
                    }
                }

                let _ = audio_client.stop_stream();
            })
            .map_err(|e| AudioError::PlaybackInit {
                device: controls.device_name.clone(),
                reason: format!("Failed to spawn playback thread: {e}"),
            })?;

        match rx_init.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(_)) => Ok(Self {
                stop_flag,
                handle: Some(handle),
                controls,
            }),
            Ok(Err(e)) => {
                stop_flag.store(true, Ordering::Release);
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                stop_flag.store(true, Ordering::Release);
                let _ = handle.join();
                Err(AudioError::PlaybackInit {
                    device: controls.device_name.clone(),
                    reason: "Timed out initializing WASAPI playback stream".to_string(),
                })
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

impl Drop for OutputPlaybackWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

type InitializedRender = (
    AudioClient,
    AudioRenderClient,
    wasapi::Handle,
    u32,
    u16,
    usize,
);

fn init_render_client(device_id: &str) -> Result<InitializedRender, AudioError> {
    ensure_com_mta()?;

    let enumerator = DeviceEnumerator::new().map_err(|e| AudioError::PlaybackInit {
        device: device_id.to_string(),
        reason: format!("DeviceEnumerator::new failed: {e}"),
    })?;

    let device: Device = enumerator
        .get_device(device_id)
        .map_err(|_| AudioError::DeviceNotFound(device_id.to_string()))?;

    let device_name = device
        .get_friendlyname()
        .unwrap_or_else(|_| device_id.to_string());

    let mut audio_client = device
        .get_iaudioclient()
        .map_err(|e| AudioError::PlaybackInit {
            device: device_name.clone(),
            reason: format!("get_iaudioclient failed: {e}"),
        })?;

    let mix_format = audio_client
        .get_mixformat()
        .map_err(|e| AudioError::PlaybackInit {
            device: device_name.clone(),
            reason: format!("get_mixformat failed: {e}"),
        })?;

    let rate = mix_format.get_samplespersec();
    let channels = mix_format.get_nchannels();
    let (_, min_period_hns) = audio_client
        .get_device_period()
        .unwrap_or((100_000, 100_000));

    let is_native_float32 = matches!(mix_format.get_subformat(), Ok(SampleType::Float))
        && mix_format.get_bitspersample() == 32;

    let (render_format, mode) = if is_native_float32 {
        (
            mix_format,
            StreamMode::EventsShared {
                autoconvert: false,
                buffer_duration_hns: min_period_hns.max(100_000),
            },
        )
    } else {
        (
            WaveFormat::new(
                32,
                32,
                SampleType::Float,
                rate as usize,
                channels as usize,
                None,
            ),
            StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: min_period_hns.max(100_000),
            },
        )
    };

    audio_client
        .initialize_client(&render_format, wasapi::Direction::Render, mode, None)
        .map_err(|e| AudioError::PlaybackInit {
            device: device_name.clone(),
            reason: format!("initialize_client (render) failed: {e}"),
        })?;

    let h_event = audio_client
        .set_get_eventhandle()
        .map_err(|e| AudioError::PlaybackInit {
            device: device_name.clone(),
            reason: format!("set_get_eventhandle failed: {e}"),
        })?;

    let buffer_frames = audio_client.get_buffer_size().unwrap_or(1024).max(128) as usize;
    let render_client =
        audio_client
            .get_audiorenderclient()
            .map_err(|e| AudioError::PlaybackInit {
                device: device_name,
                reason: format!("get_audiorenderclient failed: {e}"),
            })?;

    Ok((
        audio_client,
        render_client,
        h_event,
        rate,
        channels,
        buffer_frames,
    ))
}

fn classify_wasapi_disconnect(err: &WasapiError) -> OutputPlaybackStatus {
    match err {
        WasapiError::Windows(win_err)
            if win_err.code() == AUDCLNT_E_DEVICE_INVALIDATED
                || win_err.code() == AUDCLNT_E_RESOURCES_INVALIDATED
                || win_err.code() == AUDCLNT_E_ENDPOINT_CREATE_FAILED
                || win_err.code() == AUDCLNT_E_SERVICE_NOT_RUNNING =>
        {
            OutputPlaybackStatus::DeviceDisconnected
        }
        WasapiError::DeviceNotFound(_) => OutputPlaybackStatus::DeviceDisconnected,
        _ => OutputPlaybackStatus::Error,
    }
}

/// Applies per-output mute and gain with soft-limiting to prevent digital harsh clipping.
pub fn apply_gain_and_mute(samples: &mut [f32], volume: f32, muted: bool) {
    if muted || volume <= 0.0001 {
        samples.fill(0.0);
        return;
    }
    let gain = volume.clamp(0.0, 1.5);
    if (gain - 1.0).abs() < 1e-4 {
        for s in samples.iter_mut() {
            *s = s.clamp(-1.0, 1.0);
        }
        return;
    }
    for s in samples.iter_mut() {
        let scaled = *s * gain;
        *s = if scaled.abs() > 0.98 {
            scaled.tanh()
        } else {
            scaled
        };
    }
}

fn f32_slice_to_le_bytes(src: &[f32], dst: &mut [u8]) {
    let (chunks, _) = dst.as_chunks_mut::<4>();
    for (sample, out_chunk) in src.iter().zip(chunks) {
        *out_chunk = sample.to_le_bytes();
    }
}

fn sanitize_thread_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(20)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_and_mute_apply_cleanly() {
        let mut samples = [0.5_f32, -0.5, 0.8, -0.8];
        apply_gain_and_mute(&mut samples, 0.5, false);
        assert!((samples[0] - 0.25).abs() < 1e-5);
        assert!((samples[1] + 0.25).abs() < 1e-5);

        apply_gain_and_mute(&mut samples, 1.0, true);
        assert_eq!(samples, [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn boost_volume_soft_limits_instead_of_wrapping() {
        let mut samples = [0.9_f32, -0.9];
        apply_gain_and_mute(&mut samples, 1.5, false);
        assert!(samples[0] <= 1.0 && samples[0] > 0.85);
        assert!(samples[1] >= -1.0 && samples[1] < -0.85);
    }
}
