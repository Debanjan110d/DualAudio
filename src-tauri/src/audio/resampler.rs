use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Adjustable, Async, FixedAsync, PolynomialDegree, Resampler};

use crate::audio::errors::AudioError;

/// Maps interleaved `f32` audio frames between arbitrary channel counts without heap allocation.
pub fn map_channels(src: &[f32], src_channels: usize, dst: &mut [f32], dst_channels: usize) {
    let src_ch = src_channels.max(1);
    let dst_ch = dst_channels.max(1);
    let frames = (src.len() / src_ch).min(dst.len() / dst_ch);

    if src_ch == dst_ch {
        let count = frames * src_ch;
        dst[..count].copy_from_slice(&src[..count]);
        return;
    }

    for f in 0..frames {
        let s_base = f * src_ch;
        let d_base = f * dst_ch;

        match (src_ch, dst_ch) {
            (1, _) => {
                let mono = src[s_base];
                if dst_ch >= 2 {
                    dst[d_base] = mono;
                    dst[d_base + 1] = mono;
                    for ch in 2..dst_ch {
                        dst[d_base + ch] = 0.0;
                    }
                } else {
                    dst[d_base] = mono;
                }
            }
            (_, 1) => {
                let mut sum = 0.0_f32;
                for ch in 0..src_ch {
                    sum += src[s_base + ch];
                }
                dst[d_base] = sum / src_ch as f32;
            }
            // Surround (e.g., 5.1 / 7.1) downmix to stereo following ITU-R BS.775 coefficients.
            (n, 2) if n >= 4 => {
                let fl = src[s_base];
                let fr = src[s_base + 1];
                let fc = if n > 2 {
                    src[s_base + 2] * std::f32::consts::FRAC_1_SQRT_2
                } else {
                    0.0
                };
                // Channel 3 is usually LFE; omit or attenuate heavily for headphone clarity.
                let sl = if n > 4 {
                    src[s_base + 4] * std::f32::consts::FRAC_1_SQRT_2
                } else {
                    0.0
                };
                let sr = if n > 5 {
                    src[s_base + 5] * std::f32::consts::FRAC_1_SQRT_2
                } else {
                    0.0
                };
                let bl = if n > 6 { src[s_base + 6] * 0.5 } else { 0.0 };
                let br = if n > 7 { src[s_base + 7] * 0.5 } else { 0.0 };

                dst[d_base] = (fl + fc + sl + bl).clamp(-1.0, 1.0);
                dst[d_base + 1] = (fr + fc + sr + br).clamp(-1.0, 1.0);
            }
            _ => {
                let copy_ch = src_ch.min(dst_ch);
                dst[d_base..d_base + copy_ch].copy_from_slice(&src[s_base..s_base + copy_ch]);
                for ch in copy_ch..dst_ch {
                    dst[d_base + ch] = 0.0;
                }
            }
        }
    }
}

/// Real-time asynchronous sample-rate and drift resampler built on `rubato::Async`.
///
/// Uses fixed output chunk sizing (`FixedAsync::Output`) with pre-allocated scratch buffers so
/// the playback render loop performs zero heap allocations per audio quantum.
pub struct StreamResampler {
    src_rate: u32,
    dst_rate: u32,
    channels: usize,
    base_ratio: f64,
    current_drift_factor: f64,
    resampler: Option<Async<f32>>,
    in_queue: Vec<f32>,
    in_scratch: Vec<f32>,
    out_scratch: Vec<f32>,
}

impl StreamResampler {
    pub fn new(
        src_rate: u32,
        dst_rate: u32,
        channels: usize,
        chunk_frames: usize,
        enable_drift_resampling: bool,
    ) -> Result<Self, AudioError> {
        let ch = channels.max(1);
        let src_r = src_rate.max(8000);
        let dst_r = dst_rate.max(8000);
        let base_ratio = dst_r as f64 / src_r as f64;
        let needs_resampler = src_r != dst_r || enable_drift_resampling;

        let resampler = if needs_resampler {
            let chunk = chunk_frames.clamp(64, 2048);
            let r = Async::<f32>::new_poly(
                base_ratio,
                1.05,
                PolynomialDegree::Cubic,
                chunk,
                ch,
                FixedAsync::Output,
            )
            .map_err(|e| AudioError::FormatConversion(format!("Resampler init failed: {e}")))?;
            Some(r)
        } else {
            None
        };

        let max_in = resampler.as_ref().map_or(chunk_frames * 4, |r| {
            r.input_frames_max().max(chunk_frames * 2)
        });
        let max_out = resampler.as_ref().map_or(chunk_frames * 4, |r| {
            r.output_frames_max().max(chunk_frames * 2)
        });

        Ok(Self {
            src_rate: src_r,
            dst_rate: dst_r,
            channels: ch,
            base_ratio,
            current_drift_factor: 1.0,
            resampler,
            in_queue: Vec::with_capacity(max_in * ch * 4),
            in_scratch: vec![0.0; max_in * ch],
            out_scratch: vec![0.0; max_out * ch],
        })
    }

    pub fn src_rate(&self) -> u32 {
        self.src_rate
    }

    pub fn dst_rate(&self) -> u32 {
        self.dst_rate
    }

