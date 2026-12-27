//! Exact timeline time. One second is 705,600,000 ticks ("flicks"), which divides evenly by
//! every frame rate the editor offers, including the NTSC 1001 rates, and by 48 kHz / 44.1 kHz
//! samples. Positions are integers, so repeated edits never drift.
use serde::{Deserialize, Serialize};

pub type Ticks = i64;
pub const TPS: Ticks = 705_600_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fps {
    pub num: u32,
    pub den: u32,
}

impl Fps {
    pub fn new(num: u32, den: u32) -> Self {
        Fps { num: num.max(1), den: den.max(1) }
    }
    pub fn as_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
    /// Start tick of a frame (rounded to nearest for rates that do not divide exactly).
    pub fn frame_to_ticks(self, frame: i64) -> Ticks {
        let n = frame as i128 * TPS as i128 * self.den as i128;
        let d = self.num as i128;
        ((n + d / 2).div_euclid(d)) as i64
    }
    /// Index of the frame being displayed at `t`.
    pub fn ticks_to_frame(self, t: Ticks) -> i64 {
        // +1 half-tick guard so frame_to_ticks -> ticks_to_frame round-trips for inexact rates.
        let n = (t as i128 * 2 + 1) * self.num as i128;
        let d = TPS as i128 * self.den as i128 * 2;
        n.div_euclid(d) as i64
    }
    pub fn snap(self, t: Ticks) -> Ticks {
        let half = self.frame_to_ticks(1) / 2;
        self.frame_to_ticks(self.ticks_to_frame(t + half))
    }
    pub fn frame_len(self) -> Ticks {
        self.frame_to_ticks(1)
    }
}

pub fn secs(t: Ticks) -> f64 {
    t as f64 / TPS as f64
}
pub fn from_secs(s: f64) -> Ticks {
    (s * TPS as f64).round() as Ticks
}
/// Exact sample index for a time (floor).
pub fn to_samples(t: Ticks, rate: u32) -> i64 {
    (t as i128 * rate as i128).div_euclid(TPS as i128) as i64
}
pub fn from_samples(n: i64, rate: u32) -> Ticks {
    (n as i128 * TPS as i128 / rate as i128) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_for_all_supported_rates() {
        for (n, d) in [(24, 1), (25, 1), (30, 1), (50, 1), (60, 1), (120, 1), (24000, 1001), (30000, 1001), (60000, 1001)] {
            assert_eq!(TPS as i128 * d as i128 % n as i128, 0, "{n}/{d}");
        }
    }
    #[test]
    fn frame_round_trip_never_drifts() {
        for f in [Fps::new(24, 1), Fps::new(30000, 1001), Fps::new(60, 1), Fps::new(13, 7), Fps::new(144, 1)] {
            let len = f.frame_len();
            for i in (0..2_000_000).step_by(997) {
                let t = f.frame_to_ticks(i);
                assert_eq!(f.ticks_to_frame(t), i);
                assert_eq!(f.ticks_to_frame(t + len / 2), i);
                assert_eq!(f.snap(t + len / 3), t);
            }
        }
    }
}
