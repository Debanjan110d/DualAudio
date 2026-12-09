import DeviceList from "../components/DeviceList.jsx";
import PrimarySourceCard from "../components/PrimarySourceCard.jsx";

export default function DashboardPage({ engine }) {
  return (
    <main className="grid gap-5 md:grid-cols-12">
      <div className="md:col-span-5">
        <PrimarySourceCard
          device={engine.defaultDevice}
          telemetry={engine.telemetry}
        />
      </div>
      <div className="md:col-span-7">
        <DeviceList
          devices={engine.secondaryDevices}
          selectedConfigs={engine.selectedConfigs}
          runtimeOutputs={engine.telemetry.outputs}
          loading={engine.loadingDevices}
          onToggleOutput={engine.toggleOutput}
          onVolumeChange={engine.changeVolume}
          onMuteToggle={engine.toggleMute}
          onDelayChange={engine.changeDelay}
        />
      </div>
    </main>
  );
}
