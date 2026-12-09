# Contributing to DualAudio

Thank you for your interest in DualAudio!

## Development Prerequisites

- Windows 10 or Windows 11 (`x86_64-pc-windows-msvc`)
- Rust (`1.85+`) and Visual Studio Build Tools (**Desktop development with C++** + Windows 10/11 SDK)
- Node.js (`20+`) and `npm`

## Local Workflow

```powershell
npm install
npm run tauri dev
```

## Required Checks Before Opening a Pull Request

1. Frontend unit tests & build:
   ```powershell
   npm test
   npm run build
   ```
2. Rust formatting, linting, and tests:
   ```powershell
   cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
   cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --manifest-path src-tauri/Cargo.toml
   ```
3. Product website tests & build (if editing `website/`):
   ```powershell
   cd website
   npm test
   npm run build
   ```

## Hard Safety Rules for Contributors

Pull requests will not be accepted if they:
- Change Windows default playback/communications/recording devices without explicit user action.
- Introduce virtual audio drivers, Windows services, scheduled tasks, or silent startup entries.
- Require Administrator (`requireAdministrator`) privileges for normal operation.
- Expose raw audio buffers or unnecessary filesystem/shell permissions over Tauri IPC.
