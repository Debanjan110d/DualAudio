use serde::{Deserialize, Serialize};
use wasapi::{DeviceEnumerator, Direction, Role};

use crate::audio::device_manager::ensure_com_mta;
use crate::audio::errors::AudioError;

/// Read-only snapshot of Windows default audio roles and active endpoints for system-safety verification.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemAudioSnapshot {
    pub default_render_console: Option<String>,
    pub default_render_multimedia: Option<String>,
    pub default_render_communications: Option<String>,
    pub default_capture_console: Option<String>,
    pub default_capture_multimedia: Option<String>,
    pub default_capture_communications: Option<String>,
    pub render_endpoint_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SafetyVerificationReport {
    pub unchanged: bool,
    pub differences: Vec<String>,
}

/// Captures a non-mutating snapshot of Windows audio defaults and endpoints.
pub fn capture_system_snapshot() -> Result<SystemAudioSnapshot, AudioError> {
    ensure_com_mta()?;
    let enumerator = DeviceEnumerator::new()
        .map_err(|e| AudioError::Enumeration(format!("Safety snapshot enumerator failed: {e}")))?;

    let get_id = |dir: Direction, role: Role| -> Option<String> {
        enumerator
            .get_default_device_for_role(dir, role)
            .ok()
            .and_then(|d| d.get_id().ok())
    };

    let mut render_endpoint_ids = Vec::new();
    if let Ok(collection) = enumerator.get_device_collection(Direction::Render) {
        for dev in (&collection).into_iter().flatten() {
            if let Ok(id) = dev.get_id() {
                render_endpoint_ids.push(id);
            }
        }
    }
    render_endpoint_ids.sort();

    Ok(SystemAudioSnapshot {
        default_render_console: get_id(Direction::Render, Role::Console),
        default_render_multimedia: get_id(Direction::Render, Role::Multimedia),
        default_render_communications: get_id(Direction::Render, Role::Communications),
        default_capture_console: get_id(Direction::Capture, Role::Console),
        default_capture_multimedia: get_id(Direction::Capture, Role::Multimedia),
        default_capture_communications: get_id(Direction::Capture, Role::Communications),
        render_endpoint_ids,
    })
}

/// Verifies that no Windows default playback/communications/recording endpoints were altered.
pub fn verify_snapshots_unchanged(
    before: &SystemAudioSnapshot,
    after: &SystemAudioSnapshot,
) -> SafetyVerificationReport {
    let mut differences = Vec::new();

    if before.default_render_console != after.default_render_console {
        differences.push("Default playback device (Console) changed".to_string());
    }
    if before.default_render_multimedia != after.default_render_multimedia {
        differences.push("Default playback device (Multimedia) changed".to_string());
    }
    if before.default_render_communications != after.default_render_communications {
        differences.push("Default communications playback device changed".to_string());
    }
    if before.default_capture_console != after.default_capture_console {
        differences.push("Default recording device (Console) changed".to_string());
    }
    if before.default_capture_multimedia != after.default_capture_multimedia {
        differences.push("Default recording device (Multimedia) changed".to_string());
    }
    if before.default_capture_communications != after.default_capture_communications {
        differences.push("Default communications recording device changed".to_string());
    }

    SafetyVerificationReport {
        unchanged: differences.is_empty(),
        differences,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_unchanged_and_changed_snapshots() {
        let snap_a = SystemAudioSnapshot {
            default_render_console: Some("id-1".into()),
            default_render_multimedia: Some("id-1".into()),
            default_render_communications: Some("id-2".into()),
            default_capture_console: Some("mic-1".into()),
            default_capture_multimedia: Some("mic-1".into()),
            default_capture_communications: Some("mic-1".into()),
            render_endpoint_ids: vec!["id-1".into(), "id-2".into()],
        };

        let ok = verify_snapshots_unchanged(&snap_a, &snap_a);
        assert!(ok.unchanged);
        assert!(ok.differences.is_empty());

        let mut snap_b = snap_a.clone();
        snap_b.default_render_console = Some("id-2".into());
        let diff = verify_snapshots_unchanged(&snap_a, &snap_b);
        assert!(!diff.unchanged);
        assert_eq!(diff.differences.len(), 1);
    }

    #[test]
    fn repeated_system_snapshots_remain_identical() {
        let Ok(before) = capture_system_snapshot() else {
            // Headless CI VMs may not have Windows Audio Service running.
            return;
        };
        let after = capture_system_snapshot().expect("second snapshot should succeed");
        let report = verify_snapshots_unchanged(&before, &after);
        assert!(
            report.unchanged,
            "Unexpected differences: {:?}",
            report.differences
        );
    }
}
