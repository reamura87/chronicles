
use std::collections::VecDeque;

use chronicles_time::{
    DeterministicRng,
    GameDate,
    SimulationClock,
};

use crate::{
    command::SimulationCommand,
    event::WorldEvent,
};

#[derive(Debug, Clone)]
pub struct SimulationEngine {
    date: GameDate,
    clock: SimulationClock,
    rng: DeterministicRng,
    events: VecDeque<WorldEvent>,
}

impl SimulationEngine {
    pub fn new(
        start_date: GameDate,
        seed: u64,
        ticks_per_day: u32,
    ) -> Self {
        Self {
            date: start_date,
            clock: SimulationClock::new(ticks_per_day),
            rng: DeterministicRng::new(seed),
            events: VecDeque::new(),
        }
    }

    pub fn date(&self) -> GameDate {
        self.date
    }

    pub fn tick(&self) -> u64 {
        self.clock.tick()
    }

    pub fn is_paused(&self) -> bool {
        self.clock.paused()
    }

    pub fn rng(&mut self) -> &mut DeterministicRng {
        &mut self.rng
    }

    pub fn execute(&mut self, command: SimulationCommand) {
        match command {
            SimulationCommand::Pause => {
                if !self.clock.paused() {
                    self.clock.set_paused(true);
                    self.events.push_back(
                        WorldEvent::SimulationPaused
                    );
                }
            }

            SimulationCommand::Resume => {
                if self.clock.paused() {
                    self.clock.set_paused(false);
                    self.events.push_back(
                        WorldEvent::SimulationResumed
                    );
                }
            }
        }
    }

    pub fn advance(&mut self) -> bool {
        let day_completed = self.clock.advance();

        if self.clock.tick() == 0 {
            return false;
        }

        // Clock tidak berubah ketika paused.
        // Jika paused, jangan menghasilkan event baru.
        if self.clock.paused() {
            return false;
        }

        self.events.push_back(
            WorldEvent::TickAdvanced {
                tick: self.clock.tick(),
            }
        );

        if day_completed {
            self.date.next_day();

            self.events.push_back(
                WorldEvent::DayAdvanced {
                    date: self.date,
                }
            );
        }

        true
    }

    pub fn drain_events(&mut self) -> Vec<WorldEvent> {
        self.events.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_engine() -> SimulationEngine {
        SimulationEngine::new(
            GameDate::new(2026, 1, 1).unwrap(),
            12345,
            4,
        )
    }

    #[test]
    fn engine_advances_ticks() {
        let mut engine = create_engine();

        assert!(engine.advance());
        assert_eq!(engine.tick(), 1);
    }

    #[test]
    fn engine_advances_day_after_required_ticks() {
        let mut engine = create_engine();

        for _ in 0..4 {
            engine.advance();
        }

        assert_eq!(
            engine.date(),
            GameDate::new(2026, 1, 2).unwrap()
        );
    }

    #[test]
    fn pause_stops_simulation() {
        let mut engine = create_engine();

        engine.execute(SimulationCommand::Pause);

        assert!(!engine.advance());
        assert_eq!(engine.tick(), 0);
    }

    #[test]
    fn resume_continues_simulation() {
        let mut engine = create_engine();

        engine.execute(SimulationCommand::Pause);
        engine.execute(SimulationCommand::Resume);

        assert!(engine.advance());
        assert_eq!(engine.tick(), 1);
    }

    #[test]
    fn completed_day_generates_event() {
        let mut engine = create_engine();

        for _ in 0..4 {
            engine.advance();
        }

        let events = engine.drain_events();

        assert!(events.iter().any(|event| {
            matches!(
                event,
                WorldEvent::DayAdvanced { date }
                if *date == GameDate::new(2026, 1, 2).unwrap()
            )
        }));
    }

    #[test]
    fn same_seed_produces_same_random_values() {
        let mut first = create_engine();
        let mut second = create_engine();

        for _ in 0..100 {
            assert_eq!(
                first.rng().next_u64(),
                second.rng().next_u64()
            );
        }
    }
}
