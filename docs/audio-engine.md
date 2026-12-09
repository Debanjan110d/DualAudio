# DualAudio Audio Engine Reference

This document details the Rust audio engine under `src-tauri/src/audio/`.

## Module Breakdown

- **`errors.rs`**: Structured `AudioError` variants for COM initialization, device enumeration, feedback-loop prevention, capture/playback failures, format conversion, and safety checks.
- **`device_manager.rs`**:
  - Read-only `eRender` endpoint enumeration via `wasapi::DeviceEnumerator` (`0.28.0`) and `windows` (`0.62.2`).
  - Reads `PKEY_AudioEndpoint_FormFactor` and `DEVPKEY_Device_EnumeratorName` to classify `WiredHeadphones`, `Bluetooth`, `UsbAudio`, `Speakers`, `HdmiDisplay`, and `LineOut`.
  - `DeviceWatcher` runs an MTA COM thread with `DeviceEventCallbacks` (`IMMNotificationClient`) and debounces Windows hotplug/default-change notifications.
- **`audio_state.rs`**: Defines `EngineStatus`, `OutputPlaybackStatus`, `EngineSettings`, `OutputTargetConfig`, `EngineTelemetry`, and transition validation.
- **`audio_buffer.rs`**: Bounded lock-free SPSC `HeapRb<f32>` wrapper (`FrameRingProducer` / `FrameRingConsumer`) enforcing whole-frame alignment and tracking underrun/overrun counts.
- **`capture.rs`**:
  - `LoopbackCaptureSession` opens the active Windows default `eRender` (`Role::Console`) device in `Direction::Capture` + `StreamMode::EventsShared`, enabling `AUDCLNT_STREAMFLAGS_LOOPBACK`.
  - Converts 32-bit float, 16-bit int, packed 24-bit int, and 32-bit int PCM into canonical normalized `f32`.
  - Handles WASAPI idle silence timeouts and `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` without writing dummy audio to the primary device.
- **`resampler.rs`**:
  - `map_channels`: Zero-allocation channel routing (mono↔stereo, ITU-R BS.775 5.1/7.1→stereo downmix, stereo→multichannel).
  - `StreamResampler`: Real-time `rubato::Async<f32>` (`PolynomialDegree::Cubic`, `FixedAsync::Output`) with pre-allocated `InterleavedSlice` buffers.
- **`synchronization.rs`**:
  - `SyncController`: Smoothed proportional-integral clock-drift controller outputting micro-ratio adjustments (`±0.35%`) from jitter buffer fill feedback.
  - `DelayLine`: Pre-allocated circular delay buffer supporting `0–500 ms` per-output sync offsets.
- **`playback.rs`**:
  - `OutputPlaybackWorker`: Dedicated per-device WASAPI shared-mode render thread with pre-buffering, lock-free `OutputControlBlock` atomics (`volume`, `muted`, `delay_ms`), soft-limiting gain, and `AUDCLNT_E_DEVICE_INVALIDATED` isolation.
- **`audio_router.rs`**:
  - Coordinates `start`, `stop`, `add_output`, `remove_output`, live controls, `handle_devices_changed` (primary default rebind + secondary auto-reconnect), and RAII `Drop` cleanup.
