use crate::DeterministicRng;

/// A constant per-day probability that a particular event occurs.
/// This is a sampling primitive; game balance rates must be supplied by data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DailyHazard {
    probability: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HazardRateError {
    NotFinite,
    OutOfRange,
}

impl DailyHazard {
    /// Creates a daily hazard probability in the inclusive range [0, 1].
    pub fn new(probability: f64) -> Result<Self, HazardRateError> {
        if !probability.is_finite() {
            return Err(HazardRateError::NotFinite);
        }
        if !(0.0..=1.0).contains(&probability) {
            return Err(HazardRateError::OutOfRange);
        }
        Ok(Self { probability })
    }

    pub fn probability(self) -> f64 {
        self.probability
    }

    /// Samples days until the first occurrence using a geometric waiting time.
    /// Zero hazard returns None; a certain daily hazard returns one day.
    pub fn sample_wait_days(self, rng: &mut DeterministicRng) -> Option<u64> {
        match self.probability {
            0.0 => None,
            1.0 => Some(1),
            probability => {
                let sample = rng.next_f64();
                let wait = ((1.0 - sample).ln() / (1.0 - probability).ln()).ceil();
                Some((wait as u64).max(1))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_probabilities() {
        assert_eq!(DailyHazard::new(f64::NAN), Err(HazardRateError::NotFinite));
        assert_eq!(
            DailyHazard::new(f64::INFINITY),
            Err(HazardRateError::NotFinite)
        );
        assert_eq!(DailyHazard::new(-0.01), Err(HazardRateError::OutOfRange));
        assert_eq!(DailyHazard::new(1.01), Err(HazardRateError::OutOfRange));
    }

    #[test]
    fn zero_hazard_never_schedules_an_event() {
        let hazard = DailyHazard::new(0.0).unwrap();
        let mut rng = DeterministicRng::new(7);
        assert_eq!(hazard.sample_wait_days(&mut rng), None);
    }

    #[test]
    fn certain_hazard_schedules_for_the_next_day() {
        let hazard = DailyHazard::new(1.0).unwrap();
        let mut rng = DeterministicRng::new(7);
        assert_eq!(hazard.sample_wait_days(&mut rng), Some(1));
    }

    #[test]
    fn same_seed_and_key_produce_same_waiting_times() {
        let hazard = DailyHazard::new(0.025).unwrap();
        let mut first = DeterministicRng::from_key(123, b"birth:person-7");
        let mut second = DeterministicRng::from_key(123, b"birth:person-7");
        for _ in 0..100 {
            assert_eq!(
                hazard.sample_wait_days(&mut first),
                hazard.sample_wait_days(&mut second)
            );
        }
    }

    #[test]
    fn sampled_waiting_time_is_positive() {
        let hazard = DailyHazard::new(0.1).unwrap();
        let mut rng = DeterministicRng::new(123);
        for _ in 0..1000 {
            assert!(hazard.sample_wait_days(&mut rng).unwrap() >= 1);
        }
    }
}
