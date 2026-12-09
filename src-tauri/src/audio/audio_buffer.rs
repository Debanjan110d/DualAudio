use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

/// Lock-free, bounded, frame-aligned SPSC ring buffer metrics shared with coordinator/telemetry.
#[derive(Debug, Default)]
pub struct RingBufferStats {
    pub overruns: AtomicU64,
    pub underruns: AtomicU64,
    pub frames_pushed: AtomicU64,
    pub frames_popped: AtomicU64,
}

/// Producer half of a bounded frame-aligned `f32` audio ring buffer.
pub struct FrameRingProducer {
    prod: HeapProd<f32>,
    channels: usize,
    capacity_frames: usize,
    stats: Arc<RingBufferStats>,
}

/// Consumer half of a bounded frame-aligned `f32` audio ring buffer.
pub struct FrameRingConsumer {
    cons: HeapCons<f32>,
    channels: usize,
    capacity_frames: usize,
    stats: Arc<RingBufferStats>,
}

/// Creates a bounded lock-free SPSC ring buffer holding up to `capacity_frames` interleaved frames.
pub fn create_frame_ring_buffer(
    capacity_frames: usize,
    channels: usize,
) -> (FrameRingProducer, FrameRingConsumer, Arc<RingBufferStats>) {
    let ch = channels.max(1);
    let cap_frames = capacity_frames.max(64);
    let rb = HeapRb::<f32>::new(cap_frames * ch);
    let (prod, cons) = rb.split();
    let stats = Arc::new(RingBufferStats::default());

    (
        FrameRingProducer {
            prod,
            channels: ch,
            capacity_frames: cap_frames,
            stats: Arc::clone(&stats),
        },
        FrameRingConsumer {
            cons,
            channels: ch,
            capacity_frames: cap_frames,
            stats: Arc::clone(&stats),
        },
        stats,
    )
}

impl FrameRingProducer {
    /// Pushes interleaved frames without blocking or allocating.
    /// If buffer capacity is reached, excess frames are dropped cleanly on frame boundaries and overruns are counted.
    pub fn push_frames(&mut self, samples: &[f32]) -> usize {
        let total_frames = samples.len() / self.channels;
        if total_frames == 0 {
            return 0;
        }

        let vacant_frames = self.prod.vacant_len() / self.channels;
        let frames_to_write = total_frames.min(vacant_frames);

        if frames_to_write > 0 {
            let sample_count = frames_to_write * self.channels;
            let pushed_samples = self.prod.push_slice(&samples[..sample_count]);
            let pushed_frames = pushed_samples / self.channels;
            self.stats
                .frames_pushed
                .fetch_add(pushed_frames as u64, Ordering::Relaxed);
        }

        let dropped_frames = total_frames.saturating_sub(frames_to_write);
        if dropped_frames > 0 {
            self.stats
                .overruns
                .fetch_add(dropped_frames as u64, Ordering::Relaxed);
        }

        frames_to_write
    }

    pub fn fill_ratio(&self) -> f32 {
        let occupied = self.prod.occupied_len() / self.channels;
        (occupied as f32 / self.capacity_frames as f32).clamp(0.0, 1.0)
    }

    pub fn capacity_frames(&self) -> usize {
        self.capacity_frames
    }
}

impl FrameRingConsumer {
    /// Returns currently buffered whole frames.
    pub fn available_frames(&self) -> usize {
        self.cons.occupied_len() / self.channels
    }

    pub fn capacity_frames(&self) -> usize {
        self.capacity_frames
    }

    pub fn fill_ratio(&self) -> f32 {
        (self.available_frames() as f32 / self.capacity_frames as f32).clamp(0.0, 1.0)
    }

    /// Pops up to `out_samples.len() / channels` frames into `out_samples`.
    /// Returns the number of whole frames read from the ring buffer (does not zero-fill trailing underrun).
    pub fn pop_frames(&mut self, out_samples: &mut [f32]) -> usize {
        let requested_frames = out_samples.len() / self.channels;
        if requested_frames == 0 {
            return 0;
        }
        let avail_frames = self.available_frames();
        let to_read_frames = requested_frames.min(avail_frames);
        if to_read_frames == 0 {
            return 0;
        }
        let read_samples = self
            .cons
            .pop_slice(&mut out_samples[..to_read_frames * self.channels]);
        let read_frames = read_samples / self.channels;
        self.stats
            .frames_popped
            .fetch_add(read_frames as u64, Ordering::Relaxed);
        read_frames
    }

    /// Pops exactly `out_samples.len() / channels` frames, zero-filling any shortfall and recording underruns.
    pub fn pop_frames_or_zero(&mut self, out_samples: &mut [f32]) -> usize {
        let requested_frames = out_samples.len() / self.channels;
        if requested_frames == 0 {
            return 0;
        }
        let read_frames = self.pop_frames(out_samples);
        if read_frames < requested_frames {
            out_samples[read_frames * self.channels..requested_frames * self.channels].fill(0.0);
            self.stats
                .underruns
                .fetch_add((requested_frames - read_frames) as u64, Ordering::Relaxed);
        }
        read_frames
    }

    /// Drops up to `frames` oldest frames on frame boundaries.
    pub fn discard_frames(&mut self, frames: usize) -> usize {
        let avail = self.available_frames();
        let to_drop = frames.min(avail);
        let dropped_samples = self.cons.skip(to_drop * self.channels);
        dropped_samples / self.channels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushes_and_pops_frame_aligned_samples_without_corruption() {
        let (mut prod, mut cons, stats) = create_frame_ring_buffer(128, 2);
        let input = vec![0.1, -0.1, 0.2, -0.2, 0.3, -0.3];
        assert_eq!(prod.push_frames(&input), 3);
        assert_eq!(cons.available_frames(), 3);

        let mut out = vec![0.0; 8]; // 4 frames requested
        let read = cons.pop_frames_or_zero(&mut out);
        assert_eq!(read, 3);
        assert_eq!(out[..6], input[..]);
        assert_eq!(out[6..8], [0.0, 0.0]);
        assert_eq!(stats.underruns.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn bounds_capacity_and_counts_overruns() {
        let (mut prod, mut cons, stats) = create_frame_ring_buffer(64, 2);
        let input = vec![0.5_f32; 80 * 2];
        let pushed = prod.push_frames(&input);
        assert_eq!(pushed, 64);
        assert_eq!(stats.overruns.load(Ordering::Relaxed), 16);

        let dropped = cons.discard_frames(10);
        assert_eq!(dropped, 10);
        assert_eq!(cons.available_frames(), 54);
    }
}
