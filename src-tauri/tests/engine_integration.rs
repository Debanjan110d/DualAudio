use dualaudio_lib::audio::audio_buffer::create_frame_ring_buffer;
use dualaudio_lib::audio::audio_router::AudioRouter;
use dualaudio_lib::audio::audio_state::{
    EngineSettings, EngineStatus, OutputPlaybackStatus, OutputTargetConfig,
};
use dualaudio_lib::audio::device_manager::enumerate_render_devices;
use dualaudio_lib::audio::errors::AudioError;
use dualaudio_lib::safety::{capture_system_snapshot, verify_snapshots_unchanged};
use std::sync::atomic::Ordering;

#[test]
fn integration_rejects_invalid_settings_and_empty_targets() {
    let mut router = AudioRouter::new();
    let bad_settings = EngineSettings {
        buffer_ms: 5,
        ..Default::default()
    };
    assert!(matches!(
        router.update_settings(bad_settings),
        Err(AudioError::InvalidConfig(_))
    ));

    let err = router.start(vec![], None).unwrap_err();
    assert!(matches!(err, AudioError::InvalidConfig(_)));
}

#[test]
fn integration_prevents_primary_device_feedback_loop_and_preserves_windows_state() {
    let Ok(before) = capture_system_snapshot() else {
        return;
    };
    let Ok(devices) = enumerate_render_devices() else {
        return;
    };
    if let Some(primary) = devices.default_device {
        let mut router = AudioRouter::new();
        let err = router
            .start(
                vec![OutputTargetConfig {
                    device_id: primary.id.clone(),
                    volume: 1.0,
                    muted: false,
                    delay_ms: 0,
                }],
                None,
            )
            .unwrap_err();

        assert!(
            matches!(err, AudioError::FeedbackLoopPrevented(_)),
            "Expected FeedbackLoopPrevented, got {err:?}"
        );
        assert!(router.stop().is_ok());
        assert_eq!(router.telemetry().status, EngineStatus::Idle);
    }

    let after = capture_system_snapshot().unwrap();
    let report = verify_snapshots_unchanged(&before, &after);
    assert!(
        report.unchanged,
        "Windows audio configuration changed: {:?}",
        report.differences
    );
}

#[test]
fn integration_missing_secondary_output_is_isolated_and_cleanup_succeeds() {
    let Ok(devices) = enumerate_render_devices() else {
        return;
    };
    if devices.default_device.is_none() {
        return;
    }

    let before = capture_system_snapshot().unwrap();
    let mut router = AudioRouter::new();
    let result = router.start(
        vec![OutputTargetConfig {
            device_id: "{0.0.0.00000000}.{non-existent-device-id}".to_string(),
            volume: 1.0,
            muted: false,
            delay_ms: 0,
        }],
        None,
    );

    if let Ok(tel) = result {
        assert_eq!(tel.outputs.len(), 1);
        assert_eq!(tel.outputs[0].status, OutputPlaybackStatus::Error);
    }

    let report = router.stop().unwrap();
    if let Some(rep) = report {
        assert!(rep.unchanged, "Differences: {:?}", rep.differences);
    }
    let after = capture_system_snapshot().unwrap();
    assert!(verify_snapshots_unchanged(&before, &after).unchanged);
}

#[test]
fn integration_repeated_start_stop_cycles_clean_up_and_leave_system_unchanged() {
    let Ok(devices) = enumerate_render_devices() else {
        return;
    };
    if devices.default_device.is_none() {
        return;
    }

    let before = capture_system_snapshot().unwrap();
    let mut router = AudioRouter::new();

    for cycle in 0..3 {
        let _ = router.start(
            vec![OutputTargetConfig {
                device_id: format!("{{0.0.0.00000000}}.{{missing-cycle-{cycle}}}"),
                volume: 0.9,
                muted: false,
                delay_ms: 20,
            }],
            Some(EngineSettings {
                buffer_ms: 80,
                auto_reconnect: true,
                drift_compensation: true,
                ..Default::default()
            }),
        );
        let report = router.stop().unwrap();
        if let Some(rep) = report {
            assert!(
                rep.unchanged,
                "Cycle {cycle} altered Windows defaults: {:?}",
                rep.differences
            );
        }
        let tel = router.telemetry();
        assert_eq!(tel.status, EngineStatus::Idle);
        assert!(tel.outputs.is_empty());
    }

    let after = capture_system_snapshot().unwrap();
    assert!(verify_snapshots_unchanged(&before, &after).unchanged);
}

#[test]
fn integration_multi_output_ring_buffers_isolate_slow_consumer() {
    let (mut prod_fast, mut cons_fast, stats_fast) = create_frame_ring_buffer(128, 2);
    let (mut prod_slow, _cons_slow, stats_slow) = create_frame_ring_buffer(128, 2);

    let chunk = vec![0.25_f32; 64 * 2];
    let mut out = vec![0.0_f32; 64 * 2];

    for _ in 0..5 {
        prod_fast.push_frames(&chunk);
        prod_slow.push_frames(&chunk);
        let popped = cons_fast.pop_frames_or_zero(&mut out);
        assert_eq!(popped, 64);
    }

    assert_eq!(stats_fast.overruns.load(Ordering::Relaxed), 0);
    assert_eq!(stats_fast.underruns.load(Ordering::Relaxed), 0);
    assert_eq!(stats_slow.overruns.load(Ordering::Relaxed), 192);
}
