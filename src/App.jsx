import { useEffect, useState } from "react";
import { Headphones, RefreshCw, ShieldCheck, Speaker } from "lucide-react";
import { getAppInfo } from "./services/tauri.js";

function App() {
  const [backendState, setBackendState] = useState({
    status: "loading",
    info: null,
    error: null,
  });

  const checkBackend = async () => {
    setBackendState((prev) => ({ ...prev, status: "loading", error: null }));
    try {
      const info = await getAppInfo();
      setBackendState({ status: "connected", info, error: null });
    } catch (err) {
      setBackendState({
        status: "error",
        info: null,
        error: err instanceof Error ? err.message : String(err),
      });
    }
  };

  useEffect(() => {
    checkBackend();
  }, []);

  const versionLabel = backendState.info ? `v${backendState.info.version}` : "v0.1.0";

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
                Duplicate Windows system playback audio to additional wired or Bluetooth headphones without changing system defaults.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-3">
            <span
              role="status"
              className={`inline-flex items-center gap-2 rounded-full border px-3 py-1 text-xs font-medium ${
                backendState.status === "connected"
                  ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                  : backendState.status === "error"
                    ? "border-rose-500/30 bg-rose-500/10 text-rose-300"
                    : "border-slate-700 bg-slate-900 text-slate-300"
              }`}
            >
              <span
                className={`h-2 w-2 rounded-full ${
                  backendState.status === "connected"
                    ? "bg-emerald-400"
                    : backendState.status === "error"
                      ? "bg-rose-400"
                      : "bg-slate-400"
                }`}
                aria-hidden="true"
              />
              {backendState.status === "connected" && "Rust Backend Connected"}
              {backendState.status === "loading" && "Connecting to Rust Backend"}
              {backendState.status === "error" && "Backend Unavailable"}
            </span>

            <button
              type="button"
              onClick={checkBackend}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 transition-colors hover:border-slate-600 hover:bg-slate-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-400"
            >
              <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
              Verify IPC
            </button>
          </div>
        </header>

        {backendState.error && (
          <div
            role="alert"
            className="rounded-xl border border-rose-500/30 bg-rose-950/30 px-4 py-3 text-sm text-rose-200"
          >
            Failed to reach the Rust backend: {backendState.error}
          </div>
        )}

        <main className="grid gap-5 md:grid-cols-12">
          <section
            aria-labelledby="primary-source-heading"
            className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 md:col-span-5"
          >
            <div className="mb-3 flex items-center justify-between">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                Primary Source
              </span>
              <span className="rounded bg-slate-800 px-2 py-0.5 text-xs text-slate-300">
                Phase 2 Pending
              </span>
            </div>
            <div className="flex items-start gap-3">
              <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-slate-700 bg-slate-950 text-slate-300">
                <Speaker className="h-4 w-4" aria-hidden="true" />
              </div>
              <div>
                <h2
                  id="primary-source-heading"
                  className="text-base font-medium text-slate-100"
                >
                  Windows Default Playback Device
                </h2>
                <p className="mt-1 text-sm leading-relaxed text-slate-400">
                  Windows continues playing normally to your default speaker or headset. Device enumeration and WASAPI loopback capture will be wired here next.
                </p>
              </div>
            </div>
          </section>

          <section
            aria-labelledby="secondary-outputs-heading"
            className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 md:col-span-7"
          >
            <div className="mb-3 flex items-center justify-between">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                Additional Outputs
              </span>
              <span className="rounded bg-slate-800 px-2 py-0.5 text-xs text-slate-300">
                Engine Idle
              </span>
            </div>
            <h2
              id="secondary-outputs-heading"
              className="text-base font-medium text-slate-100"
            >
              Secondary Audio Devices
            </h2>
            <p className="mt-1 text-sm leading-relaxed text-slate-400">
              In Phase 2, available wired headphones, Bluetooth headsets, USB DACs, and speakers will appear here with individual volume and mute controls.
            </p>

            {backendState.info && (
              <dl className="mt-4 grid grid-cols-2 gap-3 rounded-lg border border-slate-800 bg-slate-950/70 p-3 text-xs sm:grid-cols-3">
                <div>
                  <dt className="text-slate-500">Platform</dt>
                  <dd className="mt-0.5 font-mono text-slate-200">
                    {backendState.info.platform}
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Engine State</dt>
                  <dd className="mt-0.5 font-mono text-slate-200">
                    {backendState.info.engineStatus}
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Audio Routing</dt>
                  <dd className="mt-0.5 font-mono text-slate-200">
                    {backendState.info.audioRoutingActive ? "active" : "inactive"}
                  </dd>
                </div>
              </dl>
            )}
          </section>
        </main>

        <footer className="flex items-center gap-2 rounded-xl border border-slate-800/70 bg-slate-900/40 px-4 py-3 text-xs text-slate-400">
          <ShieldCheck className="h-4 w-4 shrink-0 text-sky-400" aria-hidden="true" />
          <span>
            Safe by design: DualAudio never modifies Windows default devices, installs virtual audio drivers, or runs background startup services.
          </span>
        </footer>
      </div>
    </div>
  );
}

export default App;
