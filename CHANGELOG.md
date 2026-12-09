# Changelog

All notable changes to DualAudio are documented in this file.

## [0.1.0] - 2026-12-09

### Added
- **Phase 0 & 1:** Documented architecture and system-safety baseline (`docs/architecture.md`, `docs/system-safety.md`); initialized Tauri 2 + React (JavaScript) + Vite + Tailwind CSS v4 shell.
- **Phase 2:** Read-only Windows Core Audio `eRender` device enumeration, form-factor/bus classification (`Bluetooth`, `WiredHeadphones`, `UsbAudio`, `Speakers`, `HdmiDisplay`), `IMMNotificationClient` live watcher, and pre/post Windows snapshot safety verification (`safety.rs`).
- **Phase 3:** WASAPI shared-mode loopback capture (`capture.rs`) supporting Float32/Int16/Int24/Int32 PCM, silence/discontinuity handling, dBFS level telemetry, and bounded lock-free SPSC ring buffers (`audio_buffer.rs`).
- **Phase 4 & 5:** Multi-device playback engine (`playback.rs`, `audio_router.rs`), ITU-R channel mapping and `rubato` asynchronous resampling (`resampler.rs`), PI clock-drift compensation and per-output delay offset (`synchronization.rs`), dynamic add/remove outputs, and automatic disconnection/reconnection recovery.
- **Phase 6:** Complete Dashboard & Settings UI (`PrimarySourceCard`, `OutputDeviceCard`, `DeviceList`, `SettingsPage`), per-output volume/mute/sync-offset controls, and in-app read-only system safety inspector.
- **Phase 7 & 8:** Automated unit, integration, and Vitest test suites, full documentation suite (`docs/*`), portable `dualaudio.exe`, and non-admin per-user NSIS Windows installer with Start Menu and Desktop shortcuts.
- **Desktop Polish & Open Source:** Custom rounded headphones app/tray icon, Windows system tray with minimize-to-tray and explicit Quit, **Buy Me a Chai** support integration, standalone product landing page (`website/`), and open-source governance files (`LICENSE`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`).
