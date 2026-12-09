# Building & Packaging DualAudio

## Prerequisites (Windows)

- **Rust** (`1.85+`, verified on `1.99.1`, `x86_64-pc-windows-msvc`)
- **Visual Studio Build Tools** with **Desktop development with C++** (MSVC linker `link.exe` + Windows 10/11 SDK)
- **Node.js** (`20+`, verified on `24.18.0`) & `npm`
- **WebView2 Runtime** (pre-installed on Windows 11 and modern Windows 10)

## Development

```powershell
cd D:\projects\DualAudio
npm install
npm run tauri dev
```

## Verification Checks

```powershell
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Production Build & Installer

```powershell
npm run tauri build
```

Artifacts produced under `src-tauri/target/release/`:
- **Portable executable:** `src-tauri/target/release/dualaudio.exe`
- **Per-user NSIS installer (no administrator privileges required):** `src-tauri/target/release/bundle/nsis/DualAudio_0.1.0_x64-setup.exe`

## Installation & Uninstallation

- **Installer:** Run `DualAudio_0.1.0_x64-setup.exe`. It installs strictly for the current user (`%LOCALAPPDATA%`) without requesting UAC elevation, creates **Start Menu** and **Desktop** shortcuts, registers a standard Windows uninstaller, and installs zero virtual audio drivers, services, or startup entries.
- **Portable:** Copy `dualaudio.exe` to any folder and launch it directly.
- **Background Tray & Exit:** Closing the window hides DualAudio to the Windows system tray when *Run in Background Tray on Window Close* is enabled. Clicking **Quit** in the window header or **Quit DualAudio** in the tray menu stops audio routing and exits the process completely.
- **Uninstall:** Remove via Windows *Installed apps* (which also removes the Start Menu and Desktop shortcuts), or delete the portable `dualaudio.exe`.

## Product Website (`website/`)

```powershell
cd D:\projects\DualAudio\website
npm install
npm test
npm run build
```
