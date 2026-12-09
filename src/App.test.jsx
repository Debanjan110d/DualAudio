import { render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import App from "./App.jsx";
import * as tauriService from "./services/tauri.js";

vi.mock("./services/tauri.js", () => ({
  getAppInfo: vi.fn(),
}));

describe("App Phase 1 shell", () => {
  it("renders DualAudio header and connected Rust backend metadata", async () => {
    tauriService.getAppInfo.mockResolvedValueOnce({
      name: "DualAudio",
      version: "0.1.0",
      platform: "windows",
      engineStatus: "idle",
      audioRoutingActive: false,
    });

    render(<App />);

    expect(screen.getByRole("heading", { name: "DualAudio" })).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByRole("status")).toHaveTextContent("Rust Backend Connected");
    });

    expect(screen.getByText("windows")).toBeInTheDocument();
    expect(screen.getByText("idle")).toBeInTheDocument();
    expect(screen.getByText("inactive")).toBeInTheDocument();
  });

  it("displays an actionable error banner when Rust IPC fails", async () => {
    tauriService.getAppInfo.mockRejectedValueOnce(new Error("IPC unavailable"));

    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent("IPC unavailable");
    });
  });
});
