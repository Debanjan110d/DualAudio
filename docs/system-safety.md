# DualAudio System Safety Guarantees

DualAudio operates strictly as a **temporary, user-space audio-routing layer**.

## Prohibited Operations (Verified by Design)

DualAudio never:
1. Changes the Windows default playback, communications, or recording device.
2. Calls `IPolicyConfig` or undocumented Windows endpoint policy APIs.
3. Writes audio routing settings to the Windows Registry.
4. Installs virtual audio drivers or creates virtual playback/recording endpoints.
5. Installs Windows services, scheduled tasks, or startup entries.
6. Requests administrator elevation (`requireAdministrator`).
7. Modifies Windows system volume or mutes physical Windows endpoints.
8. Leaves background processes running after window close.

## Verification Mechanism

- `src-tauri/src/safety.rs` takes a read-only snapshot of Windows default endpoints (`eConsole`, `eMultimedia`, `eCommunications` for both `eRender` and `eCapture`) and active render endpoint IDs before starting capture and again after stopping capture.
- The `verify_unchanged` check asserts that default endpoint IDs and enumerated hardware endpoints remain identical across every start/stop cycle.
- Tauri capabilities (`src-tauri/capabilities/default.json`) grant only `core:default`—no shell, filesystem write, or process execution permissions are exposed to the frontend.
