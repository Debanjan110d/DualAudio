# DualAudio System Architecture

**Status:** Phase 0 Deliverable (Design Baseline)  
**Target Platform:** Windows 10 / Windows 11 (`x86_64-pc-windows-msvc`)  
**Stack:** Tauri 2.x, React (JavaScript), Vite, Tailwind CSS, Rust (`wasapi` + `windows` + `ringbuf` + `rubato`)

---

## 1. Design Objectives & Constraints

DualAudio duplicates the system audio playing on the user's current Windows default playback device to one or more additional physical output devices (wired headphones, Bluetooth headphones, USB DACs, external speakers, HDMI outputs) simultaneously.

### Non-Negotiable Safety Rules
1. **No permanent system modifications:** DualAudio never alters the Windows default playback, communications, or recording devices, never writes audio routing keys to the registry, never installs virtual audio drivers, never registers Windows services or scheduled tasks, and never requires administrator privileges.
2. **Temporary session model:** All WASAPI capture and render sessions exist only while duplication is active and are released deterministically on Stop, device removal, panic, or application exit.
3. **Feedback prevention:** The active Windows default playback endpoint remains the **primary output** driven by Windows itself. DualAudio never opens a render stream on that same endpoint.
4. **Native audio path:** All audio capture, buffering, conversion, mixing/gain, and playback execute strictly in Rust. Raw audio buffers never cross Tauri IPC.

---

## 2. Audio Capture Mechanism (WASAPI Loopback)

DualAudio captures system audio using Windows **WASAPI Shared-Mode Loopback** (`AUDCLNT_STREAMFLAGS_LOOPBACK`) via the `wasapi` (`0.28.0`) crate and `windows` (`0.62.2`):

1. **Endpoint Resolution:** Query `IMMDeviceEnumerator` (`DeviceEnumerator::new()`) for the current default `eRender` endpoint (`Role::Console`). Record its stable endpoint ID (`IMMDevice::GetId`) and native shared-mode mix format (`IAudioClient::GetMixFormat`).
2. **Loopback Initialization:** Initialize the render endpoint's `IAudioClient` in `Direction::Capture` + `ShareMode::Shared` (`StreamMode::EventsShared` with `autoconvert: false` when capturing at native mix format, falling back safely if needed).
3. **Packet Retrieval (`IAudioCaptureClient`):**
   - Wait on the WASAPI capture event handle with a bounded timeout (e.g., 20 ms).
   - **Why bounded timeout:** On Windows, WASAPI loopback stops firing buffer events when no application is actively rendering audio. A bounded wait prevents the capture thread from hanging on shutdown or stalling downstream state checks.
   - Inspect `BufferInfo`:
     - If `flags.silent` is set, push zeroed frames corresponding to the returned frame count.
     - If `flags.data_discontinuity` is set, record a discontinuity counter and allow downstream ring buffers to re-align without crashing.
   - Normalize incoming samples into DualAudio's canonical internal representation (`f32` interleaved frames at the capture sample rate and channel count).

---

## 3. Playback Mechanism (Multi-Device Independent Render)

Each selected secondary output device runs an independent WASAPI shared-mode render pipeline:

1. **Endpoint Activation:** Activate `IMMDevice` by its stable Windows endpoint ID (`DeviceEnumerator::get_device(&id)`). Reject any request whose ID matches the active primary default endpoint.
2. **Format Negotiation & Conversion:**
   - Query the secondary device's native mix format (`get_mixformat`) and device period (`get_device_period`).
   - Initialize `AudioClient` in `StreamMode::EventsShared` (`Direction::Render`).
   - Apply **explicit channel mapping** in Rust (e.g., 5.1/7.1 or stereo source -> stereo or mono target) and **sample-rate conversion** (`rubato` / WASAPI `autoconvert`) when the secondary device's sample rate differs from the capture rate.
3. **Per-Output DSP & Controls:**
   - **Volume:** Linear/perceptual gain multiplier (`0.0..=1.5` or `0.0..=1.0` clamped with soft limiting) applied directly in the render thread using an `AtomicU32` (stored `f32` bits) — lock-free and UI-independent.
   - **Mute:** `AtomicBool` checked per render quantum; outputs zeroed frames while keeping stream timing intact.
4. **Isolation:** Each output owns its own thread, `AudioClient`, `AudioRenderClient`, and `ringbuf` consumer. An error (`AUDCLNT_E_DEVICE_INVALIDATED`) on one Bluetooth headset stops only that worker and never interrupts other outputs or the capture thread.

---

## 4. Data Flow

```text
  Windows Apps ─► Windows Audio Engine ─► Primary Default Endpoint (hears original audio)
                                               │
                                  WASAPI Loopback (Shared Mode)
                                               │
                                               ▼
                                    [ Capture Thread (Rust) ]
                                    Normalize -> Canonical f32
                                               │
                                               ▼
                                    [ Router Fan-Out Stage ]
                       ┌───────────────────────┴───────────────────────┐
                       ▼                                               ▼
        [ Bounded SPSC RingBuf #1 ]                     [ Bounded SPSC RingBuf #2 ]
                       │                                               │
                       ▼                                               ▼
       [ Output Worker #1 (Wired) ]                   [ Output Worker #2 (Bluetooth) ]
       Channel Map + Resample + Gain                  Channel Map + Resample + Gain
                       │                                               │
                       ▼                                               ▼
         WASAPI AudioRenderClient #1                     WASAPI AudioRenderClient #2
```

**Tauri IPC Boundary:**
- Frontend (`React`) ──`invoke(...)`──► Rust Tauri Commands (`list_devices`, `start_duplication`, `stop_duplication`, `set_output_volume`, `set_output_mute`, `set_output_delay`, `get_engine_status`)
- Rust Event Dispatcher ──`app.emit(...)`──► Frontend (`devices-changed`, `engine-status`, `output-status`, `engine-error`)

