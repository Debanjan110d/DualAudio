import { Check, Plus, Volume2, VolumeX } from "lucide-react";
import { DeviceKindIcon, formatAudioSpec, getDeviceKindLabel } from "./PrimarySourceCard.jsx";

function connectionBadgeStyle(state) {
  switch (state) {
    case "active":
      return "border-emerald-500/30 bg-emerald-500/10 text-emerald-300";
    case "unplugged":
      return "border-amber-500/30 bg-amber-500/10 text-amber-300";
    default:
      return "border-slate-700 bg-slate-800 text-slate-400";
  }
}

function playbackStatusLabel(status) {
  switch (status) {
    case "pending":
      return "Starting";
    case "buffering":
      return "Buffering";
    case "playing":
      return "Playing";
    case "deviceDisconnected":
      return "Disconnected";
    case "reconnecting":
      return "Reconnecting";
    case "error":
      return "Error";
    default:
      return "Standby";
  }
}

export default function OutputDeviceCard({
  device,
  selected,
  config,
  runtime,
  onToggle,
  onVolumeChange,
  onMuteToggle,
  onDelayChange,
}) {
  const isActive = device.state === "active";
  const volume = config?.volume ?? 1.0;
  const muted = config?.muted ?? false;
  const delayMs = config?.delayMs ?? 0;
  const volumePercent = Math.round(volume * 100);

  return (
    <li
      className={`rounded-xl border p-4 transition-colors ${
        selected
          ? "border-sky-500/60 bg-sky-950/20"
          : "border-slate-800 bg-slate-950/60"
      }`}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 flex-1 items-start gap-3">
          <div
            className={`mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border ${
              selected
                ? "border-sky-500/40 bg-sky-500/15 text-sky-300"
                : "border-slate-800 bg-slate-900 text-slate-300"
            }`}
          >
            <DeviceKindIcon kind={device.kind} className="h-4 w-4" />
          </div>
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="truncate text-sm font-medium text-slate-100">
                {device.name}
              </span>
              <span
                className={`rounded-full border px-2 py-0.5 text-[11px] font-medium capitalize ${connectionBadgeStyle(device.state)}`}
              >
                {device.state}
              </span>
              {runtime && (
                <span className="rounded-full border border-slate-700 bg-slate-900 px-2 py-0.5 text-[11px] font-medium text-slate-200">
                  {playbackStatusLabel(runtime.status)}
                </span>
              )}
            </div>
            <p className="mt-0.5 truncate text-xs text-slate-400">
              {getDeviceKindLabel(device.kind)}
              {device.interfaceName ? ` · ${device.interfaceName}` : ""}
              {device.format ? ` · ${formatAudioSpec(device.format)}` : ""}
            </p>
          </div>
        </div>

        <button
          type="button"
          disabled={!isActive && !selected}
          aria-pressed={selected}
          onClick={() => onToggle(device.id)}
          className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-400 disabled:cursor-not-allowed disabled:opacity-45 ${
            selected
              ? "border border-sky-400/50 bg-sky-500/20 text-sky-200 hover:bg-sky-500/30"
              : "border border-slate-700 bg-slate-900 text-slate-200 hover:border-slate-600 hover:bg-slate-800"
          }`}
        >
          {selected ? (
            <>
              <Check className="h-3.5 w-3.5" aria-hidden="true" />
              Remove Output
            </>
          ) : (
            <>
              <Plus className="h-3.5 w-3.5" aria-hidden="true" />
              Add Output
            </>
          )}
        </button>
      </div>

      {selected && (
        <div className="mt-4 space-y-3 border-t border-slate-800/80 pt-3">
          <div className="flex flex-wrap items-center gap-3">
            <button
              type="button"
              aria-pressed={muted}
              aria-label={muted ? `Unmute ${device.name}` : `Mute ${device.name}`}
              onClick={() => onMuteToggle(device.id)}
              className={`inline-flex w-24 items-center justify-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-400 ${
                muted
                  ? "border-amber-500/40 bg-amber-500/15 text-amber-200"
                  : "border-slate-700 bg-slate-900 text-slate-200 hover:bg-slate-800"
              }`}
            >
              {muted ? (
                <>
                  <VolumeX className="h-3.5 w-3.5" aria-hidden="true" />
                  Muted
                </>
              ) : (
                <>
                  <Volume2 className="h-3.5 w-3.5" aria-hidden="true" />
                  Mute
                </>
              )}
            </button>

            <div className="flex min-w-[180px] flex-1 items-center gap-3">
              <label
                htmlFor={`vol-${device.id}`}
                className="text-xs text-slate-400"
              >
                Volume
              </label>
              <input
                id={`vol-${device.id}`}
                type="range"
                min="0"
                max="150"
                step="1"
                value={volumePercent}
                aria-label={`Volume for ${device.name}`}
                onChange={(e) => onVolumeChange(device.id, Number(e.target.value) / 100)}
                className="h-1.5 flex-1 cursor-pointer accent-sky-400"
              />
              <span className="w-11 text-right font-mono text-xs text-slate-200">
                {volumePercent}%
              </span>
            </div>

            <div className="flex items-center gap-2">
              <label
                htmlFor={`delay-${device.id}`}
                className="text-xs text-slate-400"
              >
                Sync Offset
              </label>
              <input
                id={`delay-${device.id}`}
                type="number"
                min="0"
                max="500"
                step="5"
                value={delayMs}
                aria-label={`Sync offset in milliseconds for ${device.name}`}
                onChange={(e) => onDelayChange(device.id, e.target.value)}
                className="w-16 rounded-md border border-slate-700 bg-slate-900 px-2 py-1 text-right font-mono text-xs text-slate-100 focus:border-sky-400 focus:outline-none"
              />
              <span className="text-xs text-slate-500">ms</span>
            </div>
          </div>

          {runtime && (
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-slate-400">
              <span>
                Buffer:{" "}
                <strong className="font-mono text-slate-200">
                  {runtime.bufferFillPercent.toFixed(0)}%
                </strong>
              </span>
              <span>
                Est. Pipeline Latency:{" "}
                <strong className="font-mono text-slate-200">
                  {runtime.estimatedLatencyMs.toFixed(1)} ms
                </strong>
              </span>
              <span>
                Drift Adj:{" "}
                <strong className="font-mono text-slate-200">
                  {runtime.driftPpm >= 0 ? "+" : ""}
                  {runtime.driftPpm.toFixed(1)} ppm
                </strong>
              </span>
              <span>
                Underruns:{" "}
                <strong className="font-mono text-slate-200">
                  {runtime.underruns}
                </strong>
              </span>
            </div>
          )}

          {runtime?.lastError && (
            <p className="rounded-md border border-rose-500/30 bg-rose-950/30 px-2.5 py-1.5 text-xs text-rose-200">
              {runtime.lastError}
            </p>
          )}
        </div>
      )}
    </li>
  );
}
