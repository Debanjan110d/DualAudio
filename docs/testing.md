# DualAudio Testing Strategy & Report

## 1. Automated Tests

### Rust Unit & Integration Tests (`cargo test`)
Run from `D:\projects\DualAudio`:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Covers:
- **Audio state & validation** (`audio_state.rs`): buffer bounds (`20–250 ms`), volume (`0.0–1.5`), delay (`0–500 ms`), valid state transitions.
- **Ring buffer isolation** (`audio_buffer.rs`, `tests/engine_integration.rs`): frame-aligned push/pop, bounded capacity overrun handling, slow-consumer isolation.
- **PCM conversion & RMS** (`capture.rs`): Float32, Int16, Int24 packed, Int32 conversion, dBFS calculation, and host WASAPI loopback start/stop smoke test.
- **Channel mapping & resampling** (`resampler.rs`): mono→stereo, 5.1 surround→stereo, 44.1 kHz → 48 kHz asynchronous resampling.
- **Synchronization** (`synchronization.rs`): `DelayLine` frame offset accuracy and `SyncController` deadband/drift correction.
- **Volume & limiting** (`playback.rs`): mute zeroing, attenuation, and soft-limiting at 150% gain.
- **Device classification & safety** (`device_manager.rs`, `safety.rs`, `tests/engine_integration.rs`): Bluetooth/USB/HDMI/headphone classification, feedback-loop rejection (`FeedbackLoopPrevented`), missing-device isolation, repeated start/stop cycles, and read-only Windows default endpoint invariance.

### Frontend Tests (`npm test`)
```powershell
npm test
```
Covers dashboard rendering, primary/secondary separation, selection toggles, volume/mute controls, start/stop lifecycle, safety banner display, settings updates, and error handling (`src/App.test.jsx`).

---

## 2. Manual Hardware Verification (Developer Required)

Physical listening, Bluetooth wireless behavior, and long-duration playback require physical hardware and human verification:

- **Test A:** Bluetooth default + wired secondary headphones (verify both play YouTube/media audio).
- **Test B:** Wired default + Bluetooth secondary headphones (verify both play).
- **Test C:** Individual secondary volume slider and Mute button isolation.
- **Test D:** Disconnect Bluetooth mid-playback -> wired continues cleanly; reconnect Bluetooth -> device re-detected and resumed.
- **Test E:** Repeated Start/Stop cycles and clean app close/reopen (verify no background `dualaudio.exe` processes remain in Task Manager).
- **Test F:** Before/after Windows Sound Settings, Device Manager, Startup apps, Services, and in-app Settings → *Inspect Current Defaults* audit.
- **Test G:** 30–60 minute continuous playback endurance check observing dropouts, drift, CPU, and memory.
