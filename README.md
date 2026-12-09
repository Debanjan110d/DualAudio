# DualAudio

**DualAudio** is a lightweight, open-source Windows desktop application for playing the same system audio through multiple physical audio output devices simultaneously (for example, Bluetooth headphones + wired headphones).

## How It Works

1. Windows continues playing audio normally through your existing **default playback device** (the primary output).
2. DualAudio captures that audio using **WASAPI shared-mode loopback** in Rust.
3. DualAudio duplicates the captured audio to one or more **secondary output devices** with independent volume and mute controls.

DualAudio operates strictly as a temporary user-space routing layer: it never changes your Windows default devices, never installs virtual audio drivers, and never requires administrator privileges.

## Current Status

- **Phase 0:** Architecture & system-safety baseline documented ([docs/architecture.md](docs/architecture.md), [docs/system-safety.md](docs/system-safety.md)).
- **Phase 1:** Tauri 2 + React (JavaScript) + Vite + Tailwind CSS + Rust application shell initialized.
- **Next:** Phase 2 — Read-only Windows audio device enumeration and live hotplug notifications.

## Development Commands

```powershell
# Install frontend dependencies
npm install

# Run frontend unit tests
npm test

# Run Tauri development window
npm run tauri dev

# Run Rust checks
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml

# Production build
npm run tauri build
```
