use std::cmp::Ordering;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use wasapi::{
    Device, DeviceEnumerator, DeviceEventCallbacks, DeviceState, Direction, Role, SampleType,
    WaveFormat, initialize_mta,
};
use windows::Win32::Devices::Properties::DEVPKEY_Device_EnumeratorName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DigitalAudioDisplayDevice, EndpointFormFactor, Headphones, Headset, LineLevel,
    PKEY_AudioEndpoint_FormFactor, SPDIF, Speakers,
};
use windows::Win32::System::Com::STGM_READ;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Variant::VT_UI4;
use windows::core::GUID;

use crate::audio::errors::AudioError;

/// Physical/transport category inferred from Windows endpoint properties.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AudioDeviceKind {
    WiredHeadphones,
    Bluetooth,
    UsbAudio,
    Speakers,
    HdmiDisplay,
    LineOut,
    Unknown,
}

/// Windows Core Audio endpoint connection state.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeviceConnectionState {
    Active,
    Disabled,
    NotPresent,
    Unplugged,
}

impl From<DeviceState> for DeviceConnectionState {
    fn from(value: DeviceState) -> Self {
        match value {
            DeviceState::Active => Self::Active,
            DeviceState::Disabled => Self::Disabled,
            DeviceState::NotPresent => Self::NotPresent,
            DeviceState::Unplugged => Self::Unplugged,
        }
    }
}

/// Summary of an endpoint's shared-mode mix format.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AudioFormatSummary {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub sample_type: String,
}

impl AudioFormatSummary {
    pub fn from_wave_format(fmt: &WaveFormat) -> Self {
        let sample_type = match fmt.get_subformat() {
            Ok(SampleType::Float) => "float".to_string(),
            Ok(SampleType::Int) => "int".to_string(),
            Err(_) => "unknown".to_string(),
        };
        Self {
            sample_rate: fmt.get_samplespersec(),
            channels: fmt.get_nchannels(),
            bits_per_sample: fmt.get_bitspersample(),
            sample_type,
        }
    }
}

/// Complete read-only metadata for a Windows playback endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub interface_name: String,
    pub description: String,
    pub enumerator_name: String,
    pub kind: AudioDeviceKind,
    pub state: DeviceConnectionState,
    pub is_default_console: bool,
    pub is_default_multimedia: bool,
    pub is_default_communications: bool,
    pub format: Option<AudioFormatSummary>,
}

/// Snapshot of Windows playback endpoints and the active default playback device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSnapshot {
    pub default_device: Option<AudioDeviceInfo>,
    pub devices: Vec<AudioDeviceInfo>,
}

impl DeviceSnapshot {
    /// Returns all endpoints eligible as secondary duplication targets (active and not the primary default).
    pub fn secondary_candidates(&self) -> Vec<&AudioDeviceInfo> {
        let default_id = self.default_device.as_ref().map(|d| d.id.as_str());
        self.devices
            .iter()
            .filter(|d| Some(d.id.as_str()) != default_id)
            .collect()
    }
}

/// Initializes COM in MTA mode for the calling thread.
/// `S_OK` and `S_FALSE` (already initialized as MTA) are treated as success.
/// `RPC_E_CHANGED_MODE` means the thread is already STA, which still permits read-only calls on that thread.
pub fn ensure_com_mta() -> Result<(), AudioError> {
    let hr = initialize_mta();
    // S_OK (0), S_FALSE (1), RPC_E_CHANGED_MODE (0x80010106)
    if hr.is_ok() || hr.0 == 0x80010106u32 as i32 {
        Ok(())
    } else {
        Err(AudioError::ComInit(format!(
            "HRESULT 0x{:08x}",
            hr.0 as u32
        )))
    }
}

