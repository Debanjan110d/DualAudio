import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export async function getAppInfo() {
  return invoke("get_app_info");
}

export async function listAudioDevices() {
  return invoke("list_audio_devices");
}

export async function getSystemSafetySnapshot() {
  return invoke("get_system_safety_snapshot");
}

export async function getEngineStatus() {
  return invoke("get_engine_status");
}

export async function startDuplication(targets, settings) {
  return invoke("start_duplication", { targets, settings });
}

export async function stopDuplication() {
  return invoke("stop_duplication");
}

export async function addOutputDevice(config) {
  return invoke("add_output_device", { config });
}

export async function removeOutputDevice(deviceId) {
  return invoke("remove_output_device", { deviceId });
}

export async function setOutputVolume(deviceId, volume) {
  return invoke("set_output_volume", { deviceId, volume });
}

export async function setOutputMute(deviceId, muted) {
  return invoke("set_output_mute", { deviceId, muted });
}

export async function setOutputDelay(deviceId, delayMs) {
  return invoke("set_output_delay", { deviceId, delayMs });
}

export async function updateEngineSettings(settings) {
  return invoke("update_engine_settings", { settings });
}

export async function quitApp() {
  return invoke("quit_app");
}

export async function onDevicesChanged(handler) {
  return listen("devices-changed", (event) => {
    handler(event.payload);
  });
}

export async function onEngineStatusChanged(handler) {
  return listen("engine-status", (event) => {
    handler(event.payload);
  });
}
