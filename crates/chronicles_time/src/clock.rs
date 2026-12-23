#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SimulationClock {
    tick: u64,
    ticks_per_day: u32,
    tick_in_day: u32,
    paused: bool,
}

impl SimulationClock {
    pub fn new(ticks_per_day: u32) -> Self {
        assert!(ticks_per_day > 0);

        Self {
            tick: 0,
            ticks_per_day,
            tick_in_day: 0,
            paused: false,
        }
    }

    pub fn ticks_per_day(&self) -> u32 {
        self.ticks_per_day
    }

    /// Preserve the calendar and fraction of a day when migrating a scenario.
    pub fn rescale(&mut self, period: u32) -> Option<()> {
        if period == 0 || !self.is_consistent() { return None; }
        let tick = u128::from(self.tick) * u128::from(period) / u128::from(self.ticks_per_day);
        if tick >= u128::from(u64::MAX) { return None; }
        self.tick = tick as u64;
        self.tick_in_day = (self.tick % u64::from(period)) as u32;
        self.ticks_per_day = period;
        Some(())
    }

    pub fn is_consistent(&self) -> bool {
        self.ticks_per_day > 0 && self.tick != u64::MAX
            && self.tick % u64::from(self.ticks_per_day) == u64::from(self.tick_in_day)
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn tick_in_day(&self) -> u32 {
        self.tick_in_day
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn advance(&mut self) -> bool {
        if self.paused {
            return false;
        }

        self.tick += 1;
        self.tick_in_day += 1;

        if self.tick_in_day >= self.ticks_per_day {
            self.tick_in_day = 0;
            return true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_advances_after_required_ticks() {
        let mut clock = SimulationClock::new(4);

        assert!(!clock.advance());
        assert!(!clock.advance());
        assert!(!clock.advance());
        assert!(clock.advance());

        assert_eq!(clock.tick(), 4);
        assert_eq!(clock.tick_in_day(), 0);
    }

    #[test]
    fn paused_clock_does_not_advance() {
        let mut clock = SimulationClock::new(4);

        clock.set_paused(true);

        assert!(!clock.advance());
        assert_eq!(clock.tick(), 0);
    }
}
