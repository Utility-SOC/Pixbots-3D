//! Frame/tick timing, the CPU canary and the ROOM_SUMMARY report. Timing always uses wall-clock `Instant`
//! (never a delta supplied by the windowing layer). Collections are pre-reserved so steady state does not allocate.

use std::time::Instant;

/// Reference time (ms) for the canary loop: median on this laptop idle and cool, 2026-11-19 (G used 4.0 for GDScript). Recalibrate on a cool idle machine
/// with `pixbots --calibrate` and update this constant (see docs/archive/RESEARCH.md, perf loop item 3).
pub const CAL_REF_MS: f32 = 0.30;
const CAL_ITERS: u32 = 60_000;
pub const HITCH_MS: f32 = 50.0;

/// Fixed CPU workload; its duration drifts with thermal throttling and machine noise, so `norm_fps` divides that out.
pub fn canary_ms() -> f32 {
    let t = Instant::now();
    let mut x = 1.0f32;
    for i in 0..CAL_ITERS {
        x = (x + i as f32).sqrt();
    }
    std::hint::black_box(x);
    t.elapsed().as_secs_f32() * 1000.0
}

pub struct FrameStats {
    pub frame_ms: Vec<f32>,
    pub tick_ms: Vec<f32>,
    pub canary: Vec<f32>,
    pub hitches: u32,
    pub ticks: u64,
    last_canary: Instant,
    warmup_frames: usize,
}

impl FrameStats {
    pub fn new(warmup_frames: usize) -> Self {
        Self {
            frame_ms: Vec::with_capacity(1 << 16),
            tick_ms: Vec::with_capacity(1 << 16),
            canary: Vec::with_capacity(1024),
            hitches: 0,
            ticks: 0,
            last_canary: Instant::now(),
            warmup_frames,
        }
    }

    pub fn push_frame(&mut self, ms: f32) {
        self.frame_ms.push(ms);
        if self.frame_ms.len() > self.warmup_frames && ms > HITCH_MS {
            self.hitches += 1;
        }
    }

    pub fn push_tick(&mut self, ms: f32) {
        self.tick_ms.push(ms);
        self.ticks += 1;
    }

    /// Run the canary about once per second.
    pub fn maybe_canary(&mut self) {
        if self.last_canary.elapsed().as_secs_f32() >= 1.0 {
            self.canary.push(canary_ms());
            self.last_canary = Instant::now();
        }
    }

    fn steady(&self) -> &[f32] {
        let w = self.warmup_frames.min(self.frame_ms.len());
        &self.frame_ms[w..]
    }

    pub fn summary_json(&self, renderer: &str, seconds: f32) -> String {
        let f = self.steady();
        let n = f.len().max(1);
        let mean_ms = f.iter().sum::<f32>() / n as f32;
        let avg_fps = if mean_ms > 0.0 { 1000.0 / mean_ms } else { 0.0 };
        let mut sorted = f.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let pct = |p: f32| -> f32 {
            if sorted.is_empty() {
                0.0
            } else {
                sorted[(((sorted.len() - 1) as f32) * p) as usize]
            }
        };
        let worst = sorted.last().copied().unwrap_or(0.0);
        let cal_mean = if self.canary.is_empty() { CAL_REF_MS } else { self.canary.iter().sum::<f32>() / self.canary.len() as f32 };
        let norm_fps = avg_fps * cal_mean / CAL_REF_MS;
        let tick_mean = if self.tick_ms.is_empty() { 0.0 } else { self.tick_ms.iter().sum::<f32>() / self.tick_ms.len() as f32 };
        let tick_max = self.tick_ms.iter().cloned().fold(0.0f32, f32::max);
        format!(
            "{{\"renderer\":\"{}\",\"seconds\":{:.1},\"frames\":{},\"avg_fps\":{:.1},\"norm_fps\":{:.1},\"p50_ms\":{:.2},\"p95_ms\":{:.2},\"worst_ms\":{:.2},\"hitches_over_{}ms\":{},\"ticks\":{},\"tick_mean_ms\":{:.4},\"tick_max_ms\":{:.4},\"canary_mean_ms\":{:.2}}}",
            renderer.replace('"', "'"),
            seconds,
            f.len(),
            avg_fps,
            norm_fps,
            pct(0.5),
            pct(0.95),
            worst,
            HITCH_MS as u32,
            self.hitches,
            self.ticks,
            tick_mean,
            tick_max,
            cal_mean
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_has_expected_fields_and_percentiles() {
        let mut s = FrameStats::new(2);
        for ms in [100.0, 100.0, 10.0, 10.0, 10.0, 10.0, 60.0] {
            s.push_frame(ms);
        }
        let j = s.summary_json("test", 1.0);
        assert!(j.contains("\"frames\":5"), "{}", j);
        assert!(j.contains("\"worst_ms\":60.00"), "{}", j);
        assert!(j.contains("\"hitches_over_50ms\":1"), "{}", j);
    }

    #[test]
    fn canary_runs_in_sensible_time() {
        let ms = canary_ms();
        assert!(ms > 0.0 && ms < 500.0, "{}", ms);
    }
}