    /// Updates dynamic drift compensation factor (clamped to `0.995..=1.005`).
    pub fn set_drift_factor(&mut self, factor: f64) {
        let clamped = factor.clamp(0.995, 1.005);
        if (clamped - self.current_drift_factor).abs() < 1e-6 {
            return;
        }
        self.current_drift_factor = clamped;
        if let Some(resampler) = self.resampler.as_mut() {
            let _ = resampler.set_resample_ratio(self.base_ratio * clamped, true);
        }
    }

    /// Returns how many input frames are needed next (0 if enough are already staged).
    pub fn needed_input_frames(&self) -> usize {
        match &self.resampler {
            Some(r) => r
                .input_frames_next()
                .saturating_sub(self.in_queue.len() / self.channels),
            None => 0,
        }
    }

    /// Appends already channel-mapped `f32` frames at `src_rate` into internal staging storage.
    pub fn push_input(&mut self, samples: &[f32]) {
        if self.in_queue.len() + samples.len() > self.in_queue.capacity() {
            // Bounded staging: keep queue from growing unboundedly if caller over-feeds.
            let max_samples = self.in_queue.capacity();
            let excess = (self.in_queue.len() + samples.len()).saturating_sub(max_samples);
            let frame_aligned_drop = (excess / self.channels) * self.channels;
            if frame_aligned_drop > 0 && frame_aligned_drop <= self.in_queue.len() {
                self.in_queue.drain(..frame_aligned_drop);
            }
        }
        self.in_queue.extend_from_slice(samples);
    }

    pub fn queued_input_frames(&self) -> usize {
        self.in_queue.len() / self.channels
    }

    /// Processes as many chunks as possible into `dst_out`, returning produced frames.
    /// If `self.resampler` is `None` (exact 1:1 bypass), copies directly from `in_queue`.
    pub fn process_available(&mut self, dst_out: &mut Vec<f32>) -> Result<usize, AudioError> {
        let Some(resampler) = self.resampler.as_mut() else {
            let frames = self.in_queue.len() / self.channels;
            if frames > 0 {
                let sample_count = frames * self.channels;
                dst_out.extend_from_slice(&self.in_queue[..sample_count]);
                self.in_queue.drain(..sample_count);
            }
            return Ok(frames);
        };

        let mut total_produced = 0;
        loop {
            let needed_frames = resampler.input_frames_next();
            let available_frames = self.in_queue.len() / self.channels;
            if available_frames < needed_frames {
                break;
            }

            let needed_samples = needed_frames * self.channels;
            if self.in_scratch.len() < needed_samples {
                self.in_scratch.resize(needed_samples, 0.0);
            }
            self.in_scratch[..needed_samples].copy_from_slice(&self.in_queue[..needed_samples]);
            self.in_queue.drain(..needed_samples);

            let out_frames_expected = resampler.output_frames_next();
            let out_samples_expected = out_frames_expected * self.channels;
            if self.out_scratch.len() < out_samples_expected {
                self.out_scratch.resize(out_samples_expected, 0.0);
            }

            let in_adapter = InterleavedSlice::new(
                &self.in_scratch[..needed_samples],
                self.channels,
                needed_frames,
            )
            .map_err(|e| AudioError::FormatConversion(format!("Input adapter error: {e}")))?;
            let mut out_adapter = InterleavedSlice::new_mut(
                &mut self.out_scratch[..out_samples_expected],
                self.channels,
                out_frames_expected,
            )
            .map_err(|e| AudioError::FormatConversion(format!("Output adapter error: {e}")))?;

            let (_, produced_frames) = resampler
                .process_into_buffer(&in_adapter, &mut out_adapter, None)
                .map_err(|e| {
                    AudioError::FormatConversion(format!("Resample process error: {e}"))
                })?;

            let produced_samples = produced_frames * self.channels;
            dst_out.extend_from_slice(&self.out_scratch[..produced_samples]);
            total_produced += produced_frames;
        }

        Ok(total_produced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_mono_to_stereo_and_surround_to_stereo() {
        let mono = [0.4_f32, -0.6_f32];
        let mut stereo = [0.0_f32; 4];
        map_channels(&mono, 1, &mut stereo, 2);
        assert_eq!(stereo, [0.4, 0.4, -0.6, -0.6]);

        // 6-channel (5.1) frame: FL, FR, FC, LFE, SL, SR
        let surround = [0.2_f32, 0.3, 0.2, 0.9, 0.0, 0.0];
        let mut downmix = [0.0_f32; 2];
        map_channels(&surround, 6, &mut downmix, 2);
        assert!(downmix[0] > 0.3 && downmix[1] > 0.4);
    }

    #[test]
    fn resamples_44100_to_48000_preserving_reasonable_frame_ratio() {
        let mut resampler = StreamResampler::new(44100, 48000, 2, 256, true).unwrap();
        let input_frames = 4410;
        let input = vec![0.25_f32; input_frames * 2];
        resampler.push_input(&input);

        let mut output = Vec::new();
        let produced = resampler.process_available(&mut output).unwrap();
        // ~100ms at 48kHz should be around 4500..4900 frames (accounting for filter latency/chunking)
        assert!(produced > 4000 && produced <= 5000, "produced={produced}");
        assert_eq!(output.len(), produced * 2);
    }
}
