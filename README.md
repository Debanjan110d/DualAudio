# DualAudio

**DualAudio** is a lightweight, open-source Windows desktop application that lets two or more people listen to the same Windows system audio through different physical output devices simultaneously (for example, Bluetooth headphones + wired headphones).

- **Repository:** https://github.com/Debanjan110d/DualAudio
- **License:** [MIT](LICENSE)
- **Security & Non-Malicious Verification:** [SECURITY.md](SECURITY.md)

---

## How It Works

1. Windows continues playing audio normally through your current **default playback device** (the **primary output**).
2. DualAudio captures that audio using **WASAPI shared-mode loopback** (`AUDCLNT_STREAMFLAGS_LOOPBACK`) entirely in Rust.
3. DualAudio copies the captured audio to one or more **secondary output devices** with independent volume, mute, and sync-offset controls.

DualAudio never routes duplicated audio back into the active Windows default device, preventing feedback loops.

---

## Installation & Everyday Usage

- **Windows Installer (`DualAudio_0.1.0_x64-setup.exe`):**
  - Installs cleanly for the current user (`%LOCALAPPDATA%`) with **no administrator privileges required**.
  - Creates **Start Menu** and **Desktop** shortcuts just like standard Windows apps, plus a standard entry in Windows *Installed apps* for clean uninstallation.
- **Portable Executable (`dualaudio.exe`):**
  - Can be launched directly from any folder without installation.
- **System Tray Support:**
  - When *Run in Background Tray on Window Close* is enabled in Settings, closing the window minimizes DualAudio to the Windows system tray so audio duplication continues uninterrupted.
  - Left-click the tray icon to restore the window, or right-click and choose **Quit DualAudio** (or click **Quit** in the app header) to stop all audio streams and exit completely.

---

## Safety & Transparency (Not Malicious)

DualAudio is designed as a **temporary user-space audio layer**:

- **No virtual audio drivers** (no `.sys` kernel drivers installed).
- **No default device hijacking** (never modifies Windows default playback, communications, or recording endpoints).
- **No Windows Registry persistence, services, scheduled tasks, or auto-startup entries.**
- **No telemetry, analytics, or outbound network calls** from the desktop app.
- **Pre/post snapshot check** (`src-tauri/src/safety.rs`) verifies Windows audio defaults remain unchanged after stopping.

> **Note on Windows SmartScreen:** Because indie open-source binaries are not signed with a paid EV code-signing certificate, Windows SmartScreen may show *"Unknown publisher"* when first running a downloaded `.exe`. You can audit every line of Rust and React code in this repository and build from source using [docs/building.md](docs/building.md) and [SECURITY.md](SECURITY.md).

---

## Supported Devices

- Wired headphones & headsets
- Bluetooth A2DP headphones & speakers
- USB headphones & USB DACs
- Built-in & external desktop speakers
- HDMI / DisplayPort audio outputs

---

## Known Limitations

- **Bluetooth Latency:** Bluetooth A2DP hardware/stack buffering typically adds 150–300 ms of latency downstream of Windows. User-space software cannot eliminate wireless codec latency, though DualAudio provides per-output **Sync Offset (0–500 ms)** controls to align secondary devices when needed.
- **Primary Device Delay:** Because Windows drives the primary default device directly for zero-interference playback, DualAudio can delay secondary outputs relative to each other, not the primary default device itself.
- **No Arbitrary Per-App Routing:** Version 0.1 duplicates the Windows default playback mix rather than routing independent apps to separate outputs.

---

## Project Structure

- `src/` — React (JavaScript) + Vite + Tailwind CSS desktop UI
- `src-tauri/` — Rust backend & WASAPI audio engine
- `website/` — Standalone DualAudio product landing page
- `docs/` — Architecture, audio engine, safety, testing, and build documentation

## Building, Testing & Contributing

- [docs/building.md](docs/building.md) — Build & packaging instructions
- [docs/architecture.md](docs/architecture.md) — Threading, buffering & synchronization design
- [docs/audio-engine.md](docs/audio-engine.md) — Rust audio module breakdown
- [docs/system-safety.md](docs/system-safety.md) — Non-modification guarantees
- [docs/testing.md](docs/testing.md) — Automated & manual hardware test plan
- [CONTRIBUTING.md](CONTRIBUTING.md) & [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## Support — Buy me a chai

DualAudio is free and open source. If it saved you from fighting virtual audio cables, consider supporting ongoing maintenance:

[![Buy me a chai](https://img.shields.io/badge/Buy_me_a_chai-%23FFC436?style=for-the-badge&logoColor=black&labelColor=FFC436)](https://buymeachai.in/debanjan110d)
