/// Clamped proportional-integral controller for cross-device hardware clock drift compensation.
#[derive(Debug, Clone)]
pub struct SyncController {
    target_frames: f64,
    deadband_frames: f64,
    max_adjust: f64,
    smoothed_error: f64,
    integral_error: f64,
}

impl SyncController {
    pub fn new(target_frames: usize, max_drift_ppm: f64) -> Self {
        let target = target_frames.max(64) as f64;
        Self {
            target_frames: target,
            deadband_frames: (target * 0.12).max(32.0),
            max_adjust: (max_drift_ppm / 1_000_000.0).clamp(0.0005, 0.005),
            smoothed_error: 0.0,
            integral_error: 0.0,
        }
    }

    pub fn set_target_frames(&mut self, target_frames: usize) {
        let target = target_frames.max(64) as f64;
        self.target_frames = target;
        self.deadband_frames = (target * 0.12).max(32.0);
    }

    /// Given current ring buffer fill in frames, returns `(resample_factor, drift_ppm)`.
    ///
    /// - If buffer is growing above target (output clock slower than capture), factor < 1.0 slightly
    ///   consumes input faster (fewer output frames per input frame) to drain excess latency.
    /// - If buffer is draining below target (output clock faster than capture), factor > 1.0 slightly
    ///   stretches output to prevent underruns.
    pub fn update(&mut self, current_fill_frames: usize) -> (f64, f32) {
        let raw_error = current_fill_frames as f64 - self.target_frames;
        self.smoothed_error = self.smoothed_error * 0.92 + raw_error * 0.08;

        let effective_error = if self.smoothed_error.abs() <= self.deadband_frames {
            0.0
        } else if self.smoothed_error > 0.0 {
            self.smoothed_error - self.deadband_frames
        } else {
            self.smoothed_error + self.deadband_frames
        };

        let normalized = (effective_error / self.target_frames).clamp(-1.0, 1.0);
        self.integral_error = (self.integral_error + normalized * 0.01).clamp(-0.5, 0.5);

        let adjust = -(normalized * 0.002 + self.integral_error * 0.001)
            .clamp(-self.max_adjust, self.max_adjust);

        let factor = 1.0 + adjust;
        let ppm = (adjust * 1_000_000.0) as f32;
        (factor, ppm)
    }

    pub fn reset(&mut self) {
        self.smoothed_error = 0.0;
        self.integral_error = 0.0;
    }
}

/// Pre-allocated circular delay line supporting dynamic per-output sync offsets (`0..=500 ms`).
pub struct DelayLine {
    buffer: Vec<f32>,
    channels: usize,
    sample_rate: u32,
    max_delay_frames: usize,
    write_pos: usize,
    delay_frames: usize,
}

impl DelayLine {
    pub fn new(
        sample_rate: u32,
        channels: usize,
        max_delay_ms: u32,
        initial_delay_ms: u32,
    ) -> Self {
        let ch = channels.max(1);
        let sr = sample_rate.max(1);
        let max_frames = ((sr as u64 * max_delay_ms.max(1) as u64) / 1000) as usize + 1;
        let initial_frames =
            (((sr as u64 * initial_delay_ms as u64) / 1000) as usize).min(max_frames - 1);
        Self {
            buffer: vec![0.0; max_frames * ch],
            channels: ch,
            sample_rate: sr,
            max_delay_frames: max_frames,
            write_pos: 0,
            delay_frames: initial_frames,
        }
    }

    pub fn set_delay_ms(&mut self, delay_ms: u32) {
        let frames = ((self.sample_rate as u64 * delay_ms as u64) / 1000) as usize;
        self.delay_frames = frames.min(self.max_delay_frames.saturating_sub(1));
    }

    /// Processes interleaved `f32` samples in-place through the delay line.
    pub fn process_in_place(&mut self, samples: &mut [f32]) {
        if self.delay_frames == 0 {
            return;
        }
        let frames = samples.len() / self.channels;
        for f in 0..frames {
            let base = f * self.channels;
            let read_frame = (self.write_pos + self.max_delay_frames - self.delay_frames)
                % self.max_delay_frames;
            let write_idx = self.write_pos * self.channels;
            let read_idx = read_frame * self.channels;

            for ch in 0..self.channels {
                let input = samples[base + ch];
                let delayed = self.buffer[read_idx + ch];
                self.buffer[write_idx + ch] = input;
                samples[base + ch] = delayed;
            }

            self.write_pos = (self.write_pos + 1) % self.max_delay_frames;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_controller_stays_neutral_in_deadband_and_corrects_drift() {
        let mut ctrl = SyncController::new(2880, 4000.0);
        let (factor_mid, ppm_mid) = ctrl.update(2880);
        assert!((factor_mid - 1.0).abs() < 1e-6);
        assert!(ppm_mid.abs() < 0.01);

        // Buffer consistently high -> factor drops below 1.0 to consume faster
        let mut last_factor = 1.0;
        for _ in 0..40 {
            let (f, _) = ctrl.update(5200);
            last_factor = f;
        }
        assert!(
            last_factor < 1.0,
            "expected factor < 1.0, got {last_factor}"
        );
    }

    #[test]
    fn delay_line_shifts_samples_by_configured_delay() {
        let mut dl = DelayLine::new(1000, 1, 50, 3); // 3 frames at 1000 Hz = 3 ms
        let mut samples = [1.0_f32, 2.0, 3.0, 4.0, 5.0];
        dl.process_in_place(&mut samples);
        assert_eq!(samples, [0.0, 0.0, 0.0, 1.0, 2.0]);
    }
}
