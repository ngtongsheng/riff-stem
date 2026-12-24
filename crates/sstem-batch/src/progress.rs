//! Throttling and ETA for `progress` events (D6). The caller supplies the clock.

use std::time::Duration;

/// Smallest rise in the fraction worth an event.
const STEP: f64 = 0.01;

#[derive(Debug, PartialEq)]
pub struct Update {
    pub fraction: f64,
    pub eta_seconds: Option<f64>,
}

/// One input's progress; emitted fractions only rise.
#[derive(Debug, Default)]
pub struct Throttle {
    emitted: f64,
}

impl Throttle {
    /// The event to emit for `fraction` done after `elapsed`, if it is due.
    pub fn update(&mut self, fraction: f64, elapsed: Duration) -> Option<Update> {
        let fraction = fraction.min(1.0);
        let finished = fraction >= 1.0 && self.emitted < 1.0;
        // The tolerance keeps a rise of exactly STEP from being lost to float rounding.
        if !finished && fraction - self.emitted < STEP - 1e-9 {
            return None;
        }
        self.emitted = fraction;
        Some(Update {
            fraction,
            eta_seconds: Some(elapsed.as_secs_f64() * (1.0 - fraction) / fraction),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(throttle: &mut Throttle, fraction: f64, seconds: u64) -> Option<Update> {
        throttle.update(fraction, Duration::from_secs(seconds))
    }

    #[test]
    fn rises_under_a_percent_are_held_back() {
        let mut t = Throttle::default();
        assert!(at(&mut t, 0.0, 0).is_none());
        assert!(at(&mut t, 0.009, 1).is_none());
        assert!(at(&mut t, 0.01, 2).is_some());
        assert!(at(&mut t, 0.015, 3).is_none());
        assert!(at(&mut t, 0.02, 4).is_some());
    }

    #[test]
    fn completion_is_always_emitted_once() {
        let mut t = Throttle::default();
        assert!(at(&mut t, 0.995, 1).is_some());
        assert_eq!(at(&mut t, 1.0, 2).unwrap().fraction, 1.0);
        assert!(at(&mut t, 1.0, 3).is_none());
    }

    #[test]
    fn a_falling_fraction_is_not_emitted() {
        let mut t = Throttle::default();
        assert!(at(&mut t, 0.5, 1).is_some());
        assert!(at(&mut t, 0.2, 2).is_none());
    }

    #[test]
    fn eta_extrapolates_from_elapsed_time() {
        let mut t = Throttle::default();
        assert_eq!(at(&mut t, 0.25, 10).unwrap().eta_seconds, Some(30.0));
        assert_eq!(at(&mut t, 1.0, 40).unwrap().eta_seconds, Some(0.0));
    }
}
