//! When a load is too much. The same everywhere, whether it is a number, a ring or a curve, on the bar or on the dashboard.

/// From here on it is high, and from there on there is nearly nothing left. In percent, or in °C for a temperature. A battery is the same
/// seen from the other end (`gear::LOW`, `gear::EMPTY`), and so is what is told about a limit (`usage::turn`).
pub const HIGH: f32 = 80.0;
pub const FULL: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strain {
    Calm,
    High,
    Full,
}

/// Of a load from 0 to 1. What counts is the number one reads, so 79.6% is 80%.
pub fn strain(v: f32) -> Strain {
    match (v * 100.0).round() {
        p if p >= FULL => Strain::Full,
        p if p >= HIGH => Strain::High,
        _ => Strain::Calm,
    }
}
/// Where in a curve, from 0 to 1, that begins which reads as this many percent.
pub fn reads_as(percent: f32) -> f32 {
    (percent - 0.5) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_and_its_curve_change_colour_together() {
        assert_eq!([0.0, 0.794, 0.796, 0.8, 0.894, 0.896, 1.0].map(strain), [Strain::Calm, Strain::Calm, Strain::High, Strain::High, Strain::High, Strain::Full, Strain::Full]);
        for (at, is) in [(HIGH, Strain::High), (FULL, Strain::Full)] {
            assert!(strain(reads_as(at) + 0.001) == is && strain(reads_as(at) - 0.001) != is);
        }
    }
    #[test]
    fn batteries_and_limits_agree() {
        assert_eq!((crate::gear::LOW as f32, crate::gear::EMPTY as f32), (100.0 - HIGH, 100.0 - FULL));
        assert_eq!(crate::usage::turn(FULL - 1.0, FULL), Some(crate::usage::Turn::NearlyOut));
    }
}
