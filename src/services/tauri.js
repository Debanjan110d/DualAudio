import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/**
 * Fetches application metadata and verifies IPC connectivity with the Rust backend.
 */
export async function getAppInfo() {
  return invoke("get_app_info");
}

/**
 * Enumerates Windows playback devices in read-only mode.
 * @returns {Promise<{defaultDevice: object|null, devices: Array<object>}>}
 */
export async function listAudioDevices() {
  return invoke("list_audio_devices");
}

/**
 * Captures a read-only snapshot of Windows default endpoints for safety verification.
 */
export async function getSystemSafetySnapshot() {
  return invoke("get_system_safety_snapshot");
}

/**
 * Subscribes to real-time Windows device add/remove/default-change notifications.
 * @param {(snapshot: {defaultDevice: object|null, devices: Array<object>}) => void} handler
 * @returns {Promise<() => void>} Unlisten function
 */
export async function onDevicesChanged(handler) {
  return listen("devices-changed", (event) => {
    handler(event.payload);
  });
}
