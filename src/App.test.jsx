import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.jsx";
import * as tauriService from "./services/tauri.js";

vi.mock("./services/tauri.js", () => ({
  getAppInfo: vi.fn(),
  listAudioDevices: vi.fn(),
  getSystemSafetySnapshot: vi.fn(),
  onDevicesChanged: vi.fn(),
}));

describe("App Phase 2 device enumeration", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    tauriService.onDevicesChanged.mockResolvedValue(() => {});
  });

  it("renders primary default device separately and toggles secondary outputs", async () => {
    tauriService.getAppInfo.mockResolvedValueOnce({
      name: "DualAudio",
      version: "0.1.0",
      platform: "windows",
      engineStatus: "idle",
      audioRoutingActive: false,
    });
    tauriService.listAudioDevices.mockResolvedValueOnce({
      defaultDevice: {
        id: "dev-1",
        name: "Speakers (Realtek Audio)",
        interfaceName: "Realtek Audio",
        description: "Speakers",
        enumeratorName: "HDAUDIO",
        kind: "speakers",
        state: "active",
        isDefaultConsole: true,
        isDefaultMultimedia: true,
        isDefaultCommunications: true,
        format: {
          sampleRate: 48000,
          channels: 2,
          bitsPerSample: 32,
          sampleType: "float",
        },
      },
      devices: [
        {
          id: "dev-1",
          name: "Speakers (Realtek Audio)",
          interfaceName: "Realtek Audio",
          description: "Speakers",
          enumeratorName: "HDAUDIO",
          kind: "speakers",
          state: "active",
          isDefaultConsole: true,
          isDefaultMultimedia: true,
          isDefaultCommunications: true,
          format: {
            sampleRate: 48000,
            channels: 2,
            bitsPerSample: 32,
            sampleType: "float",
          },
        },
        {
          id: "dev-2",
          name: "WH-1000XM5 Stereo",
          interfaceName: "Bluetooth Audio",
          description: "Headphones",
          enumeratorName: "BTHENUM",
          kind: "bluetooth",
          state: "active",
          isDefaultConsole: false,
          isDefaultMultimedia: false,
          isDefaultCommunications: false,
          format: {
            sampleRate: 44100,
            channels: 2,
            bitsPerSample: 32,
            sampleType: "float",
          },
        },
      ],
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Speakers (Realtek Audio)")).toBeInTheDocument();
      expect(screen.getByText("WH-1000XM5 Stereo")).toBeInTheDocument();
    });

    const addButton = screen.getByRole("button", { name: "Add Output" });
    fireEvent.click(addButton);

    expect(screen.getByText("Select Secondary Outputs (1 selected)")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Added" })).toBeInTheDocument();
  });

  it("displays an actionable error banner when device enumeration fails", async () => {
    tauriService.getAppInfo.mockResolvedValueOnce({
      name: "DualAudio",
      version: "0.1.0",
      platform: "windows",
      engineStatus: "idle",
      audioRoutingActive: false,
    });
    tauriService.listAudioDevices.mockRejectedValueOnce(new Error("WASAPI unavailable"));

    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent("WASAPI unavailable");
    });
  });
});
