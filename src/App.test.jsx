import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.jsx";
import * as tauriService from "./services/tauri.js";

vi.mock("./services/tauri.js", () => ({
  getAppInfo: vi.fn(),
  listAudioDevices: vi.fn(),
  getSystemSafetySnapshot: vi.fn(),
  getEngineStatus: vi.fn(),
  startDuplication: vi.fn(),
  stopDuplication: vi.fn(),
  addOutputDevice: vi.fn(),
  removeOutputDevice: vi.fn(),
  setOutputVolume: vi.fn(),
  setOutputMute: vi.fn(),
  setOutputDelay: vi.fn(),
  updateEngineSettings: vi.fn(),
  quitApp: vi.fn(),
  onDevicesChanged: vi.fn(),
  onEngineStatusChanged: vi.fn(),
}));

const MOCK_SNAPSHOT = {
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
};

describe("DualAudio Dashboard & Settings UI", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    tauriService.getAppInfo.mockResolvedValue({
      name: "DualAudio",
      version: "0.1.0",
      platform: "windows",
      engineStatus: "idle",
      audioRoutingActive: false,
    });
    tauriService.getEngineStatus.mockResolvedValue({
      status: "idle",
      captureRmsDb: -96,
      captureFramesTotal: 0,
      outputs: [],
    });
    tauriService.onDevicesChanged.mockResolvedValue(() => {});
    tauriService.onEngineStatusChanged.mockResolvedValue(() => {});
    tauriService.listAudioDevices.mockResolvedValue(MOCK_SNAPSHOT);
  });

  it("renders primary device, selects secondary output, and starts/stops duplication", async () => {
    tauriService.startDuplication.mockResolvedValueOnce({
      status: "playing",
      captureRmsDb: -18.5,
      captureFramesTotal: 48000,
      outputs: [
        {
          deviceId: "dev-2",
          name: "WH-1000XM5 Stereo",
          volume: 1.0,
          muted: false,
          delayMs: 0,
          status: "playing",
          bufferFillPercent: 52.0,
          estimatedLatencyMs: 65.0,
          driftPpm: 0.0,
          underruns: 0,
          lastError: null,
        },
      ],
    });
    tauriService.stopDuplication.mockResolvedValueOnce({
      telemetry: {
        status: "idle",
        captureRmsDb: -96,
        captureFramesTotal: 0,
        outputs: [],
      },
      safetyReport: { unchanged: true, differences: [] },
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Speakers (Realtek Audio)")).toBeInTheDocument();
      expect(screen.getByText("WH-1000XM5 Stereo")).toBeInTheDocument();
    });

    const startBtn = screen.getByRole("button", { name: "Start Audio Duplication" });
    expect(startBtn).toBeDisabled();

    fireEvent.click(screen.getByRole("button", { name: "Add Output" }));
    expect(screen.getByText("Secondary Outputs (1 selected)")).toBeInTheDocument();
    expect(startBtn).toBeEnabled();

    // Volume slider & mute button appear when selected
    const slider = screen.getByLabelText("Volume for WH-1000XM5 Stereo");
    fireEvent.change(slider, { target: { value: "75" } });
    expect(screen.getByText("75%")).toBeInTheDocument();

    fireEvent.click(screen.getByLabelText("Mute WH-1000XM5 Stereo"));
    expect(screen.getByText("Muted")).toBeInTheDocument();

    fireEvent.click(startBtn);

    await waitFor(() => {
      expect(tauriService.startDuplication).toHaveBeenCalledTimes(1);
      expect(screen.getByRole("button", { name: "Stop Audio Duplication" })).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Stop Audio Duplication" }));

    await waitFor(() => {
      expect(tauriService.stopDuplication).toHaveBeenCalledTimes(1);
      expect(
        screen.getByText(/System safety check passed: Windows default playback/i)
      ).toBeInTheDocument();
    });
  });

  it("switches to Settings view and inspects Windows audio snapshot", async () => {
    tauriService.updateEngineSettings.mockResolvedValueOnce({
      bufferMs: 80,
      autoReconnect: true,
      driftCompensation: true,
    });
    tauriService.getSystemSafetySnapshot.mockResolvedValueOnce({
      defaultRenderConsole: "dev-1",
      defaultRenderCommunications: "dev-1",
      defaultCaptureConsole: "mic-1",
      renderEndpointIds: ["dev-1", "dev-2"],
    });

    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("WH-1000XM5 Stereo")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByText("Audio Engine & Synchronization")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Buy Me a Chai" })).toBeInTheDocument();
    const chaiLinks = screen.getAllByRole("link", { name: /Buy me a chai/i });
    expect(chaiLinks[0]).toHaveAttribute("href", "https://buymeachai.in/debanjan110d");

    fireEvent.change(screen.getByLabelText("Jitter Buffer Size"), {
      target: { value: "80" },
    });
    expect(tauriService.updateEngineSettings).toHaveBeenCalled();

    fireEvent.click(screen.getByLabelText("Run in Background Tray on Window Close"));
    expect(tauriService.updateEngineSettings).toHaveBeenCalledTimes(2);

    fireEvent.click(screen.getByRole("button", { name: "Inspect Current Defaults" }));
    await waitFor(() => {
      expect(screen.getByText("mic-1")).toBeInTheDocument();
    });
  });

  it("invokes quitApp when clicking Quit", async () => {
    tauriService.quitApp.mockResolvedValueOnce();
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("WH-1000XM5 Stereo")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole("button", { name: "Quit" }));
    expect(tauriService.quitApp).toHaveBeenCalledTimes(1);
  });

  it("displays an actionable error banner when device enumeration fails", async () => {
    tauriService.listAudioDevices.mockRejectedValueOnce(new Error("WASAPI unavailable"));

    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent("WASAPI unavailable");
    });
  });
});
