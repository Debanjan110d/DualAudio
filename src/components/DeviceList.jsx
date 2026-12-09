import OutputDeviceCard from "./OutputDeviceCard.jsx";

export default function DeviceList({
  devices,
  selectedConfigs,
  runtimeOutputs,
  loading,
  onToggleOutput,
  onVolumeChange,
  onMuteToggle,
  onDelayChange,
}) {
  const runtimeById = new Map(
    (runtimeOutputs || []).map((item) => [item.deviceId, item])
  );

  // Include disconnected/selected devices even if temporarily missing from active enumeration.
  const selectedCount = Object.keys(selectedConfigs).length;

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
            Secondary Outputs ({selectedCount} selected)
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
            Connect wired headphones, pair a Bluetooth headset, or plug in a USB audio adapter to duplicate system audio.
          </p>
        </div>
      ) : (
        <ul className="space-y-3">
          {devices.map((device) => (
            <OutputDeviceCard
              key={device.id}
              device={device}
              selected={Boolean(selectedConfigs[device.id])}
              config={selectedConfigs[device.id]}
              runtime={runtimeById.get(device.id)}
              onToggle={onToggleOutput}
              onVolumeChange={onVolumeChange}
              onMuteToggle={onMuteToggle}
              onDelayChange={onDelayChange}
            />
          ))}
        </ul>
      )}
    </section>
  );
}