/// Enumerates all Windows `eRender` audio endpoints in a strictly read-only manner.
pub fn enumerate_render_devices() -> Result<DeviceSnapshot, AudioError> {
    ensure_com_mta()?;

    let enumerator = DeviceEnumerator::new()
        .map_err(|e| AudioError::Enumeration(format!("DeviceEnumerator::new failed: {e}")))?;

    let default_console_id = get_default_id(&enumerator, Direction::Render, Role::Console);
    let default_multimedia_id = get_default_id(&enumerator, Direction::Render, Role::Multimedia);
    let default_comms_id = get_default_id(&enumerator, Direction::Render, Role::Communications);

    let collection = enumerator
        .get_device_collection(Direction::Render)
        .map_err(|e| AudioError::Enumeration(format!("get_device_collection failed: {e}")))?;

    let mut devices = Vec::new();
    for item in &collection {
        let dev = match item {
            Ok(d) => d,
            Err(e) => {
                log::warn!("Skipping unreadable audio endpoint during enumeration: {e}");
                continue;
            }
        };

        match read_device_info(
            &dev,
            default_console_id.as_deref(),
            default_multimedia_id.as_deref(),
            default_comms_id.as_deref(),
        ) {
            Ok(info) => devices.push(info),
            Err(e) => log::warn!("Skipping endpoint metadata read error: {e}"),
        }
    }

    sort_devices(&mut devices);

    let default_device = devices
        .iter()
        .find(|d| d.is_default_console)
        .cloned()
        .or_else(|| devices.iter().find(|d| d.is_default_multimedia).cloned());

    Ok(DeviceSnapshot {
        default_device,
        devices,
    })
}

fn get_default_id(
    enumerator: &DeviceEnumerator,
    direction: Direction,
    role: Role,
) -> Option<String> {
    enumerator
        .get_default_device_for_role(direction, role)
        .ok()
        .and_then(|d| d.get_id().ok())
}

fn read_device_info(
    dev: &Device,
    default_console_id: Option<&str>,
    default_multimedia_id: Option<&str>,
    default_comms_id: Option<&str>,
) -> Result<AudioDeviceInfo, AudioError> {
    let id = dev
        .get_id()
        .map_err(|e| AudioError::Enumeration(format!("Device::get_id failed: {e}")))?;
    let state: DeviceConnectionState = dev
        .get_state()
        .map_err(|e| AudioError::Enumeration(format!("Device::get_state failed: {e}")))?
        .into();

    let name = dev
        .get_friendlyname()
        .unwrap_or_else(|_| "Unknown Audio Output".to_string());
    let interface_name = dev
        .get_interface_friendlyname()
        .unwrap_or_else(|_| String::new());
    let description = dev.get_description().unwrap_or_else(|_| String::new());
    let enumerator_name = read_enumerator_name(dev).unwrap_or_default();
    let form_factor = read_form_factor(dev);

    let kind = classify_device_kind(
        form_factor,
        &enumerator_name,
        &interface_name,
        &description,
        &name,
    );

    let format = if state == DeviceConnectionState::Active {
        dev.get_device_format()
            .ok()
            .or_else(|| {
                dev.get_iaudioclient()
                    .ok()
                    .and_then(|c| c.get_mixformat().ok())
            })
            .map(|fmt| AudioFormatSummary::from_wave_format(&fmt))
    } else {
        None
    };

    Ok(AudioDeviceInfo {
        is_default_console: default_console_id == Some(id.as_str()),
        is_default_multimedia: default_multimedia_id == Some(id.as_str()),
        is_default_communications: default_comms_id == Some(id.as_str()),
        id,
        name,
        interface_name,
        description,
        enumerator_name,
        kind,
        state,
        format,
    })
}

fn read_form_factor(dev: &Device) -> Option<EndpointFormFactor> {
    let imm = dev.as_immdevice();
    unsafe {
        let store = imm.OpenPropertyStore(STGM_READ).ok()?;
        let mut prop = store.GetValue(&PKEY_AudioEndpoint_FormFactor).ok()?;
        let val = if prop.vt() == VT_UI4 {
            Some(EndpointFormFactor(
                prop.Anonymous.Anonymous.Anonymous.ulVal as i32,
            ))
        } else {
            None
        };
        let _ = PropVariantClear(&mut prop);
        val
    }
}

fn read_enumerator_name(dev: &Device) -> Option<String> {
    let imm = dev.as_immdevice();
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(DEVPKEY_Device_EnumeratorName.fmtid.to_u128()),
        pid: DEVPKEY_Device_EnumeratorName.pid,
    };
    unsafe {
        let store = imm.OpenPropertyStore(STGM_READ).ok()?;
        let mut prop = store.GetValue(&key).ok()?;
        let text = PropVariantToStringAlloc(&prop)
            .ok()
            .and_then(|pwstr| pwstr.to_string().ok());
        let _ = PropVariantClear(&mut prop);
        text
    }
}

