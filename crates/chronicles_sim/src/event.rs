
use chronicles_time::GameDate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldEvent {
    SimulationPaused,
    SimulationResumed,

    TickAdvanced {
        tick: u64,
    },

    DayAdvanced {
        date: GameDate,
    },
}
