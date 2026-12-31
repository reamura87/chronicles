//! The store at a town and the goods consigned to a travelling merchant.
//! Only departures, arrivals and actual trades write to this ledger.
use super::{Log, Progress};
use crate::{SimulationCommand, SimulationEngine};
use chronicles_core::{
    GroundPoint, ResourceAction, ResourceOrder, TRADE_REACH, harvest::stall::Ware,
};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const HOME: GroundPoint = GroundPoint { x: 0, z: 0 };
/// The same lots the stalls display each morning. One cart takes a table's worth.
pub const TABLES: [[(Ware, u32); 3]; 4] = [
    [(Ware::Food, 6), (Ware::Fibre, 4), (Ware::Clay, 4)],
    [(Ware::Wood, 9), (Ware::Axe, 1), (Ware::Sword, 1)],
    [(Ware::Food, 4), (Ware::Wood, 6), (Ware::Clay, 6)],
    [(Ware::Pick, 1), (Ware::Stone, 6), (Ware::Fibre, 6)],
];

type Counts = [u32; Ware::ALL.len()];

const fn basket() -> Counts {
    let mut lots = [0; Ware::ALL.len()];
    let mut i = 0;
    while i < TABLES.len() {
        let mut j = 0;
        while j < TABLES[i].len() {
            let (w, n) = TABLES[i][j];
            lots[w as usize] += n;
            j += 1;
        }
        i += 1;
    }
    lots
}
const LOT: Counts = basket();

mod freight;
mod industry;
pub use freight::Prospect;
pub use industry::Activity;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Depot {
    at: GroundPoint,
    usual: Counts,
    need: Counts,
    stock: Counts,
    day: u64,
    #[serde(default)]
    partial_meal: f64,
    // Reproducible from world seed, era and the atlas. Never save the cache.
    #[serde(skip)]
    district: Option<Activity>,
}

impl Depot {
    /// Each rank supports another market basket. Local industries provide
    /// extra lots, while goods needed for local work command a premium.
    pub fn new(at: GroundPoint, rank: u8, outputs: &[Ware], inputs: &[Ware]) -> Self {
        let mut usual = LOT.map(|n| n * (1 + u32::from(rank)));
        let mut need = usual;
        for &w in outputs {
            usual[w as usize] += LOT[w as usize];
        }
        for &w in inputs {
            need[w as usize] += LOT[w as usize];
        }
        Self {
            at,
            usual,
            need,
            stock: usual,
            day: 0,
            partial_meal: 0.,
            district: None,
        }
    }

    pub fn location(&self) -> GroundPoint {
        self.at
    }

    /// Elapsed time alone never replaces a missing shipment.
    pub fn available(&self, w: Ware, _today: u64) -> u32 {
        self.stock[w as usize]
    }

    pub fn scarce(&self, w: Ware) -> bool {
        self.stock[w as usize] < self.need[w as usize]
    }

    pub fn price(&self, w: Ware, today: u64) -> u64 {
        self.with_stock(w, self.available(w, today))
    }

    /// Price the incoming unit after it reaches the market, so buying the
    /// last unit and immediately selling it back cannot mint a profit.
    pub fn bid(&self, w: Ware, today: u64, incoming: u32) -> u64 {
        self.with_stock(w, self.available(w, today).saturating_add(incoming))
    }

