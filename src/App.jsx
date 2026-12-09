import { useEffect, useState } from "react";
import {
  Coffee,
  Headphones,
  Play,
  Power,
  RefreshCw,
  Settings,
  ShieldCheck,
  SlidersHorizontal,
  Square,
} from "lucide-react";
import { formatEngineStatusLabel } from "./components/PrimarySourceCard.jsx";
import { SUPPORT_CONFIG } from "./config/support.js";
import { useDualAudioEngine } from "./hooks/useDualAudioEngine.js";
import DashboardPage from "./pages/DashboardPage.jsx";
import SettingsPage from "./pages/SettingsPage.jsx";
import { getAppInfo } from "./services/tauri.js";

function statusPillClasses(status) {
  switch (status) {
    case "playing":
    case "capturingAudio":
      return "border-emerald-500/35 bg-emerald-500/10 text-emerald-300";
    case "initializing":
    case "reconnecting":
      return "border-sky-500/35 bg-sky-500/10 text-sky-300";
    case "deviceDisconnected":
      return "border-amber-500/35 bg-amber-500/10 text-amber-300";
    case "error":
      return "border-rose-500/35 bg-rose-500/10 text-rose-300";
    default:
      return "border-slate-700 bg-slate-900 text-slate-300";
  }
}

function App() {
  const [appInfo, setAppInfo] = useState(null);
  const [activeTab, setActiveTab] = useState("dashboard");
  const engine = useDualAudioEngine();

  useEffect(() => {
    getAppInfo()
      .then((info) => setAppInfo(info))
      .catch(() => {});
  }, []);

  const versionLabel = appInfo ? `v${appInfo.version}` : "v0.1.0";
  const statusLabel = formatEngineStatusLabel(engine.telemetry.status);
  const activeError = engine.error || engine.telemetry.lastError;

  return (
    <div className="min-h-screen bg-[#0b0f17] text-slate-100">
      <div className="mx-auto flex max-w-5xl flex-col gap-5 px-6 py-6">
        <header className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800/80 pb-5">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg border border-sky-500/30 bg-sky-500/10 text-sky-400">
              <Headphones className="h-5 w-5" aria-hidden="true" />
            </div>
            <div>
              <div className="flex items-center gap-2.5">
                <h1 className="text-xl font-semibold tracking-tight text-slate-50">
                  DualAudio
                </h1>
                <span className="rounded-md border border-slate-700 bg-slate-900 px-2 py-0.5 font-mono text-xs text-slate-300">
                  {versionLabel}
                </span>
                <span
                  role="status"
                  className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium ${statusPillClasses(engine.telemetry.status)}`}
                >
                  {statusLabel}
                </span>
              </div>
              <p className="text-sm text-slate-400">
                Play Windows system audio through multiple wired or Bluetooth headphones simultaneously.
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              onClick={engine.refreshDevices}
              disabled={engine.loadingDevices}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-xs font-medium text-slate-200 transition-colors hover:border-slate-600 hover:bg-slate-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-400 disabled:opacity-50"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${engine.loadingDevices ? "animate-spin" : ""}`}
                aria-hidden="true"
              />
              Refresh Devices
            </button>

            {engine.isRunning ? (
              <button
                type="button"
                onClick={engine.stop}
                disabled={engine.busyAction}
                className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/50 bg-rose-600 px-4 py-2 text-xs font-semibold text-white transition-colors hover:bg-rose-500 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-rose-400 disabled:opacity-50"
              >
                <Square className="h-3.5 w-3.5" aria-hidden="true" />
                Stop Audio Duplication
              </button>
            ) : (
              <button
                type="button"
                onClick={engine.start}
                disabled={
                  engine.busyAction ||
                  !engine.defaultDevice ||
                  engine.selectedIds.length === 0
                }
                className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-4 py-2 text-xs font-semibold text-slate-950 transition-colors hover:bg-sky-400 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-300 disabled:cursor-not-allowed disabled:bg-slate-800 disabled:text-slate-500"
              >
                <Play className="h-3.5 w-3.5" aria-hidden="true" />
                Start Audio Duplication
              </button>
            )}

            <button
              type="button"
              onClick={engine.quit}
              disabled={engine.busyAction}
              title="Stop audio routing and exit DualAudio completely"
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-xs font-medium text-slate-300 transition-colors hover:border-rose-500/40 hover:bg-rose-950/40 hover:text-rose-200 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-rose-400"
            >
              <Power className="h-3.5 w-3.5" aria-hidden="true" />
              Quit
            </button>
          </div>
        </header>

        <nav aria-label="Primary sections" className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setActiveTab("dashboard")}
            aria-current={activeTab === "dashboard" ? "page" : undefined}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
              activeTab === "dashboard"
                ? "border border-slate-700 bg-slate-800 text-slate-50"
                : "text-slate-400 hover:bg-slate-900 hover:text-slate-200"
            }`}
          >
            <SlidersHorizontal className="h-3.5 w-3.5" aria-hidden="true" />
            Dashboard
          </button>
          <button
            type="button"
            onClick={() => setActiveTab("settings")}
            aria-current={activeTab === "settings" ? "page" : undefined}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
              activeTab === "settings"
                ? "border border-slate-700 bg-slate-800 text-slate-50"
                : "text-slate-400 hover:bg-slate-900 hover:text-slate-200"
            }`}
          >
            <Settings className="h-3.5 w-3.5" aria-hidden="true" />
            Settings
          </button>
        </nav>

        {activeError && (
          <div
            role="alert"
            className="rounded-xl border border-rose-500/30 bg-rose-950/30 px-4 py-3 text-sm text-rose-200"
          >
            {activeError}
          </div>
        )}

        {engine.safetyReport && (
          <div
            role="status"
            className={`rounded-xl border px-4 py-3 text-xs ${
              engine.safetyReport.unchanged
                ? "border-emerald-500/30 bg-emerald-950/20 text-emerald-200"
                : "border-amber-500/30 bg-amber-950/20 text-amber-200"
            }`}
          >
            {engine.safetyReport.unchanged
              ? "System safety check passed: Windows default playback, communications, and recording devices remained unchanged."
              : `System state changed during session: ${engine.safetyReport.differences.join("; ")}`}
          </div>
        )}

        {activeTab === "dashboard" ? (
          <DashboardPage engine={engine} />
        ) : (
          <SettingsPage
            settings={engine.settings}
            onSaveSettings={engine.saveSettings}
          />
        )}

        <footer className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800/70 bg-slate-900/40 px-4 py-3 text-xs text-slate-400">
          <div className="flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 shrink-0 text-sky-400" aria-hidden="true" />
            <span>
              Temporary user-space audio routing. Closing the window minimizes to the system tray; click Quit to stop routing and exit.
            </span>
          </div>

          {SUPPORT_CONFIG.buyMeAChaiUrl ? (
            <a
              href={SUPPORT_CONFIG.buyMeAChaiUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1 text-xs font-medium text-amber-200 hover:bg-amber-500/20"
            >
              <Coffee className="h-3.5 w-3.5" aria-hidden="true" />
              Buy Me a Chai
            </a>
          ) : (
            <button
              type="button"
              onClick={() => setActiveTab("settings")}
              className="inline-flex items-center gap-1.5 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1 text-xs font-medium text-amber-200 hover:bg-amber-500/20"
            >
              <Coffee className="h-3.5 w-3.5" aria-hidden="true" />
              Buy Me a Chai
            </button>
          )}
        </footer>
      </div>
    </div>
  );
}

export default App;