/// Classifies an audio endpoint from its Windows form factor, bus enumerator, and adapter names.
pub fn classify_device_kind(
    form_factor: Option<EndpointFormFactor>,
    enumerator_name: &str,
    interface_name: &str,
    description: &str,
    name: &str,
) -> AudioDeviceKind {
    let enum_upper = enumerator_name.to_ascii_uppercase();
    let combined_lower = format!("{interface_name} {description} {name}").to_ascii_lowercase();

    if enum_upper.contains("BTHENUM")
        || enum_upper.contains("BTHHFENUM")
        || enum_upper.contains("BTH")
        || combined_lower.contains("bluetooth")
        || combined_lower.contains("hands-free")
        || combined_lower.contains("a2dp")
    {
        return AudioDeviceKind::Bluetooth;
    }

    if matches!(
        form_factor,
        Some(f) if f == DigitalAudioDisplayDevice || f == SPDIF
    ) || combined_lower.contains("hdmi")
        || combined_lower.contains("displayport")
        || combined_lower.contains("nvidia high definition")
        || combined_lower.contains("amd high definition")
    {
        return AudioDeviceKind::HdmiDisplay;
    }

    if enum_upper.contains("USB") || combined_lower.contains("usb") {
        return AudioDeviceKind::UsbAudio;
    }

    if matches!(form_factor, Some(f) if f == Headphones || f == Headset)
        || combined_lower.contains("headphone")
        || combined_lower.contains("headset")
        || combined_lower.contains("earphone")
    {
        return AudioDeviceKind::WiredHeadphones;
    }

    if matches!(form_factor, Some(f) if f == LineLevel) {
        return AudioDeviceKind::LineOut;
    }

    if matches!(form_factor, Some(f) if f == Speakers) || combined_lower.contains("speaker") {
        return AudioDeviceKind::Speakers;
    }

    AudioDeviceKind::Unknown
}

/// Deterministic ordering: default console first, then Active, Unplugged, Disabled, NotPresent, then by name.
pub fn sort_devices(devices: &mut [AudioDeviceInfo]) {
    devices.sort_by(|a, b| {
        b.is_default_console
            .cmp(&a.is_default_console)
            .then_with(|| state_rank(a.state).cmp(&state_rank(b.state)))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
                    .then_with(|| a.id.cmp(&b.id))
            })
    });
}

fn state_rank(state: DeviceConnectionState) -> u8 {
    match state {
        DeviceConnectionState::Active => 0,
        DeviceConnectionState::Unplugged => 1,
        DeviceConnectionState::Disabled => 2,
        DeviceConnectionState::NotPresent => 3,
    }
}

/// Watches Windows Core Audio endpoint changes via `IMMNotificationClient` and invokes a callback.
pub struct DeviceWatcher {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl DeviceWatcher {
    /// Spawns a background MTA COM watcher thread that notifies `on_change` whenever audio devices change.
    pub fn start<F>(on_change: F) -> Result<Self, AudioError>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop_flag);
        let (tx_ready, rx_ready) = std::sync::mpsc::channel::<Result<(), AudioError>>();
        let (tx_evt, rx_evt) = std::sync::mpsc::channel::<()>();