    /// A normal stall lot keeps the last unit finite. All prices are whole coins.
    fn with_stock(&self, w: Ware, quantity: u32) -> u64 {
        let i = w as usize;
        let lot = u64::from(LOT[i]);
        let value = w.price() * (u64::from(self.need[i]) + lot);
        value.div_ceil(u64::from(quantity) + lot).max(1)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cargo {
    from: GroundPoint,
    to: GroundPoint,
    gate: GroundPoint,
    // Personal possessions never become wares. A meal eaten on the road
    // cannot be sold a second time or be credited at the receiving gate.
    reserved: Counts,
    loaded: Counts,
}

impl Cargo {
    fn left(&self, sim: &SimulationEngine, id: &CharacterId, w: Ware) -> u32 {
        let i = w as usize;
        sim.world()
            .wares(id, w)
            .saturating_sub(self.reserved[i])
            .min(self.loaded[i])
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commerce {
    // Only towns on this settlement's circuits are materialised.
    depots: Vec<Depot>,
    cargo: BTreeMap<CharacterId, Cargo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub side: Side,
    pub ware: Ware,
    pub quantity: u32,
    pub price: u64,
    from: GroundPoint,
    to: GroundPoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unavailable,
    Changed,
    PoorBuyer,
    PoorTrader,
}

fn order(sim: &mut SimulationEngine, action: ResourceAction) -> bool {
    let Ok(sequence) = sim.world().resources.next_sequence() else {
        return false;
    };
    sim.execute(SimulationCommand::ResourceOrder(ResourceOrder {
        sequence,
        action,
    }))
    .is_ok()
}

pub fn day(sim: &SimulationEngine) -> u64 {
    sim.tick() / u64::from(sim.ticks_per_day().max(1))
}

impl Commerce {
    pub fn is_empty(&self) -> bool {
        self.depots.is_empty() && self.cargo.is_empty()
    }
    pub fn depot(&self, at: GroundPoint) -> Option<&Depot> {
        self.depots.iter().find(|d| d.at == at)
    }
    pub fn register(&mut self, depot: Depot) {
        if self.depot(depot.at).is_none() {
            self.depots.push(depot);
        }
    }
    pub fn route(&self, id: &CharacterId) -> Option<[GroundPoint; 2]> {
        self.cargo.get(id).map(|c| [c.from, c.to])
    }

    pub fn valid(
        &self,
        logs: &BTreeMap<CharacterId, Log>,
        sim: &SimulationEngine,
        known: impl Fn(GroundPoint) -> bool,
    ) -> bool {
        self.depots.iter().enumerate().all(|(i, d)| {
            d.day <= day(sim)
                && (0.0..1.0).contains(&d.partial_meal)
                && (d.at == HOME || known(d.at))
                && !self.depots[..i].iter().any(|p| p.at == d.at)
                && d.usual.iter().zip(d.need).all(|(&n, m)| n > 0 && m > 0)
        }) && self.cargo.iter().all(|(id, c)| {
            let Some(j) = logs.get(id).and_then(Log::current) else {
                return false;
            };
            let p = j.passage();
            let (from, to, gate) = if j.returning() {
                (p.market, HOME, p.road.first())
            } else {
                (HOME, p.market, p.road.last())
            };
            c.from == from
                && c.to == to
                && Some(&c.gate) == gate
                && self.depot(from).is_some()
                && self.depot(to).is_some()
                && c.loaded.iter().zip(LOT).all(|(&n, max)| n <= max)
        })
    }

    /// Reserve an entire lot only after a successful transfer into the carrier's bag.
    pub fn load(&mut self, sim: &mut SimulationEngine, id: &CharacterId, log: &Log) {
        self.load_from(sim, id, log, [0; Ware::ALL.len()]);
    }

    // Goods just delivered belong to this market, even when the return
    // consignment includes the same kind of goods.
    fn load_from(
        &mut self,
        sim: &mut SimulationEngine,
        id: &CharacterId,
        log: &Log,
        received: Counts,
    ) {
        let Some(j) = log.current() else { return };
        let p = j.passage();
        let (from, to, here, gate) = if j.returning() {
            (p.market, HOME, p.road.last(), p.road.first())
        } else {
            (HOME, p.market, p.road.first(), p.road.last())
        };
        if self.cargo.contains_key(id)
            || log.owner.as_ref() != Some(id)
            || sim.is_paused()
            || Some(&j.position()) != here
            || sim
                .world()
                .spatial_state(id)
                .is_none_or(|s| s.position() != j.position())
        {
            return;
        }
        let Some(&gate) = gate else { return };
        let (Some(origin), Some(destination)) = (self.depot(from), self.depot(to)) else {
            return;
        };
        let manifest = self.manifest(sim, origin, destination, received);
        let mut cargo = Cargo {
            from,
            to,
            gate,
            reserved: Ware::ALL.map(|w| sim.world().wares(id, w)),
            loaded: [0; Ware::ALL.len()],
        };
        let depot = self.depots.iter_mut().find(|d| d.at == from).unwrap();
        for ware in Ware::ALL {
            let stock = &mut depot.stock[ware as usize];
            let quantity = manifest.load[ware as usize];
            if quantity > 0
                && order(
                    sim,
                    ResourceAction::Supply {
                        character: id.clone(),
                        ware,
                        quantity,
                    },
                )
            {
                *stock -= quantity;
                cargo.loaded[ware as usize] = quantity;
            }
        }
        self.cargo.insert(id.clone(), cargo);
    }

    pub fn arrived(
        &mut self,
        sim: &mut SimulationEngine,
        id: &CharacterId,
        log: &Log,
        progress: Progress,
    ) {
        if log.owner.as_ref() != Some(id) || sim.is_paused() {
            return;
        }
        match progress {
            Progress::Interrupted if log.current().is_none() => {
                // The physical goods stay with the displaced merchant or body.
                self.cargo.remove(id);
                return;
            }
            Progress::Market if log.current().is_some_and(|j| j.returning()) => {}
            Progress::Home if log.current().is_none() => {}
            _ => return,
        }
        // A repeated arrival must never unload the consignment for the
        // opposite leg. Confirm the receiving gate before touching the manifest.
        if let Some(c) = self.cargo.get(id)
            && ((c.to == HOME) != (progress == Progress::Home)
                || sim
                    .world()
                    .spatial_state(id)
                    .is_none_or(|s| s.position() != c.gate)
                || !sim.world().character_life(id).is_ok_and(|l| l.is_alive()))
        {
            return;
        }
        let mut received = [0; Ware::ALL.len()];
        if let Some(c) = self.cargo.remove(id)
            && let Some(depot) = self.depots.iter_mut().find(|d| d.at == c.to)
        {
            for ware in Ware::ALL {
                let quantity = c.left(sim, id, ware);
                if quantity == 0 {
                    continue;
                }
                let stock = &mut depot.stock[ware as usize];
                if let Some(more) = stock.checked_add(quantity)
                    && order(
                        sim,
                        ResourceAction::Deliver {
                            character: id.clone(),
                            ware,
                            quantity,
                            gate: c.gate,
                        },
                    )
                {
                    *stock = more;
                    received[ware as usize] = quantity;
                }
            }
        }
        if progress == Progress::Market {
            self.load_from(sim, id, log, received);
        }
    }

    /// A traveller pays from the household purse, not the merchant's
    /// ledger. Recheck both stock and price after the walk.
    pub fn eat_at_gate(
        &mut self,
        sim: &mut SimulationEngine,
        id: &CharacterId,
        log: &Log,
        wallet: &mut i64,
    ) -> bool {
        let Some(j) = log.current() else { return false };
        if sim.is_paused()
            || log.owner.as_ref() != Some(id)
            || !j.returning()
            || j.passage().road.last() != Some(&j.position())
            || sim
                .world()
                .spatial_state(id)
                .is_none_or(|s| s.position() != j.position())
            || !sim.world().character_life(id).is_ok_and(|l| l.is_alive())
            || !sim.world().biological_needs(id).is_ok_and(|n| n.food < 100)
        {
            return false;
        }
        let Some(d) = self.depots.iter_mut().find(|d| d.at == j.passage().market) else {
            return false;
        };
        let price = d.price(Ware::Food, day(sim)) as i64;
        if *wallet < price
            || d.stock[Ware::Food as usize] == 0
            || sim
                .execute(SimulationCommand::SetBiologicalNeedLevel {
                    character: id.clone(),
                    kind: chronicles_core::BiologicalNeedKind::Food,
                    level: 100,
                })
                .is_err()
        {
            return false;
        }
        *wallet -= price;
        d.stock[Ware::Food as usize] -= 1;
        true
    }

    pub fn quote(
        &self,
        sim: &SimulationEngine,
        buyer: &CharacterId,
        id: &CharacterId,
        side: Side,
        ware: Ware,
    ) -> Option<Quote> {
        let c = self.cargo.get(id)?;
        let today = day(sim);
        let origin = self.depot(c.from)?;
        let destination = self.depot(c.to)?;
        let left = c.left(sim, id, ware);
        let ask = origin.price(ware, today);
        let (quantity, price) = match side {
            Side::Buy => (left, ask),
            Side::Sell => {
                let room = LOT[ware as usize].saturating_sub(left);
                let price = destination.bid(ware, today, left + 1);
                (room.min(sim.world().wares(buyer, ware)), price.min(ask))
            }
        };
        (quantity > 0).then_some(Quote {
            side,
            ware,
            quantity,
            price,
            from: c.from,
            to: c.to,
        })
    }

    pub fn exchange(
        &mut self,
        sim: &mut SimulationEngine,
        player: &CharacterId,
        id: &CharacterId,
        log: &Log,
        q: Quote,
    ) -> Result<(), Refusal> {
        let world = sim.world();
        let j = log.current().ok_or(Refusal::Unavailable)?;
        if sim.is_paused()
            || player == id
            || log.owner.as_ref() != Some(id)
            || world
                .spatial_state(id)
                .is_none_or(|s| s.position() != j.position())
            || world.spatial_state(player).is_none_or(|s| {
                s.position().distance_squared(j.position()) > i128::from(TRADE_REACH).pow(2)
            })
            || [player, id]
                .iter()
                .any(|actor| !world.character_life(actor).is_ok_and(|l| l.is_alive()))
        {
            return Err(Refusal::Unavailable);
        }
        if self.quote(sim, player, id, q.side, q.ware) != Some(q) {
            return Err(Refusal::Changed);
        }
        let previous = self.cargo[id].left(sim, id, q.ware);
        let (buyer, seller) = if q.side == Side::Buy {
            (player, id)
        } else {
            (id, player)
        };
        if world.resources.balance(buyer).unwrap_or(0) < q.price {
            return Err(if q.side == Side::Buy {
                Refusal::PoorBuyer
            } else {
                Refusal::PoorTrader
            });
        }
        if !order(
            sim,
            ResourceAction::Trade {
                buyer: buyer.clone(),
                seller: seller.clone(),
                ware: q.ware,
                quantity: 1,
                price: q.price,
            },
        ) {
            return Err(Refusal::Unavailable);
        }
        let cargo = self.cargo.get_mut(id).unwrap();
        let i = q.ware as usize;
        cargo.loaded[i] = if q.side == Side::Buy {
            previous - 1
        } else {
            previous + 1
        };
        cargo.reserved[i] = sim.world().wares(id, q.ware) - cargo.loaded[i];
        Ok(())
    }
}
