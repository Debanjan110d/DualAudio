# DualAudio

**DualAudio** is a lightweight, open-source Windows desktop application that lets two or more people listen to the same Windows system audio through different physical output devices simultaneously (for example, Bluetooth headphones + wired headphones).

## How It Works

1. Windows continues playing audio normally through your current **default playback device** (the **primary output**).
2. DualAudio captures that audio using **WASAPI shared-mode loopback** entirely in Rust.
3. DualAudio copies the captured audio to one or more **secondary output devices** with independent volume, mute, and sync-offset controls.

DualAudio never routes duplicated audio back into the active Windows default device, never alters your Windows default audio settings, and never installs virtual audio drivers.

## Supported Devices

- Wired headphones & headsets
- Bluetooth A2DP headphones & speakers
- USB headphones & USB DACs
- Built-in & external desktop speakers
- HDMI / DisplayPort audio outputs

## Known Limitations

- **Bluetooth Latency:** Bluetooth A2DP hardware/stack buffering typically adds 150–300 ms of latency downstream of Windows. User-space software cannot eliminate wireless codec latency, though DualAudio provides per-output **Sync Offset (0–500 ms)** controls to align secondary devices when needed.
- **Primary Device Delay:** Because Windows drives the primary default device directly for zero-interference playback, DualAudio can delay secondary outputs relative to each other, not the primary default device itself.
- **No Arbitrary Per-App Routing:** Version 0.1 duplicates the Windows default playback mix rather than routing independent apps to separate outputs.

## Building & Testing

See [docs/building.md](docs/building.md), [docs/architecture.md](docs/architecture.md), [docs/audio-engine.md](docs/audio-engine.md), [docs/system-safety.md](docs/system-safety.md), and [docs/testing.md](docs/testing.md).

## Contributing & Reporting Bugs

1. Verify `npm test`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` pass before opening a pull request.
2. When reporting audio issues, include your Windows version, primary default device, secondary output device(s), sample rates shown in DualAudio, and steps to reproduce.
