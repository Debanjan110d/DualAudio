import { invoke } from "@tauri-apps/api/core";

/**
 * Fetches application metadata and verifies IPC connectivity with the Rust backend.
 * @returns {Promise<{name: string, version: string, platform: string, engineStatus: string, audioRoutingActive: boolean}>}
 */
export async function getAppInfo() {
  return invoke("get_app_info");
}
