# Security & Transparency Policy

## Why DualAudio Is Safe (Not Malicious)

Audio routing utilities on Windows often raise understandable caution because many tools install kernel drivers, require Administrator privileges, or alter system settings. **DualAudio intentionally avoids all of those practices:**

1. **100% Open Source & Auditable:** All Rust audio code (`src-tauri/src/audio/`), Tauri bindings (`src-tauri/src/`), and React frontend (`src/`) are completely open in this repository under the MIT License. You can inspect every line and compile from source.
2. **Zero Kernel / Virtual Audio Drivers:** DualAudio does not install `.sys` drivers, virtual audio cables, or WDM filters.
3. **Zero Administrator Privileges:** Neither the per-user NSIS installer (`installMode: "currentUser"`) nor `dualaudio.exe` requests UAC elevation.
4. **Zero Permanent Windows Changes:** DualAudio uses standard documented user-space Windows Core Audio / WASAPI APIs (`IMMDeviceEnumerator` read-only queries + `IAudioClient` shared-mode `AUDCLNT_STREAMFLAGS_LOOPBACK` and render streams). It never modifies default playback/communications/recording devices, never writes audio routing keys to the Registry, and never registers Windows services, scheduled tasks, or startup entries.
5. **Pre/Post System State Verification:** `src-tauri/src/safety.rs` snapshots Windows default audio roles before starting capture and verifies they are unchanged when duplication stops.
6. **Zero Telemetry or Network Access:** The desktop application makes zero outbound network requests, collects no analytics, and restricts Tauri IPC capabilities strictly to `core:default` (`src-tauri/capabilities/default.json` — no arbitrary shell or filesystem write permissions exposed to the frontend).
7. **Clean Process Exit:** Closing the window hides DualAudio to the system tray only while running (if enabled in Settings). Clicking **Quit** in the header or **Quit DualAudio** in the tray menu stops all audio streams, unregisters COM callbacks, and terminates `dualaudio.exe` completely.

## Windows SmartScreen Notice on Unsigned Releases

Open-source indie Windows builds that are not signed with a paid EV Code Signing certificate may trigger a **"Windows protected your PC" (Unknown publisher)** SmartScreen prompt when first downloaded.

If you prefer not to run prebuilt binaries, you can verify the source code yourself and compile locally:

```powershell
git clone https://github.com/Debanjan110d/DualAudio.git
cd DualAudio
npm install
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

## Reporting a Security Vulnerability

If you discover a security issue (for example, an IPC boundary issue or unintended file/system access), please **do not** disclose it in a public issue before a fix is available. Open a private security advisory via GitHub Security Advisories on `https://github.com/Debanjan110d/DualAudio/security/advisories/new` with steps to reproduce.
