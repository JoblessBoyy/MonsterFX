//! Keyframes and easing.
use crate::time::Ticks;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    #[default]
    Linear,
    Hold,
    EaseIn,
    EaseOut,
    EaseInOut,
    Back,
    Bounce,
    Elastic,
    Bezier(f64, f64, f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    /// Relative to the clip start.
    pub t: Ticks,
    pub v: f64,
    /// Shape of the segment that starts at this key.
    #[serde(default)]
    pub ease: Ease,
}

impl Ease {
    pub fn apply(self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Ease::Linear => x,
            Ease::Hold => 0.0,
            Ease::EaseIn => x * x * x,
            Ease::EaseOut => 1.0 - (1.0 - x).powi(3),
            Ease::EaseInOut => {
                if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 }
            }
            Ease::Back => {
                let c = 1.70158;
                1.0 + (c + 1.0) * (x - 1.0).powi(3) + c * (x - 1.0).powi(2)
            }
            Ease::Bounce => {
                let (n, d) = (7.5625, 2.75);
                if x < 1.0 / d {
                    n * x * x
                } else if x < 2.0 / d {
                    n * (x - 1.5 / d).powi(2) + 0.75
                } else if x < 2.5 / d {
                    n * (x - 2.25 / d).powi(2) + 0.9375
                } else {
                    n * (x - 2.625 / d).powi(2) + 0.984375
                }
            }
            Ease::Elastic => {
                if x == 0.0 || x == 1.0 {
                    x
                } else {
                    2f64.powf(-10.0 * x) * ((x * 10.0 - 0.75) * std::f64::consts::TAU / 3.0).sin() + 1.0
                }
            }
            Ease::Bezier(x1, y1, x2, y2) => {
                let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
                let b = |a: f64, b: f64, s: f64| 3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s * s * (1.0 - s) + s * s * s;
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..40 {
                    let m = (lo + hi) / 2.0;
                    if b(x1, x2, m) < x { lo = m } else { hi = m }
                }
                b(y1, y2, (lo + hi) / 2.0)
            }
        }
    }
}

/// Keys must be sorted by time. Holds the end values outside the keyed range.
pub fn eval_keys(k: &[Key], t: Ticks) -> f64 {
    let i = k.partition_point(|x| x.t <= t);
    if i == 0 {
        return k.first().map_or(0.0, |x| x.v);
    }
    let a = k[i - 1];
    let Some(b) = k.get(i) else { return a.v };
    let x = (t - a.t) as f64 / (b.t - a.t).max(1) as f64;
    a.v + (b.v - a.v) * a.ease.apply(x)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolation() {
        let k = [Key { t: 0, v: 0.0, ease: Ease::Linear }, Key { t: 100, v: 10.0, ease: Ease::Hold }, Key { t: 200, v: 20.0, ease: Ease::Linear }];
        assert_eq!(eval_keys(&k, -5), 0.0);
        assert_eq!(eval_keys(&k, 50), 5.0);
        assert_eq!(eval_keys(&k, 199), 10.0);
        assert_eq!(eval_keys(&k, 200), 20.0);
        assert_eq!(eval_keys(&k, 999), 20.0);
    }
    #[test]
    fn eases_hit_endpoints() {
        for e in [Ease::Linear, Ease::EaseIn, Ease::EaseOut, Ease::EaseInOut, Ease::Back, Ease::Bounce, Ease::Elastic, Ease::Bezier(0.42, 0.0, 0.58, 1.0)] {
            assert!(e.apply(0.0).abs() < 1e-6, "{e:?}");
            assert!((e.apply(1.0) - 1.0).abs() < 1e-6, "{e:?}");
        }
        assert!((Ease::Bezier(0.42, 0.0, 0.58, 1.0).apply(0.5) - 0.5).abs() < 1e-6);
    }
}
