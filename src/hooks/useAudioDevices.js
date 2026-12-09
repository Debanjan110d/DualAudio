import { useCallback, useEffect, useMemo, useState } from "react";
import { listAudioDevices, onDevicesChanged } from "../services/tauri.js";

/**
 * Manages Windows playback device enumeration, live hotplug updates,
 * and selected secondary output device IDs.
 */
export function useAudioDevices() {
  const [snapshot, setSnapshot] = useState({ defaultDevice: null, devices: [] });
  const [selectedIds, setSelectedIds] = useState([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(null);

  const applySnapshot = useCallback((next) => {
    const safeSnapshot = next ?? { defaultDevice: null, devices: [] };
    setSnapshot(safeSnapshot);
    const defaultId = safeSnapshot.defaultDevice?.id ?? null;
    const validSecondaryIds = new Set(
      (safeSnapshot.devices || [])
        .filter((d) => d.id !== defaultId && d.state === "active")
        .map((d) => d.id)
    );
    setSelectedIds((prev) => prev.filter((id) => validSecondaryIds.has(id)));
  }, []);

  const refreshDevices = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const next = await listAudioDevices();
      applySnapshot(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [applySnapshot]);

  useEffect(() => {
    refreshDevices();
    let unlisten = null;
    let active = true;

    onDevicesChanged((nextSnapshot) => {
      if (active) {
        applySnapshot(nextSnapshot);
      }
    })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => {
        // Non-Tauri test environments do not provide the Tauri event bridge.
      });

    return () => {
      active = false;
      if (unlisten) {
        unlisten();
      }
    };
  }, [applySnapshot, refreshDevices]);

  const toggleOutput = useCallback((deviceId) => {
    setSelectedIds((prev) =>
      prev.includes(deviceId)
        ? prev.filter((id) => id !== deviceId)
        : [...prev, deviceId]
    );
  }, []);

  const secondaryDevices = useMemo(() => {
    const defaultId = snapshot.defaultDevice?.id ?? null;
    return (snapshot.devices || []).filter((device) => device.id !== defaultId);
  }, [snapshot]);

  return {
    defaultDevice: snapshot.defaultDevice,
    allDevices: snapshot.devices,
    secondaryDevices,
    selectedIds,
    loading,
    error,
    refreshDevices,
    toggleOutput,
    setSelectedIds,
  };
}
