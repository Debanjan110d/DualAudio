import { Check, Plus } from "lucide-react";
import { DeviceKindIcon, formatAudioSpec, getDeviceKindLabel } from "./PrimarySourceCard.jsx";

function stateBadgeStyle(state) {
  switch (state) {
    case "active":
      return "border-emerald-500/30 bg-emerald-500/10 text-emerald-300";
    case "unplugged":
      return "border-amber-500/30 bg-amber-500/10 text-amber-300";
    default:
      return "border-slate-700 bg-slate-800 text-slate-400";
  }
}

export default function DeviceList({ devices, selectedIds, onToggleOutput, loading }) {
  return (
    <section
      aria-labelledby="secondary-outputs-heading"
      className="rounded-xl border border-slate-800 bg-slate-900/70 p-5"
    >
      <div className="mb-4 flex items-center justify-between gap-2">
        <div>
          <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            Additional Output Devices
          </span>
          <h2 id="secondary-outputs-heading" className="mt-0.5 text-base font-semibold text-slate-100">
            Select Secondary Outputs ({selectedIds.length} selected)
          </h2>
        </div>
      </div>

      {loading && devices.length === 0 ? (
        <p className="text-sm text-slate-400">Scanning Windows playback endpoints...</p>
      ) : devices.length === 0 ? (
        <div className="rounded-lg border border-dashed border-slate-700 bg-slate-950/50 p-5">
          <p className="text-sm font-medium text-slate-200">
            No additional playback devices detected
          </p>
          <p className="mt-1 text-xs leading-relaxed text-slate-400">
            Plug in wired headphones, pair Bluetooth headphones, or connect a USB audio device to duplicate system audio to a second output.
          </p>
        </div>
      ) : (
        <ul className="space-y-3">
          {devices.map((device) => {
            const isSelected = selectedIds.includes(device.id);
            const isActive = device.state === "active";
            return (
              <li
                key={device.id}
                className={`rounded-xl border p-4 transition-colors ${
                  isSelected
                    ? "border-sky-500/60 bg-sky-950/20"
                    : "border-slate-800 bg-slate-950/60"
                }`}
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex min-w-0 flex-1 items-start gap-3">
                    <div
                      className={`mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border ${
                        isSelected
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
                          className={`rounded-full border px-2 py-0.5 text-[11px] font-medium capitalize ${stateBadgeStyle(device.state)}`}
                        >
                          {device.state}
                        </span>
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
                    disabled={!isActive}
                    aria-pressed={isSelected}
                    onClick={() => onToggleOutput(device.id)}
                    className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-400 disabled:cursor-not-allowed disabled:opacity-45 ${
                      isSelected
                        ? "border border-sky-400/50 bg-sky-500/20 text-sky-200 hover:bg-sky-500/30"
                        : "border border-slate-700 bg-slate-900 text-slate-200 hover:border-slate-600 hover:bg-slate-800"
                    }`}
                  >
                    {isSelected ? (
                      <>
                        <Check className="h-3.5 w-3.5" aria-hidden="true" />
                        Added
                      </>
                    ) : (
                      <>
                        <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                        Add Output
                      </>
                    )}
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