---

## 5. Threading Model

| Thread | Responsibility | Real-Time Constraints |
| :--- | :--- | :--- |
| **Tauri / WebView UI Thread** | Renders React interface; dispatches user commands. | Never touches audio buffers or WASAPI COM objects. |
| **Device Watcher Thread** | Owns `DeviceEnumerator` + `DeviceEventCallbacks` (`IMMNotificationClient`, MTA COM). | Event-driven OS callbacks; forwards device add/remove/state/default-change events via channel. |
| **Engine Coordinator** | Manages `AudioRouter` state machine (`Idle`, `Initializing`, `Capturing`, `Stopping`, `Error`) and pre/post system safety snapshots. | Runs off the audio threads; spawns/joins capture and output threads cleanly. |
| **Capture Thread (1)** | Initializes MTA COM, pulls loopback frames, normalizes to canonical `f32`, writes to each active output's `ringbuf` producer. | Pre-allocated scratch buffers; zero heap allocation inside loop; bounded event wait. |
| **Playback Threads (1 per output)** | Initializes MTA COM, reads from its dedicated `ringbuf` consumer, applies channel mapping, resampling, delay, volume/mute, and writes to `IAudioRenderClient`. | Pre-allocated render/resampler buffers; lock-free atomics for volume/mute/delay; zero mutexes in audio callback loop. |

---

## 6. Buffer Strategy

- **Lock-Free Bounded SPSC Ring Buffers (`ringbuf`):** Each secondary output gets a dedicated Single-Producer Single-Consumer ring buffer allocated when the output stream starts.
- **Capacity Sizing:** Sized proportionally to the configured base buffer latency plus headroom (e.g., `max(200 ms, user_delay_ms + 150 ms)` worth of `f32` samples). Memory usage per output is strictly constant and bounded (~100–300 KB).
- **Overrun Policy:** If an output stalls or its clock runs slower than capture, the producer detects insufficient free space and trims/drops oldest excess frames or triggers drift rate compensation rather than blocking the capture thread or growing memory.
- **Underrun Policy:** When no system audio is playing or an output buffer drains briefly, the render thread fills the WASAPI period with silence (`0.0f32`) cleanly without crackling or panicking.

---

## 7. Synchronization & Clock-Drift Strategy

### Honest Hardware Limitations
- Bluetooth A2DP headphones typically introduce **150–300 ms** of codec and stack buffering latency inside the Bluetooth transport/firmware, whereas wired headphones via onboard HDAudio/USB have **10–30 ms** latency.
- A user-space Windows application **cannot** reduce a Bluetooth device's internal wireless latency below what the Bluetooth stack enforces.

### Mitigation & Controls
1. **Per-Output Sync Offset (`0..500 ms`):** Each secondary output supports a configurable delay ring offset so users can align wired secondary outputs with higher-latency wireless outputs if desired (noting that the primary Windows default device cannot be delayed by DualAudio because DualAudio does not intercept/replace the primary render path).
2. **Clock-Drift Monitoring (`IAudioClock` + Buffer Fill Tracking):**
   - Each playback worker monitors its ring buffer fill level averaged over a sliding window against its target fill setpoint.
   - Small crystal clock differences between independent audio hardware (e.g., 48,000.0 Hz vs 48,001.5 Hz) are compensated smoothly via micro-ratio adjustments in the resampler (`rubato`, clamped within `±0.5%` to remain pitch-imperceptible), preventing gradual buffer starvation or overflow during 30–60+ minute sessions.

---

## 8. Device Lifecycle Management

- **Stable Identifiers:** Devices are keyed by Windows Core Audio Endpoint ID (`IMMDevice::GetId`, e.g., `{0.0.0.00000000}.{guid}`), never by friendly name alone.
- **Metadata Extraction:** `device_manager` reads `PKEY_Device_FriendlyName`, `PKEY_DeviceInterface_FriendlyName`, `PKEY_Device_DeviceDesc`, `PKEY_AudioEndpoint_FormFactor` (Headphones, Headset, Speakers, LineLevel, HDMI/DisplayPort), enumerator/bus hints (Bluetooth / USB / Onboard), `DeviceState`, and mix `WaveFormat`.
- **Hotplug & Disconnection:**
  - `IMMNotificationClient` notifies the coordinator immediately on `OnDeviceAdded`, `OnDeviceRemoved`, `OnDeviceStateChanged`, and `OnDefaultDeviceChanged`.
  - If an active secondary device disconnects, its worker exits cleanly, emits `DeviceDisconnected`, and—if **Auto-Reconnect** is enabled—re-attaches automatically if the same endpoint ID transitions back to `Active`.
  - If the **Windows Default Playback Device** changes while capturing:
    - If the new default device is currently one of DualAudio's secondary outputs, that secondary output is immediately stopped (preventing a feedback loop).
    - The capture stream cleanly rebinds to the new Windows default render endpoint (or stops safely with an explicit error if no default render endpoint exists).

---

## 9. System Safety Guarantees

Before starting duplication and after stopping/exiting, `safety.rs` captures a **Windows Audio State Snapshot**:
- Default `eRender` endpoints (`eConsole`, `eMultimedia`, `eCommunications`)
- Default `eCapture` endpoints (`eConsole`, `eMultimedia`, `eCommunications`)
- Active `eRender` endpoint ID list and count

Any unexpected discrepancy is logged and surfaced clearly. All COM objects, WASAPI clients, event handles, and notification registrations are wrapped in RAII types that stop streams and release resources on `Drop`, window close, and Ctrl+C/exit.
