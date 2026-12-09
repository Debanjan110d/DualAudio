import { Bluetooth, Headphones, Monitor, Speaker, Usb } from "lucide-react";

export function formatAudioSpec(format) {
  if (!format) return "Format unavailable";
  const rateKhz = (format.sampleRate / 1000).toFixed(format.sampleRate % 1000 === 0 ? 0 : 1);
  const channelLabel =
    format.channels === 1
      ? "Mono"
      : format.channels === 2
        ? "Stereo"
        : `${format.channels} ch`;
  return `${rateKhz} kHz · ${channelLabel} · ${format.bitsPerSample}-bit ${format.sampleType}`;
}

export function getDeviceKindLabel(kind) {
  switch (kind) {
    case "bluetooth":
      return "Bluetooth";
    case "wiredHeadphones":
      return "Headphones";
    case "usbAudio":
      return "USB Audio";
    case "hdmiDisplay":
      return "HDMI / Display";
    case "lineOut":
      return "Line Out";
    case "speakers":
      return "Speakers";
    default:
      return "Audio Output";
  }
}

export function DeviceKindIcon({ kind, className = "h-4 w-4" }) {
  switch (kind) {
    case "bluetooth":
      return <Bluetooth className={className} aria-hidden="true" />;
    case "wiredHeadphones":
      return <Headphones className={className} aria-hidden="true" />;
    case "usbAudio":
      return <Usb className={className} aria-hidden="true" />;
    case "hdmiDisplay":
      return <Monitor className={className} aria-hidden="true" />;
    default:
      return <Speaker className={className} aria-hidden="true" />;
  }
}

export function formatEngineStatusLabel(status) {
  switch (status) {
    case "idle":
      return "Idle";
    case "initializing":
      return "Initializing";
    case "capturingAudio":
      return "Capturing Audio";
    case "playing":
      return "Playing";
    case "deviceDisconnected":
      return "Device Disconnected";
    case "reconnecting":
      return "Reconnecting";
    case "error":
      return "Error";
    default:
      return "Idle";
  }
}

export default function PrimarySourceCard({ device, telemetry }) {
  const rmsDb = telemetry?.captureRmsDb ?? -96;
  const meterPercent = Math.max(0, Math.min(100, ((rmsDb + 72) / 72) * 100));
  const captureStatusLabel = formatEngineStatusLabel(telemetry?.status ?? "idle");

  return (
    <section
      aria-labelledby="primary-source-heading"
      className="rounded-xl border border-slate-800 bg-slate-900/70 p-5"
    >
      <div className="mb-3 flex items-center justify-between gap-2">
        <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
          Primary Audio Source
        </span>
        <span className="rounded-full border border-sky-500/30 bg-sky-500/10 px-2.5 py-0.5 text-xs font-medium text-sky-300">
          Windows Default
        </span>
      </div>

      {device ? (
        <div className="space-y-4">
          <div className="flex items-start gap-3">
            <div className="mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-sky-500/30 bg-sky-500/10 text-sky-300">
              <DeviceKindIcon kind={device.kind} className="h-5 w-5" />
            </div>
            <div className="min-w-0 flex-1">
              <h2
                id="primary-source-heading"
                className="truncate text-base font-semibold text-slate-50"
                title={device.name}
              >
                {device.name}
              </h2>
              <p className="mt-0.5 truncate text-xs text-slate-400">
                {getDeviceKindLabel(device.kind)}
                {device.interfaceName ? ` · ${device.interfaceName}` : ""}
              </p>
            </div>
          </div>

          <dl className="grid grid-cols-2 gap-3 rounded-lg border border-slate-800 bg-slate-950/70 p-3 text-xs">
            <div>
              <dt className="text-slate-500">Connection</dt>
              <dd className="mt-0.5 font-medium capitalize text-emerald-300">
                {device.state}
              </dd>
            </div>
            <div>
              <dt className="text-slate-500">Capture Status</dt>
              <dd className="mt-0.5 font-medium text-slate-200">
                {captureStatusLabel}
              </dd>
            </div>
            <div className="col-span-2">
              <dt className="text-slate-500">Mix Format</dt>
              <dd className="mt-0.5 font-mono text-slate-200">
                {formatAudioSpec(device.format)}
              </dd>
            </div>
          </dl>

          <div>
            <div className="mb-1.5 flex items-center justify-between text-xs">
              <span className="text-slate-400">Loopback Signal Level</span>
              <span className="font-mono text-slate-300">
                {telemetry?.captureFramesTotal > 0
                  ? `${rmsDb.toFixed(1)} dBFS`
                  : "Inactive"}
              </span>
            </div>
            <div
              className="h-2 w-full overflow-hidden rounded-full bg-slate-800"
              aria-hidden="true"
            >
              <div
                className="h-full rounded-full bg-sky-400 transition-[width] duration-150"
                style={{ width: `${meterPercent}%` }}
              />
            </div>
          </div>

          <p className="text-xs leading-relaxed text-slate-400">
            Windows continues playing normally to this device. DualAudio taps its mix via WASAPI loopback and never routes audio back into it.
          </p>
        </div>
      ) : (
        <div className="rounded-lg border border-dashed border-slate-700 bg-slate-950/50 p-4">
          <h2 id="primary-source-heading" className="text-sm font-medium text-slate-200">
            No Default Playback Device Found
          </h2>
          <p className="mt-1 text-xs text-slate-400">
            Enable or connect a playback device in Windows Sound Settings, then click Refresh Devices.
          </p>
        </div>
      )}
    </section>
  );
}