        let handle = thread::Builder::new()
            .name("dualaudio-device-watcher".to_string())
            .spawn(move || {
                if let Err(err) = ensure_com_mta() {
                    let _ = tx_ready.send(Err(err));
                    return;
                }

                let enumerator = match DeviceEnumerator::new() {
                    Ok(e) => e,
                    Err(e) => {
                        let _ = tx_ready.send(Err(AudioError::Enumeration(e.to_string())));
                        return;
                    }
                };

                let mut callbacks = DeviceEventCallbacks::new();
                let tx_add = tx_evt.clone();
                callbacks.set_device_added_callback(move |_| {
                    let _ = tx_add.send(());
                });
                let tx_rem = tx_evt.clone();
                callbacks.set_device_removed_callback(move |_| {
                    let _ = tx_rem.send(());
                });
                let tx_state = tx_evt.clone();
                callbacks.set_device_state_callback(move |_, _| {
                    let _ = tx_state.send(());
                });
                let tx_def = tx_evt.clone();
                callbacks.set_default_device_callback(move |direction, _, _| {
                    if direction == Direction::Render {
                        let _ = tx_def.send(());
                    }
                });

                let _registration = match enumerator.register_notification_callback(callbacks) {
                    Ok(reg) => reg,
                    Err(e) => {
                        let _ = tx_ready.send(Err(AudioError::Enumeration(e.to_string())));
                        return;
                    }
                };

                let _ = tx_ready.send(Ok(()));

                // Debounce bursts of Windows notification callbacks (e.g., Bluetooth profile connect)
                while !thread_stop.load(AtomicOrdering::Acquire) {
                    match rx_evt.recv_timeout(Duration::from_millis(250)) {
                        Ok(()) => {
                            let deadline = Instant::now() + Duration::from_millis(120);
                            while Instant::now() < deadline {
                                if rx_evt.recv_timeout(Duration::from_millis(30)).is_err() {
                                    break;
                                }
                            }
                            if !thread_stop.load(AtomicOrdering::Acquire) {
                                on_change();
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(|e| AudioError::Enumeration(format!("Failed to spawn device watcher: {e}")))?;

        match rx_ready.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => Ok(Self {
                stop_flag,
                handle: Some(handle),
            }),
            Ok(Err(e)) => {
                stop_flag.store(true, AtomicOrdering::Release);
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                stop_flag.store(true, AtomicOrdering::Release);
                let _ = handle.join();
                Err(AudioError::Enumeration(
                    "Timed out waiting for DeviceWatcher initialization".to_string(),
                ))
            }
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, AtomicOrdering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for DeviceWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

#[allow(dead_code)]
fn _cmp_opt_str(a: Option<&str>, b: Option<&str>) -> Ordering {
    a.cmp(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_device(
        id: &str,
        name: &str,
        state: DeviceConnectionState,
        default: bool,
    ) -> AudioDeviceInfo {
        AudioDeviceInfo {
            id: id.to_string(),
            name: name.to_string(),
            interface_name: String::new(),
            description: String::new(),
            enumerator_name: String::new(),
            kind: AudioDeviceKind::Speakers,
            state,
            is_default_console: default,
            is_default_multimedia: default,
            is_default_communications: false,
            format: None,
        }
    }

    #[test]
    fn classifies_bluetooth_usb_hdmi_and_headphones() {
        assert_eq!(
            classify_device_kind(
                Some(Headphones),
                "BTHENUM",
                "Bluetooth Audio",
                "Headphones",
                "WH-1000XM5"
            ),
            AudioDeviceKind::Bluetooth
        );
        assert_eq!(
            classify_device_kind(
                Some(Headset),
                "USB",
                "USB Audio Device",
                "Headset",
                "HyperX Cloud"
            ),
            AudioDeviceKind::UsbAudio
        );
        assert_eq!(
            classify_device_kind(
                Some(DigitalAudioDisplayDevice),
                "HDAUDIO",
                "AMD High Definition Audio Device",
                "HDMI Output",
                "DELL U2720Q"
            ),
            AudioDeviceKind::HdmiDisplay
        );
        assert_eq!(
            classify_device_kind(
                Some(Headphones),
                "HDAUDIO",
                "Realtek(R) Audio",
                "Headphones",
                "Headphones (Realtek)"
            ),
            AudioDeviceKind::WiredHeadphones
        );
        assert_eq!(
            classify_device_kind(
                Some(Speakers),
                "HDAUDIO",
                "Realtek(R) Audio",
                "Speakers",
                "Speakers (Realtek)"
            ),
            AudioDeviceKind::Speakers
        );
    }

    #[test]
    fn sort_places_default_first_then_active_alphabetical() {
        let mut list = vec![
            fake_device(
                "3",
                "Zebra Unplugged",
                DeviceConnectionState::Unplugged,
                false,
            ),
            fake_device("2", "Beta Active", DeviceConnectionState::Active, false),
            fake_device("4", "Alpha Active", DeviceConnectionState::Active, false),
            fake_device("1", "Primary Default", DeviceConnectionState::Active, true),
        ];

        sort_devices(&mut list);

        let ids: Vec<&str> = list.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, vec!["1", "4", "2", "3"]);
    }

    #[test]
    fn secondary_candidates_excludes_active_default_device() {
        let d1 = fake_device(
            "dev-default",
            "Speakers",
            DeviceConnectionState::Active,
            true,
        );
        let d2 = fake_device(
            "dev-bt",
            "BT Headphones",
            DeviceConnectionState::Active,
            false,
        );
        let snapshot = DeviceSnapshot {
            default_device: Some(d1.clone()),
            devices: vec![d1, d2],
        };

        let candidates = snapshot.secondary_candidates();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].id, "dev-bt");
    }

    #[test]
    fn windows_read_only_enumeration_runs_without_panic() {
        match enumerate_render_devices() {
            Ok(_) => {}
            Err(AudioError::Enumeration(msg)) | Err(AudioError::ComInit(msg)) => {
                // Headless CI runners (e.g. Windows Server VMs) often disable Windows Audio Service.
                eprintln!("Skipping host WASAPI enumeration check: {msg}");
            }
            Err(other) => panic!("Unexpected enumeration error: {other:?}"),
        }
    }
}
