import { useCallback, useEffect, useMemo, useState } from "react";
import {
  addOutputDevice,
  getEngineStatus,
  listAudioDevices,
  onDevicesChanged,
  onEngineStatusChanged,
  quitApp,
  removeOutputDevice,
  setOutputDelay,
  setOutputMute,
  setOutputVolume,
  startDuplication,
  stopDuplication,
  updateEngineSettings,
} from "../services/tauri.js";

const DEFAULT_OUTPUT_CONFIG = {
  volume: 1.0,
  muted: false,
  delayMs: 0,
};

const DEFAULT_SETTINGS = {
  bufferMs: 60,
  autoReconnect: true,
  driftCompensation: true,
  minimizeToTray: true,
};

export function useDualAudioEngine() {
  const [snapshot, setSnapshot] = useState({ defaultDevice: null, devices: [] });
  const [selectedConfigs, setSelectedConfigs] = useState({});
  const [settings, setSettings] = useState(DEFAULT_SETTINGS);
  const [telemetry, setTelemetry] = useState({
    status: "idle",
    primaryDeviceId: null,
    primaryDeviceName: null,
    captureSampleRate: 0,
    captureChannels: 0,
    captureFramesTotal: 0,
    captureDiscontinuities: 0,
    captureRmsDb: -96,
    captureSignalActive: false,
    outputs: [],
    safetyVerified: null,
    lastError: null,
  });
  const [safetyReport, setSafetyReport] = useState(null);
  const [loadingDevices, setLoadingDevices] = useState(true);
  const [busyAction, setBusyAction] = useState(false);
  const [error, setError] = useState(null);

  const applySnapshot = useCallback((next) => {
    const safeSnapshot = next ?? { defaultDevice: null, devices: [] };
    setSnapshot(safeSnapshot);
    const defaultId = safeSnapshot.defaultDevice?.id ?? null;
    setSelectedConfigs((prev) => {
      const updated = {};
      for (const [id, cfg] of Object.entries(prev)) {
        if (id !== defaultId) {
          updated[id] = cfg;
        }
      }
      return updated;
    });
  }, []);

  const refreshDevices = useCallback(async () => {
    setLoadingDevices(true);
    setError(null);
    try {
      const next = await listAudioDevices();
      applySnapshot(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoadingDevices(false);
    }
  }, [applySnapshot]);

  useEffect(() => {
    refreshDevices();
    getEngineStatus()
      .then((tel) => {
        if (tel) setTelemetry(tel);
      })
      .catch(() => {});

    let unlistenDevices = null;
    let unlistenStatus = null;
    let active = true;

    onDevicesChanged((next) => {
      if (active) applySnapshot(next);
    })
      .then((fn) => {
        if (active) unlistenDevices = fn;
        else fn();
      })
      .catch(() => {});

    onEngineStatusChanged((nextTel) => {
      if (active && nextTel) setTelemetry(nextTel);
    })
      .then((fn) => {
        if (active) unlistenStatus = fn;
        else fn();
      })
      .catch(() => {});

    return () => {
      active = false;
      if (unlistenDevices) unlistenDevices();
      if (unlistenStatus) unlistenStatus();
    };
  }, [applySnapshot, refreshDevices]);

  const isRunning =
    telemetry.status !== "idle" && telemetry.status !== "error";

  const secondaryDevices = useMemo(() => {
    const defaultId = snapshot.defaultDevice?.id ?? null;
    return (snapshot.devices || []).filter((device) => device.id !== defaultId);
  }, [snapshot]);

  const selectedIds = useMemo(
    () => Object.keys(selectedConfigs),
    [selectedConfigs]
  );

  const toggleOutput = useCallback(
    async (deviceId) => {
      setError(null);
      const alreadySelected = Boolean(selectedConfigs[deviceId]);
      if (alreadySelected) {
        setSelectedConfigs((prev) => {
          const next = { ...prev };
          delete next[deviceId];
          return next;
        });
        if (isRunning) {
          try {
            const nextTel = await removeOutputDevice(deviceId);
            setTelemetry(nextTel);
          } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
          }
        }
      } else {
        const cfg = { deviceId, ...DEFAULT_OUTPUT_CONFIG };
        setSelectedConfigs((prev) => ({
          ...prev,
          [deviceId]: { ...DEFAULT_OUTPUT_CONFIG },
        }));
        if (isRunning) {
          try {
            const nextTel = await addOutputDevice(cfg);
            setTelemetry(nextTel);
          } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
          }
        }
      }
    },
    [isRunning, selectedConfigs]
  );

  const changeVolume = useCallback(
    async (deviceId, volume) => {
      const clamped = Math.max(0, Math.min(1.5, Number(volume)));
      setSelectedConfigs((prev) => ({
        ...prev,
        [deviceId]: { ...(prev[deviceId] || DEFAULT_OUTPUT_CONFIG), volume: clamped },
      }));
      if (isRunning) {
        try {
          await setOutputVolume(deviceId, clamped);
        } catch (err) {
          setError(err instanceof Error ? err.message : String(err));
        }
      }
    },
    [isRunning]
  );

  const toggleMute = useCallback(
    async (deviceId) => {
      const current = selectedConfigs[deviceId] || DEFAULT_OUTPUT_CONFIG;
      const nextMuted = !current.muted;
      setSelectedConfigs((prev) => ({
        ...prev,
        [deviceId]: { ...current, muted: nextMuted },
      }));
      if (isRunning) {
        try {
          await setOutputMute(deviceId, nextMuted);
        } catch (err) {
          setError(err instanceof Error ? err.message : String(err));
        }
      }
    },
    [isRunning, selectedConfigs]
  );

  const changeDelay = useCallback(
    async (deviceId, delayMs) => {
      const clamped = Math.max(0, Math.min(500, Math.round(Number(delayMs))));
      setSelectedConfigs((prev) => ({
        ...prev,
        [deviceId]: { ...(prev[deviceId] || DEFAULT_OUTPUT_CONFIG), delayMs: clamped },
      }));
      if (isRunning) {
        try {
          await setOutputDelay(deviceId, clamped);
        } catch (err) {
          setError(err instanceof Error ? err.message : String(err));
        }
      }
    },
    [isRunning]
  );

  const start = useCallback(async () => {
    setError(null);
    setSafetyReport(null);
    const targets = Object.entries(selectedConfigs).map(([deviceId, cfg]) => ({
      deviceId,
      volume: cfg.volume,
      muted: cfg.muted,
      delayMs: cfg.delayMs,
    }));

    if (targets.length === 0) {
      setError("Select at least one additional output device before starting.");
      return;
    }

    setBusyAction(true);
    try {
      const nextTel = await startDuplication(targets, settings);
      setTelemetry(nextTel);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(false);
    }
  }, [selectedConfigs, settings]);

  const stop = useCallback(async () => {
    setError(null);
    setBusyAction(true);
    try {
      const result = await stopDuplication();
      if (result?.telemetry) setTelemetry(result.telemetry);
      if (result?.safetyReport) setSafetyReport(result.safetyReport);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(false);
    }
  }, []);

  const saveSettings = useCallback(async (nextSettings) => {
    setError(null);
    setSettings(nextSettings);
    try {
      await updateEngineSettings(nextSettings);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }, []);

  const quit = useCallback(async () => {
    setBusyAction(true);
    try {
      await quitApp();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setBusyAction(false);
    }
  }, []);

  return {
    defaultDevice: snapshot.defaultDevice,
    secondaryDevices,
    selectedConfigs,
    selectedIds,
    settings,
    telemetry,
    safetyReport,
    isRunning,
    loadingDevices,
    busyAction,
    error,
    refreshDevices,
    toggleOutput,
    changeVolume,
    toggleMute,
    changeDelay,
    start,
    stop,
    saveSettings,
    quit,
  };
}
