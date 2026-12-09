import { useEffect, useState } from "react";
import { Headphones, RefreshCw, ShieldCheck } from "lucide-react";
import DeviceList from "./components/DeviceList.jsx";
import PrimarySourceCard from "./components/PrimarySourceCard.jsx";
import { useAudioDevices } from "./hooks/useAudioDevices.js";
import { getAppInfo } from "./services/tauri.js";

function App() {
  const [appInfo, setAppInfo] = useState(null);
  const [ipcError, setIpcError] = useState(null);
  const {
    defaultDevice,
    secondaryDevices,
    selectedIds,
    loading,
    error: deviceError,
    refreshDevices,
    toggleOutput,
  } = useAudioDevices();

  useEffect(() => {
    getAppInfo()
      .then((info) => {
        setAppInfo(info);
        setIpcError(null);
      })
      .catch((err) => {
        setIpcError(err instanceof Error ? err.message : String(err));
      });
  }, []);

  const versionLabel = appInfo ? `v${appInfo.version}` : "v0.1.0";
  const combinedError = ipcError || deviceError;

  return (
    <div className="min-h-screen bg-[#0b0f17] text-slate-100">
      <div className="mx-auto flex max-w-5xl flex-col gap-6 px-6 py-6">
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
              </div>
              <p className="text-sm text-slate-400">
                Duplicate Windows system playback audio to additional physical output devices without changing system defaults.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-3">
            <span
              role="status"
              className="inline-flex items-center gap-2 rounded-full border border-slate-700 bg-slate-900 px-3 py-1 text-xs font-medium text-slate-200"
            >
              <span className="h-2 w-2 rounded-full bg-slate-400" aria-hidden="true" />
              {appInfo?.engineStatus ?? "idle"}
            </span>

            <button
              type="button"
              onClick={refreshDevices}
              disabled={loading}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 transition-colors hover:border-slate-600 hover:bg-slate-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-400 disabled:opacity-50"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`}
                aria-hidden="true"
              />
              Refresh Devices
            </button>
          </div>
        </header>

        {combinedError && (
          <div
            role="alert"
            className="rounded-xl border border-rose-500/30 bg-rose-950/30 px-4 py-3 text-sm text-rose-200"
          >
            {combinedError}
          </div>
        )}

        <main className="grid gap-5 md:grid-cols-12">
          <div className="md:col-span-5">
            <PrimarySourceCard device={defaultDevice} captureStatus="idle" />
          </div>
          <div className="md:col-span-7">
            <DeviceList
              devices={secondaryDevices}
              selectedIds={selectedIds}
              onToggleOutput={toggleOutput}
              loading={loading}
            />
          </div>
        </main>

        <footer className="flex items-center gap-2 rounded-xl border border-slate-800/70 bg-slate-900/40 px-4 py-3 text-xs text-slate-400">
          <ShieldCheck className="h-4 w-4 shrink-0 text-sky-400" aria-hidden="true" />
          <span>
            Read-only Windows device inspection active. DualAudio never changes your default audio devices or installs virtual drivers.
          </span>
        </footer>
      </div>
    </div>
  );
}

export default App;
