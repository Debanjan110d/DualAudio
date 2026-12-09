import { useState } from "react";
import { Bluetooth, Headphones, Volume2, VolumeX } from "lucide-react";

/**
 * Interactive preview demonstrating DualAudio's primary + secondary headphone routing model.
 * Uses clearly labeled sample device data so visitors understand the workflow before downloading.
 */
export default function RoutingPreview() {
  const [wiredVolume, setWiredVolume] = useState(85);
  const [wiredMuted, setWiredMuted] = useState(false);
  const [duplicating, setDuplicating] = useState(true);

  return (
    <div className="rounded-2xl border border-slate-800 bg-[#0b0f17] p-5 text-slate-100 shadow-lg">
      <div className="mb-4 flex items-center justify-between gap-2 border-b border-slate-800 pb-3">
        <div>
          <span className="font-mono text-[10px] uppercase tracking-wider text-slate-400">
            Interactive UI Preview · Sample Devices
          </span>
          <p className="text-sm font-semibold text-slate-50">
            DualAudio Routing Session
          </p>
        </div>
        <button
          type="button"
          onClick={() => setDuplicating((v) => !v)}
          className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors ${
            duplicating
              ? "bg-rose-600 text-white hover:bg-rose-500"
              : "bg-sky-500 text-slate-950 hover:bg-sky-400"
          }`}
        >
          {duplicating ? "Stop Duplication" : "Start Duplication"}
        </button>
      </div>

      <div className="space-y-3">
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-3.5">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
              Primary Output (Windows Default)
            </span>
            <span className="rounded-full border border-sky-500/30 bg-sky-500/10 px-2 py-0.5 text-[11px] font-medium text-sky-300">
              Untouched
            </span>
          </div>
          <div className="mt-2 flex items-center gap-2.5">
            <Bluetooth className="h-4 w-4 text-sky-400" aria-hidden="true" />
            <div>
              <p className="text-sm font-medium text-slate-100">
                Bluetooth Headphones (Person A)
              </p>
              <p className="font-mono text-[11px] text-slate-400">
                48 kHz · Stereo · WASAPI Loopback Source
              </p>
            </div>
          </div>
        </div>

        <div className="rounded-xl border border-sky-500/50 bg-sky-950/20 p-3.5">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <Headphones className="h-4 w-4 text-sky-300" aria-hidden="true" />
              <div>
                <p className="text-sm font-medium text-slate-100">
                  Wired Headphones (Person B)
                </p>
                <p className="font-mono text-[11px] text-slate-400">
                  Secondary Output · {duplicating ? "Playing" : "Standby"}
                </p>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setWiredMuted((m) => !m)}
              aria-pressed={wiredMuted}
              aria-label={wiredMuted ? "Unmute sample wired headphones" : "Mute sample wired headphones"}
              className={`inline-flex items-center gap-1 rounded-md border px-2 py-1 text-xs font-medium ${
                wiredMuted
                  ? "border-amber-500/40 bg-amber-500/15 text-amber-200"
                  : "border-slate-700 bg-slate-900 text-slate-200"
              }`}
            >
              {wiredMuted ? (
                <VolumeX className="h-3.5 w-3.5" aria-hidden="true" />
              ) : (
                <Volume2 className="h-3.5 w-3.5" aria-hidden="true" />
              )}
              {wiredMuted ? "Muted" : "Mute"}
            </button>
          </div>

          <div className="mt-3 flex items-center gap-3">
            <label htmlFor="preview-vol" className="text-xs text-slate-400">
              Volume
            </label>
            <input
              id="preview-vol"
              type="range"
              min="0"
              max="150"
              value={wiredVolume}
              onChange={(e) => setWiredVolume(Number(e.target.value))}
              className="h-1.5 flex-1 cursor-pointer accent-sky-400"
            />
            <span className="w-10 text-right font-mono text-xs text-slate-200">
              {wiredVolume}%
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
