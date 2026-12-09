import { useState } from "react";
import { Coffee, ExternalLink, ShieldCheck } from "lucide-react";
import { SUPPORT_CONFIG } from "../config/support.js";
import { getSystemSafetySnapshot } from "../services/tauri.js";

export default function SettingsPage({ settings, onSaveSettings }) {
  const [snapshot, setSnapshot] = useState(null);
  const [snapshotError, setSnapshotError] = useState(null);

  const inspectSystemState = async () => {
    setSnapshotError(null);
    try {
      const snap = await getSystemSafetySnapshot();
      setSnapshot(snap);
    } catch (err) {
      setSnapshotError(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <main className="space-y-5">
      <section
        aria-labelledby="audio-settings-heading"
        className="rounded-xl border border-slate-800 bg-slate-900/70 p-5"
      >
        <h2
          id="audio-settings-heading"
          className="text-base font-semibold text-slate-100"
        >
          Audio Engine & Synchronization
        </h2>
        <p className="mt-1 text-xs text-slate-400">
          Changes to buffer size apply when starting duplication; drift compensation, auto-reconnection, and tray behavior apply immediately.
        </p>

        <div className="mt-5 space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800/80 pb-4">
            <div className="max-w-lg">
              <label
                htmlFor="buffer-ms-range"
                className="text-sm font-medium text-slate-100"
              >
                Jitter Buffer Size
              </label>
              <p className="mt-0.5 text-xs text-slate-400">
                Higher values improve playback stability on Bluetooth and busy USB buses; lower values reduce secondary output delay (20–250 ms).
              </p>
            </div>
            <div className="flex items-center gap-3">
              <input
                id="buffer-ms-range"
                type="range"
                min="20"
                max="250"
                step="5"
                value={settings.bufferMs}
                onChange={(e) =>
                  onSaveSettings({
                    ...settings,
                    bufferMs: Number(e.target.value),
                  })
                }
                className="w-40 cursor-pointer accent-sky-400"
              />
              <span className="w-16 text-right font-mono text-xs text-slate-200">
                {settings.bufferMs} ms
              </span>
            </div>
          </div>

          <div className="flex items-center justify-between gap-4 border-b border-slate-800/80 pb-4">
            <div className="max-w-lg">
              <label
                htmlFor="drift-comp-toggle"
                className="text-sm font-medium text-slate-100"
              >
                Hardware Clock-Drift Compensation
              </label>
              <p className="mt-0.5 text-xs text-slate-400">
                Smoothly adjusts secondary output resampling within ±0.35% to prevent gradual underruns across independent audio clocks during long sessions.
              </p>
            </div>
            <input
              id="drift-comp-toggle"
              type="checkbox"
              checked={settings.driftCompensation}
              onChange={(e) =>
                onSaveSettings({
                  ...settings,
                  driftCompensation: e.target.checked,
                })
              }
              className="h-4 w-4 cursor-pointer accent-sky-400"
            />
          </div>

          <div className="flex items-center justify-between gap-4 border-b border-slate-800/80 pb-4">
            <div className="max-w-lg">
              <label
                htmlFor="auto-reconnect-toggle"
                className="text-sm font-medium text-slate-100"
              >
                Automatic Device Reconnection
              </label>
              <p className="mt-0.5 text-xs text-slate-400">
                Automatically resumes duplication to a disconnected Bluetooth or USB headset when Windows reports it Active again.
              </p>
            </div>
            <input
              id="auto-reconnect-toggle"
              type="checkbox"
              checked={settings.autoReconnect}
              onChange={(e) =>
                onSaveSettings({
                  ...settings,
                  autoReconnect: e.target.checked,
                })
              }
              className="h-4 w-4 cursor-pointer accent-sky-400"
            />
          </div>

          <div className="flex items-center justify-between gap-4 border-b border-slate-800/80 pb-4">
            <div className="max-w-lg">
              <label
                htmlFor="minimize-tray-toggle"
                className="text-sm font-medium text-slate-100"
              >
                Run in Background Tray on Window Close
              </label>
              <p className="mt-0.5 text-xs text-slate-400">
                When enabled, closing the window hides DualAudio to the Windows system tray so duplication continues uninterrupted. Use Quit in the header or tray menu to stop audio and exit completely.
              </p>
            </div>
            <input
              id="minimize-tray-toggle"
              type="checkbox"
              checked={settings.minimizeToTray}
              onChange={(e) =>
                onSaveSettings({
                  ...settings,
                  minimizeToTray: e.target.checked,
                })
              }
              className="h-4 w-4 cursor-pointer accent-sky-400"
            />
          </div>

          <div className="rounded-lg border border-slate-800 bg-slate-950/60 p-4 text-xs text-slate-300">
            <p className="font-medium text-slate-100">
              Synchronization Note for Bluetooth Hardware
            </p>
            <p className="mt-1 leading-relaxed text-slate-400">
              Bluetooth A2DP headphones typically add 150–300 ms of wireless codec buffering inside the headset/stack that user-space Windows software cannot remove. Use the per-output Sync Offset control on the Dashboard when aligning multiple secondary outputs.
            </p>
          </div>

          <div className="rounded-lg border border-slate-800 bg-slate-950/60 p-4 text-xs text-slate-300">
            <p className="font-medium text-slate-100">
              Launch Behavior & System Policy
            </p>
            <p className="mt-1 leading-relaxed text-slate-400">
              Automatic Windows startup launch is disabled by design. DualAudio runs strictly on demand and leaves zero background services or startup tasks once quit.
            </p>
          </div>
        </div>
      </section>

      <section
        aria-labelledby="support-chai-heading"
        className="rounded-xl border border-amber-500/25 bg-slate-900/70 p-5"
      >
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-start gap-3">
            <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-amber-500/30 bg-amber-500/10 text-amber-300">
              <Coffee className="h-4 w-4" aria-hidden="true" />
            </div>
            <div>
              <h2
                id="support-chai-heading"
                className="text-base font-semibold text-slate-100"
              >
                Buy Me a Chai
              </h2>
              <p className="mt-0.5 max-w-xl text-xs leading-relaxed text-slate-400">
                DualAudio is free, open-source, and has no ads or telemetry. If it helped you share audio without virtual cables, consider supporting ongoing maintenance with a cup of chai.
              </p>
            </div>
          </div>

          {SUPPORT_CONFIG.buyMeAChaiUrl ? (
            <a
              href={SUPPORT_CONFIG.buyMeAChaiUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 rounded-lg border border-amber-400/40 bg-amber-500/15 px-3.5 py-2 text-xs font-semibold text-amber-200 transition-colors hover:bg-amber-500/25"
            >
              <Coffee className="h-3.5 w-3.5" aria-hidden="true" />
              Buy Me a Chai
              <ExternalLink className="h-3 w-3" aria-hidden="true" />
            </a>
          ) : (
            <span className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 font-mono text-[11px] text-slate-400">
              Configure URL in src/config/support.js
            </span>
          )}
        </div>
      </section>

      <section
        aria-labelledby="safety-audit-heading"
        className="rounded-xl border border-slate-800 bg-slate-900/70 p-5"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 text-sky-400" aria-hidden="true" />
            <h2
              id="safety-audit-heading"
              className="text-base font-semibold text-slate-100"
            >
              Windows Audio State Snapshot (Read-Only)
            </h2>
          </div>
          <button
            type="button"
            onClick={inspectSystemState}
            className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-slate-600 hover:bg-slate-800"
          >
            Inspect Current Defaults
          </button>
        </div>

        {snapshotError && (
          <p className="mt-3 text-xs text-rose-300">{snapshotError}</p>
        )}

        {snapshot && (
          <dl className="mt-4 grid gap-2 rounded-lg border border-slate-800 bg-slate-950/70 p-3 font-mono text-[11px] text-slate-300">
            <div>
              <dt className="text-slate-500">Default Playback (Console)</dt>
              <dd className="truncate">{snapshot.defaultRenderConsole ?? "None"}</dd>
            </div>
            <div>
              <dt className="text-slate-500">Default Communications</dt>
              <dd className="truncate">
                {snapshot.defaultRenderCommunications ?? "None"}
              </dd>
            </div>
            <div>
              <dt className="text-slate-500">Default Recording (Console)</dt>
              <dd className="truncate">
                {snapshot.defaultCaptureConsole ?? "None"}
              </dd>
            </div>
            <div>
              <dt className="text-slate-500">Enumerated Render Endpoints</dt>
              <dd>{snapshot.renderEndpointIds.length}</dd>
            </div>
          </dl>
        )}
      </section>
    </main>
  );
}
