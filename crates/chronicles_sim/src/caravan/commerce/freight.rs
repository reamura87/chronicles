//! A quote for the two legs uses the same marginal prices as loading.
//! No road search, random draws, or changes to balances during appraisal.
use super::*;

// The biggest lot of each good on a stall, and as many kinds as a stall.
const fn capacities() -> Counts {
    let mut caps = [0; Ware::ALL.len()];
    let mut i = 0;
    while i < TABLES.len() {
        let mut j = 0;
        while j < TABLES[i].len() {
            let (w, n) = TABLES[i][j];
            if n > caps[w as usize] {
                caps[w as usize] = n;
            }
            j += 1;
        }
        i += 1;
    }
    caps
}
const MAX: Counts = capacities();

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Lot {
    famine: bool,
    profit: u64,
    wanted: u32,
    units: u32,
}

#[derive(Default)]
pub(super) struct Manifest {
    score: Lot,
    pub(super) load: Counts,
}

#[derive(Clone, Copy, Debug)]
pub struct Prospect {
    score: Lot,
    distance: u64,
}
impl Prospect {
    /// Compare revenue net of purchases per unit of road, with no invented
    /// freight rate. Food to an empty market has first call on a wagon.
    pub fn beats(self, other: Self) -> bool {
        let a = self.score;
        let b = other.score;
        let rate = |n: u64, d: u64| u128::from(n) * u128::from(d);
        (
            a.famine,
            rate(a.profit, other.distance),
            a.wanted,
            a.profit,
            std::cmp::Reverse(self.distance),
        ) > (
            b.famine,
            rate(b.profit, self.distance),
            b.wanted,
            b.profit,
            std::cmp::Reverse(other.distance),
        )
    }
}

impl Commerce {
    pub(super) fn manifest(
        &self,
        sim: &SimulationEngine,
        origin: &Depot,
        dest: &Depot,
        received: Counts,
    ) -> Manifest {
        let mut expected = dest.stock;
        // Receipts in transit affect this estimate only. They cannot be
        // bought or eaten, and selling a lot to the player frees that demand.
        for (id, c) in &self.cargo {
            if c.to == dest.at {
                for w in Ware::ALL {
                    let i = w as usize;
                    if c.loaded[i] > 0 {
                        expected[i] = expected[i].saturating_add(c.left(sim, id, w));
                    }
                }
            }
        }
        let mut lots = Ware::ALL.map(|w| {
            let i = w as usize;
            let here = origin.stock[i];
            let there = expected[i];
            let spare = here
                .saturating_sub(origin.need[i])
                .min(here.saturating_sub(received[i]));
            let wanted = dest.need[i].saturating_sub(there);
            let mut lot = Lot::default();
            // Once a shipment is covering this order, wait for its arrival
            // before speculating on another sale above the town's target.
            if there > dest.stock[i] && wanted == 0 {
                return (lot, w);
            }
            for n in 1..=MAX[i].min(spare) {
                let ask = origin.with_stock(w, here - (n - 1));
                let bid = dest.with_stock(w, there.saturating_add(n));
                if bid < ask || (bid == ask && n > wanted) {
                    break;
                }
                lot.profit += bid - ask;
                lot.units = n;
                lot.wanted = n.min(wanted);
                lot.famine = w == Ware::Food && there == 0;
            }
            (lot, w)
        });
        lots.sort_unstable_by(|a, b| b.cmp(a));
        let mut out = Manifest::default();
        for &(lot, w) in &lots[..TABLES[0].len()] {
            out.load[w as usize] = lot.units;
            out.score.famine |= lot.famine;
            out.score.profit += lot.profit;
            out.score.wanted += lot.wanted;
            out.score.units += lot.units;
        }
        out
    }

    pub fn prospect(
        &self,
        sim: &SimulationEngine,
        market: GroundPoint,
        distance: u64,
    ) -> Option<Prospect> {
        let home = self.depot(HOME)?;
        let away = self.depot(market)?;
        let a = self.manifest(sim, home, away, Counts::default()).score;
        let b = self.manifest(sim, away, home, Counts::default()).score;
        (a.units + b.units > 0).then_some(Prospect {
            score: Lot {
                famine: a.famine || b.famine,
                profit: a.profit + b.profit,
                wanted: a.wanted + b.wanted,
                units: a.units + b.units,
            },
            distance: distance.max(1),
        })
    }
}
