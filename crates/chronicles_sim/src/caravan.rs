//! A merchant walks a road one leg at a time. The planner supplies geometry,
//! but a planned destination never counts as a visit. Only the last accepted
//! movement into its market commits a copy to the merchant's log.
pub mod commerce;

use crate::{SimulationCommand, SimulationEngine};
use chronicles_core::{GroundPoint, WalkArea};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passage {
    /// Settlement centre, which may differ from its receiving gate.
    pub market: GroundPoint,
    /// In order, from the trader's departure point to the receiving gate.
    pub road: Vec<GroundPoint>,
}

impl Passage {
    pub fn valid(&self, area: &WalkArea) -> bool {
        self.road.len() >= 2
            && self.road.first() != self.road.last()
            && area.bounds.contains(self.market)
            && self.road.iter().all(|&p| area.bounds.contains(p))
            && self.road.windows(2).all(|pair| pair[0] != pair[1])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journey {
    passage: Passage,
    next: usize,
    returning: bool,
    here: GroundPoint,
    from: GroundPoint,
    last_tick: u64,
}

impl Journey {
    pub fn passage(&self) -> &Passage {
        &self.passage
    }
    pub fn returning(&self) -> bool {
        self.returning
    }
    pub fn position(&self) -> GroundPoint {
        self.here
    }
    pub fn previous(&self) -> GroundPoint {
        self.from
    }
    /// A family waiting at a junction must not replay its last stride.
    pub fn previous_at(&self, tick: u64) -> GroundPoint {
        if self.last_tick == tick {
            self.from
        } else {
            self.here
        }
    }
    pub fn target(&self) -> GroundPoint {
        self.passage.road[self.next]
    }
    /// Which point of the road that is.
    pub fn leg(&self) -> usize {
        self.next
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Log {
    owner: Option<CharacterId>,
    current: Option<Journey>,
    visited: Vec<Passage>,
    depart_after: u64,
    trips: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Rest,
    Moved,
    Blocked,
    Market,
    Home,
    Interrupted,
}

impl Log {
    pub fn current(&self) -> Option<&Journey> {
        self.current.as_ref()
    }
    pub fn visited(&self) -> &[Passage] {
        &self.visited
    }
    pub fn trips(&self) -> u64 {
        self.trips
    }
    pub fn ready(&self, tick: u64) -> bool {
        self.current.is_none() && tick >= self.depart_after
    }
    pub fn valid(&self, actor: &CharacterId, area: &WalkArea, now: u64) -> bool {
        self.owner.as_ref() == Some(actor)
            && self.visited.iter().all(|p| p.valid(area))
            && self.visited.len() as u64 <= self.trips
            && self.current.as_ref().is_none_or(|j| {
                j.passage.valid(area)
                    && j.last_tick <= now
                    && area.bounds.contains(j.from)
                    && area.bounds.contains(j.here)
                    && j.next < j.passage.road.len()
                    && if j.returning {
                        j.next + 1 < j.passage.road.len()
                            && self.visited.iter().any(|p| p.market == j.passage.market)
                    } else {
                        j.next > 0
                    }
            })
    }
    pub fn depart(
        &mut self,
        sim: &mut SimulationEngine,
        actor: &CharacterId,
        passage: Passage,
        area: &WalkArea,
    ) -> bool {
        if sim.is_paused()
            || !self.ready(sim.tick())
            || !passage.valid(area)
            || self.owner.as_ref().is_some_and(|id| id != actor)
        {
            return false;
        }
        let here = passage.road[0];
        if !sim
            .world()
            .character_life(actor)
            .is_ok_and(|life| life.is_alive())
            || sim
                .world()
                .spatial_state(actor)
                .is_none_or(|s| s.position() != here)
            || sim
                .execute(SimulationCommand::SetWalkingRoute {
                    character: actor.clone(),
                    route: None,
                })
                .is_err()
        {
            return false;
        }
        self.owner.get_or_insert_with(|| actor.clone());
        self.current = Some(Journey {
            passage,
            next: 1,
            returning: false,
            here,
            from: here,
            last_tick: sim.tick(),
        });
        true
    }

    /// A walker collecting food can head home immediately after a visit.
    /// Only the movement which actually reached the gate can start the return.
    pub fn errand_step(
        &mut self,
        sim: &mut SimulationEngine,
        actor: &CharacterId,
        pace: u32,
        area: &WalkArea,
    ) -> Progress {
        let step = self.advance(sim, actor, pace, area);
        if step == Progress::Market {
            self.depart_after = sim.tick();
        }
        step
    }

    /// Trading at either end lasts until the next day. The caller supplies
    /// market hours, weather, pace, and the local collision model.
    pub fn advance(
        &mut self,
        sim: &mut SimulationEngine,
        actor: &CharacterId,
        pace: u32,
        area: &WalkArea,
    ) -> Progress {
        let now = sim.tick();
        let Some(j) = &mut self.current else {
            return Progress::Rest;
        };
        if self.owner.as_ref() != Some(actor) || sim.is_paused() || j.last_tick >= now {
            return Progress::Rest;
        }
        j.last_tick = now;
        j.from = j.here;
        let day = u64::from(sim.ticks_per_day().max(1));
        let tomorrow = now.saturating_add(day - now % day);
        if !sim
            .world()
            .character_life(actor)
            .is_ok_and(|life| life.is_alive())
            || sim
                .world()
                .spatial_state(actor)
                .is_none_or(|p| p.position() != j.here)
        {
            // A rescue, player takeover or other displacement is not a journey.
            self.current = None;
            self.depart_after = tomorrow;
            return Progress::Interrupted;
        }
        if now < self.depart_after || pace == 0 {
            return Progress::Rest;
        }
        let Some(step) = sim.follow_road(actor, j.target(), pace, area) else {
            // A new building or flood may cut the whole road. Do not run
            // the local pathfinder on every tick until the obstruction clears.
            self.depart_after = now.saturating_add((day / 24).max(1));
            return Progress::Blocked;
        };
        j.here = step.to;
        if !step.finished {
            return Progress::Moved;
        }
        if !j.returning {
            if j.next + 1 < j.passage.road.len() {
                j.next += 1;
                return Progress::Moved;
            }
            if let Some(old) = self
                .visited
                .iter_mut()
                .find(|p| p.market == j.passage.market)
            {
                old.clone_from(&j.passage);
            } else {
                self.visited.push(j.passage.clone());
            }
            self.trips = self.trips.saturating_add(1);
            self.depart_after = tomorrow;
            j.returning = true;
            j.next -= 1;
            Progress::Market
        } else if j.next > 0 {
            j.next -= 1;
            Progress::Moved
        } else {
            self.depart_after = tomorrow;
            self.current = None;
            Progress::Home
        }
    }

    /// Bypass closed intermediate points, never the receiving gate or home.
    /// Only the outbound trip changes the record that will be sold.
    pub fn rejoin(&mut self, area: &WalkArea) -> bool {
        let Some(j) = self.current.as_mut() else {
            return false;
        };
        let road = &mut j.passage.road;
        let mut k = j.next;
        while !area.open(road[k]) {
            if j.returning && k == 0 || !j.returning && k + 1 == road.len() {
                return false;
            }
            if j.returning {
                k -= 1;
            } else {
                k += 1;
            }
        }
        let Some(mut via) = area.route_far(j.here, road[k]) else {
            return false;
        };
        if via.pop() != Some(road[k]) || (via.is_empty() && k == j.next) {
            return false;
        }
        if j.returning {
            let n = via.len();
            road.splice(k + 1..j.next + 1, via.into_iter().rev());
            j.next = k + n;
        } else {
            let start = j.next;
            if road[start - 1] != j.here {
                via.insert(0, j.here);
                j.next += 1;
            }
            road.splice(start..k, via);
        }
        self.depart_after = j.last_tick;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_core::{Character, WalkRect};
    use chronicles_time::GameDate;

    fn p(x: i32, z: i32) -> GroundPoint {
        GroundPoint { x, z }
    }

    fn caravan() -> (SimulationEngine, CharacterId, Log, WalkArea) {
        let id = CharacterId::from("trader");
        let mut sim = SimulationEngine::new(GameDate::new(1200, 1, 1).unwrap(), 7, 10);
        sim.execute(SimulationCommand::AddCharacter(Character {
            id: id.clone(),
            name: "Amir".into(),
            birth_date: GameDate::new(1172, 1, 1).unwrap(),
            home_village: None,
        }))
        .unwrap();
        sim.execute(SimulationCommand::PlaceCharacter {
            character: id.clone(),
            position: p(0, 0),
        })
        .unwrap();
        let area = WalkArea {
            bounds: WalkRect {
                min: p(-100, -100),
                max: p(100, 100),
            },
            obstacles: vec![],
        };
        let mut log = Log::default();
        assert!(log.depart(
            &mut sim,
            &id,
            Passage {
                market: p(10, 10),
                road: vec![p(0, 0), p(10, 0), p(10, 10)]
            },
            &area
        ));
        (sim, id, log, area)
    }

    #[test]
    fn cargo_belongs_to_one_merchant_and_only_unsold_goods_arrive() {
        use chronicles_core::{ResourceAction, ResourceOrder, harvest::stall::Ware::*};
        use commerce::{Commerce, Depot, HOME, Refusal, Side};
        let (mut sim, id, mut log, area) = caravan();
        let player = CharacterId::from("player");
        sim.execute(SimulationCommand::AddCharacter(Character {
            id: player.clone(),
            name: "Yun".into(),
            birth_date: GameDate::new(1170, 1, 1).unwrap(),
            home_village: None,
        }))
        .unwrap();
        sim.execute(SimulationCommand::PlaceCharacter {
            character: player.clone(),
            position: p(0, 0),
        })
        .unwrap();
        let mut send = |action| {
            let sequence = sim.world().resources.next_sequence().unwrap();
            sim.execute(SimulationCommand::ResourceOrder(ResourceOrder {
                sequence,
                action,
            }))
            .unwrap();
        };
        for (who, balance) in [(&id, 0), (&player, 10)] {
            send(ResourceAction::OpenWallet {
                character: who.clone(),
                balance,
            });
        }
        send(ResourceAction::Supply {
            character: id.clone(),
            ware: Wood,
            quantity: 2,
        });
        send(ResourceAction::Supply {
            character: player.clone(),
            ware: Clay,
            quantity: 1,
        });
        let market = p(10, 10);
        let mut shops = Commerce::default();
        shops.register(Depot::new(HOME, 0, &[Wood, Axe, Sword], &[Stone, Pick]));
        shops.register(Depot::new(market, 0, &[Stone, Pick], &[Wood, Axe, Sword]));
        let city = |books: &Commerce, place, ware| books.depot(place).unwrap().available(ware, 0);
        let initial = city(&shops, HOME, Wood);
        let before = city(&shops, market, Wood);
        let clay = city(&shops, market, Clay);
        shops.load(&mut sim, &id, &log);
        shops.load(&mut sim, &id, &log);
        assert_eq!(city(&shops, HOME, Wood), initial - 9);
        assert_eq!(sim.world().wares(&id, Wood), 11);
        assert_eq!(shops.route(&id), Some([HOME, market]));
        assert!(sim.world().harvest_valid());
        let bid = shops.quote(&sim, &player, &id, Side::Sell, Clay).unwrap();
        assert_eq!(
            shops.exchange(&mut sim, &player, &id, &log, bid),
            Err(Refusal::PoorTrader)
        );
        let q = shops.quote(&sim, &player, &id, Side::Buy, Wood).unwrap();
        assert_eq!(q.quantity, 9);
        assert!(sim.relocate_debug(&player, p(99, 0), &area).unwrap());
        assert_eq!(
            shops.exchange(&mut sim, &player, &id, &log, q),
            Err(Refusal::Unavailable)
        );
        assert!(sim.relocate_debug(&player, p(0, 0), &area).unwrap());
        shops.exchange(&mut sim, &player, &id, &log, q).unwrap();
        assert_eq!(
            shops.exchange(&mut sim, &player, &id, &log, q),
            Err(Refusal::Changed)
        );
        assert_eq!(sim.world().wares(&player, Wood), 1);
        shops.exchange(&mut sim, &player, &id, &log, bid).unwrap();
        assert_eq!(sim.world().wares(&player, Clay), 0);
        assert_eq!(
            sim.world().resources.balance(&player),
            Some(10 - q.price + bid.price)
        );
        let saved = serde_json::to_string(&(&sim, &log, &shops)).unwrap();
        (sim, log, shops) = serde_json::from_str(&saved).unwrap();
        assert!(shops.valid(
            &std::collections::BTreeMap::from([(id.clone(), log.clone())]),
            &sim,
            |p| p == market
        ));
        for outcome in [Progress::Moved, Progress::Market] {
            sim.advance();
            let step = log.advance(&mut sim, &id, 10, &area);
            assert_eq!(step, outcome);
            shops.arrived(&mut sim, &id, &log, step);
        }
        shops.arrived(&mut sim, &id, &log, Progress::Market);
        assert_eq!(shops.route(&id), Some([market, HOME]));
        assert_eq!(city(&shops, market, Wood), before + 8);
        assert_eq!(city(&shops, market, Clay), clay + 1);
        assert_eq!(sim.world().wares(&id, Wood), 2);
        assert_eq!(sim.world().wares(&id, Pick), 1);
        assert!(sim.world().harvest_valid());
        let saved = serde_json::to_string(&sim).unwrap();
        let mut sim: SimulationEngine = serde_json::from_str(&saved).unwrap();
        for _ in 0..sim.ticks_per_day() {
            sim.advance();
            let step = log.advance(&mut sim, &id, 10, &area);
            shops.arrived(&mut sim, &id, &log, step);
            if step == Progress::Home {
                break;
            }
        }
        assert!(shops.route(&id).is_none());
        assert_eq!(sim.world().wares(&id, Pick), 0);
        assert!(sim.world().harvest_valid());
    }

    #[test]
    fn a_walker_must_arrive_and_afford_the_last_meal() {
        use chronicles_core::BiologicalNeedKind::Food;
        use commerce::{Activity, Commerce, Depot, HOME};
        let (mut sim, id, mut log, area) = caravan();
        let at = p(10, 10);
        let mut shops = Commerce::default();
        shops.register(Depot::new(at, 0, &[], &[]));
        shops.register(Depot::new(HOME, 0, &[], &[]));
        let mut used = Activity::default();
        used.use_goods(chronicles_core::harvest::stall::Ware::Food, 9);
        shops.close_day(1, Activity::default(), 0., |_| used);
        sim.execute(SimulationCommand::SetBiologicalNeedLevel {
            character: id.clone(),
            kind: Food,
            level: 0,
        })
        .unwrap();
        let mut wallet = 20;
        assert!(!shops.eat_at_gate(&mut sim, &id, &log, &mut wallet));
        for goal in [Progress::Moved, Progress::Market] {
            sim.advance();
            assert_eq!(log.errand_step(&mut sim, &id, 10, &area), goal);
        }
        assert!(!shops.eat_at_gate(&mut sim, &id, &log, &mut 0));
        assert_eq!(shops.depot(at).unwrap().meals(), 1.);
        let price = shops
            .depot(at)
            .unwrap()
            .price(chronicles_core::harvest::stall::Ware::Food, 1);
        assert!(shops.eat_at_gate(&mut sim, &id, &log, &mut wallet));
        assert_eq!(wallet, 20 - price as i64);
        assert_eq!(shops.depot(at).unwrap().meals(), 0.);
        assert_eq!(sim.world().biological_needs(&id).unwrap().food, 100);
        assert!(!shops.eat_at_gate(&mut sim, &id, &log, &mut wallet));
        sim.advance();
        assert_eq!(log.errand_step(&mut sim, &id, 10, &area), Progress::Moved);
    }

    #[test]
    fn freight_compares_round_trips_and_loads_only_requested_surplus() {
        use chronicles_core::harvest::stall::Ware::*;
        use commerce::{Activity, Commerce, Depot, HOME};
        let (mut sim, id, log, _) = caravan();
        let near = p(0, 5);
        let far = p(10, 10);
        let mut shops = Commerce::default();
        shops.register(Depot::new(HOME, 0, &[Food, Wood, Pick], &[Stone]));
        shops.register(Depot::new(near, 0, &[], &[Wood]));
        shops.register(Depot::new(far, 0, &[Stone], &[Wood, Pick, Food]));
        let short = shops.prospect(&sim, near, 10).unwrap();
        let long = shops.prospect(&sim, far, 15).unwrap();
        assert!(long.beats(short));
        assert!(short.beats(shops.prospect(&sim, far, 10000).unwrap()));
        shops.load(&mut sim, &id, &log);
        for w in [Food, Wood, Pick] {
            assert!(sim.world().wares(&id, w) > 0);
            assert!(!shops.depot(HOME).unwrap().scarce(w));
        }
        for w in [Axe, Sword, Stone, Clay, Fibre] {
            assert_eq!(sim.world().wares(&id, w), 0);
        }
        let mut eat = Activity::default();
        eat.use_goods(Food, 10);
        shops.close_day(1, Activity::default(), 0., |_| eat);
        assert!(shops.depot(HOME).unwrap().scarce(Food));
        // A food exporter offering relief now beats even a nearby tool sale.
        let source = p(50, 50);
        shops.register(Depot::new(source, 0, &[Food], &[]));
        assert!(shops.prospect(&sim, source, 10000).unwrap().beats(short));
    }

    #[test]
    fn a_shipment_offsets_expected_demand_but_does_not_change_actual_stock() {
        use chronicles_core::harvest::stall::Ware::*;
        use commerce::{Commerce, Depot, HOME};
        let (mut sim, id, log, _) = caravan();
        let there = p(10, 10);
        let mut shops = Commerce::default();
        shops.register(Depot::new(HOME, 0, &[Pick, Pick], &[]));
        shops.register(Depot::new(there, 0, &[], &[Pick]));
        assert!(shops.prospect(&sim, there, 1).is_some());
        shops.load(&mut sim, &id, &log);
        assert!(shops.depot(there).unwrap().scarce(Pick));
        assert!(!shops.depot(HOME).unwrap().scarce(Pick));
        assert!(shops.prospect(&sim, there, 1).is_none());
    }

    #[test]
    fn wrong_gate_or_interruption_never_credits_the_destination() {
        use chronicles_core::harvest::stall::Ware::*;
        use commerce::{Commerce, Depot, HOME};
        let (mut sim, id, mut log, area) = caravan();
        let market = p(10, 10);
        let mut shops = Commerce::default();
        shops.register(Depot::new(HOME, 0, &[Wood, Axe, Sword], &[]));
        shops.register(Depot::new(market, 0, &[], &[Wood, Axe, Sword]));
        let before = shops.depot(market).unwrap().available(Wood, 0);
        shops.load(&mut sim, &id, &log);
        for premature in [Progress::Market, Progress::Home, Progress::Interrupted] {
            shops.arrived(&mut sim, &id, &log, premature);
            assert_eq!(shops.route(&id), Some([HOME, market]));
        }
        assert!(sim.relocate_debug(&id, p(5, 5), &area).unwrap());
        sim.advance();
        let step = log.advance(&mut sim, &id, 10, &area);
        assert_eq!(step, Progress::Interrupted);
        shops.arrived(&mut sim, &id, &log, step);
        assert!(shops.route(&id).is_none());
        assert_eq!(sim.world().wares(&id, Wood), 9);
        assert_eq!(shops.depot(market).unwrap().available(Wood, 0), before);
        assert!(sim.world().harvest_valid());
    }

    #[test]
    fn city_prices_follow_stock_and_need_without_free_replenishment() {
        use chronicles_core::harvest::stall::Ware::*;
        use commerce::{Commerce, Depot, HOME};
        let mut shops = Commerce::default();
        shops.register(Depot::new(HOME, 0, &[Food], &[Axe]));
        shops.register(Depot::new(p(10, 10), 0, &[Axe], &[Food]));
        let rich = shops.depot(HOME).unwrap();
        let dry = shops.depot(p(10, 10)).unwrap();
        let first = rich.price(Food, 0);
        assert!(first < dry.price(Food, 0));
        assert!(rich.price(Axe, 0) > dry.price(Axe, 0));
        let supply = rich.available(Food, 0);
        shops.close_day(1, Default::default(), 0., |_| Default::default());
        let empty = shops.depot(HOME).unwrap().price(Food, 1);
        assert!(empty > first);
        assert_eq!(shops.depot(HOME).unwrap().available(Food, u64::MAX), 0);
        shops.close_day(
            2,
            Default::default(),
            f64::from(supply) + 0.25,
            |_| unreachable!(),
        );
        let d = shops.depot(HOME).unwrap();
        assert_eq!(d.price(Food, 2), first);
        assert_eq!(d.meals(), f64::from(supply) + 0.25);
    }

    #[test]
    fn closed_gate_drains_imports_and_only_a_real_delivery_lowers_the_price() {
        use chronicles_core::harvest::stall::Ware::*;
        use commerce::{Activity, Commerce, Depot, HOME};
        let (mut sim, id, mut log, mut area) = caravan();
        let market = p(10, 10);
        let mut shops = Commerce::default();
        shops.register(Depot::new(HOME, 0, &[Wood, Axe, Sword], &[Pick]));
        shops.register(Depot::new(market, 0, &[Pick], &[Wood, Axe, Sword]));
        let initial = shops.depot(market).unwrap().price(Wood, 0);
        shops.load(&mut sim, &id, &log);
        assert_eq!(sim.world().wares(&id, Wood), 9);
        area.obstacles.push(WalkRect {
            min: p(9, 9),
            max: p(11, 11),
        });
        let mut work = Activity::default();
        work.use_goods(Wood, 9);
        let mut plans = 0;
        for _ in 0..2 * sim.ticks_per_day() {
            sim.advance();
            let today = commerce::day(&sim);
            shops.close_day(today, Activity::default(), 0., |_| {
                plans += 1;
                work
            });
            let step = log.advance(&mut sim, &id, 10, &area);
            assert_ne!(step, Progress::Market);
            shops.arrived(&mut sim, &id, &log, step);
        }
        assert_eq!(plans, 1);
        let dest = shops.depot(market).unwrap();
        assert_eq!(dest.available(Wood, 2), 0);
        let peak = dest.price(Wood, 2);
        assert!(peak > initial);
        shops = serde_json::from_str(&serde_json::to_string(&shops).unwrap()).unwrap();
        shops.close_day(2, Activity::default(), 0., |_| unreachable!());
        area.obstacles.clear();
        sim.advance();
        let step = log.advance(&mut sim, &id, 10, &area);
        assert_eq!(step, Progress::Market);
        shops.arrived(&mut sim, &id, &log, step);
        let dest = shops.depot(market).unwrap();
        assert_eq!(dest.available(Wood, 2), 9);
        assert!(dest.price(Wood, 2) < peak);
    }

    #[test]
    fn a_keeper_cannot_refill_from_nothing_or_count_the_same_goods_twice() {
        use chronicles_core::harvest::stall::Ware::*;
        use commerce::{Activity, Commerce, Depot, HOME};
        let (mut sim, id, _, _) = caravan();
        let mut shops = Commerce::default();
        shops.register(Depot::new(HOME, 0, &[], &[]));
        let stock = |s: &Commerce, w| s.depot(HOME).unwrap().available(w, 0);
        let n = stock(&shops, Wood);
        assert_eq!(shops.issue(&mut sim, &id, Wood, u32::MAX), n);
        assert_eq!(shops.issue(&mut sim, &id, Wood, 1), 0);
        assert_eq!(shops.issue(&mut sim, &id, Axe, 1), 1);
        let mut smith = Activity::default();
        smith.smiths = 1;
        let stone = stock(&shops, Stone);
        shops.close_day(1, smith, 0., |_| unreachable!());
        assert_eq!(stock(&shops, Axe), 0);
        assert_eq!(stock(&shops, Stone), stone);
        shops.consign(&mut sim, &id, Wood);
        assert_eq!(sim.world().wares(&id, Wood), n - 1);
        shops.close_day(2, smith, 0., |_| unreachable!());
        assert_eq!(stock(&shops, Axe), 1);
        assert_eq!(stock(&shops, Wood), 0);
        assert_eq!(stock(&shops, Stone), stone - 1);
        assert!(sim.world().harvest_valid());
    }

    #[test]
    fn actual_beds_feed_the_household_and_supply_flax_only_at_harvest() {
        use chronicles_core::{
            farm::{Crop, Task},
            harvest::stall::Ware::{Fibre, Food},
        };
        use commerce::{Commerce, Depot, HOME};
        for crop in [Crop::Grain, Crop::Flax] {
            let (mut sim, id, _, _) = caravan();
            sim.rescale_day(24).unwrap();
            let mut shops = Commerce::default();
            shops.register(Depot::new(HOME, 0, &[], &[]));
            let stored = shops.depot(HOME).unwrap().available(Fibre, 0);
            for ware in [Fibre, Food] {
                assert_eq!(shops.issue(&mut sim, &id, ware, 1), 1);
            }
            let mut fed = 0;
            let mut reaped = false;
            // Weeds can cost every other growth hour before the worker clears them.
            for _ in 0..=2 * crop.hours() {
                sim.grow_beds(|| (15., true));
                while let Some(task) = sim
                    .world()
                    .farm
                    .bed((0, 0))
                    .map_or(Some(Task::Till), |b| b.wants())
                {
                    fed += shops.tend_field(&mut sim, &id, (0, 0), crop).unwrap();
                    if task == Task::Reap {
                        reaped = true;
                        break;
                    }
                    assert_eq!(fed, 0);
                    assert_eq!(shops.depot(HOME).unwrap().available(Fibre, 0), stored - 1);
                }
                if reaped {
                    break;
                }
                sim.advance();
            }
            assert!(reaped);
            assert_eq!(fed > 0, crop == Crop::Grain);
            assert_eq!(
                shops.depot(HOME).unwrap().available(Fibre, 0) > stored - 1,
                crop == Crop::Flax
            );
            for ware in [Food, Fibre] {
                assert_eq!(sim.world().wares(&id, ware), 1);
            }
        }
    }

    #[test]
    fn sale_requires_arrival_and_return_waits_for_the_next_day() {
        let (mut sim, id, mut book, area) = caravan();
        let walk = |s: &mut SimulationEngine, b: &mut Log| {
            s.advance();
            b.advance(s, &id, 5, &area)
        };
        assert_eq!(walk(&mut sim, &mut book), Progress::Moved);
        assert_eq!(book.current().unwrap().position(), p(5, 0));
        assert_eq!(book.advance(&mut sim, &id, 5, &area), Progress::Rest);
        let saved = serde_json::to_string(&(&sim, &book)).unwrap();
        let (mut other, mut copy): (SimulationEngine, Log) = serde_json::from_str(&saved).unwrap();
        for _ in 0..2 {
            assert_eq!(walk(&mut sim, &mut book), walk(&mut other, &mut copy));
            assert!(book.visited().is_empty());
        }
        assert_eq!(walk(&mut sim, &mut book), Progress::Market);
        assert_eq!(walk(&mut other, &mut copy), Progress::Market);
        assert_eq!(copy.visited(), book.visited());
        assert_eq!(book.visited()[0].road, [p(0, 0), p(10, 0), p(10, 10)]);
        for _ in 5..10 {
            assert_eq!(walk(&mut sim, &mut book), Progress::Rest);
        }
        for _ in 10..13 {
            assert_eq!(walk(&mut sim, &mut book), Progress::Moved);
        }
        assert_eq!(walk(&mut sim, &mut book), Progress::Home);
        assert_eq!(sim.world().spatial_state(&id).unwrap().position(), p(0, 0));
        assert_eq!(book.trips(), 1);
        assert!(book.valid(&id, &area, sim.tick()));
    }

    #[test]
    fn road_closure_records_the_detour_and_closed_market_defers_retry() {
        let (mut sim, id, mut log, mut area) = caravan();
        let other = CharacterId::from("other");
        assert!(!log.valid(&other, &area, sim.tick()));
        area.obstacles.push(WalkRect {
            min: p(9, -1),
            max: p(11, 1),
        });
        sim.advance();
        assert_eq!(log.advance(&mut sim, &other, 10, &area), Progress::Rest);
        assert_eq!(log.advance(&mut sim, &id, 10, &area), Progress::Blocked);
        assert!(log.rejoin(&area));
        assert!(!log.current().unwrap().passage().road.contains(&p(10, 0)));
        sim.advance();
        assert_eq!(log.advance(&mut sim, &id, 10, &area), Progress::Moved);
        area.obstacles.push(WalkRect {
            min: p(9, 9),
            max: p(11, 11),
        });
        sim.rescale_day(7200).unwrap();
        sim.advance();
        assert_eq!(log.advance(&mut sim, &id, 10, &area), Progress::Blocked);
        assert!(!log.rejoin(&area));
        sim.advance();
        assert_eq!(log.advance(&mut sim, &id, 10, &area), Progress::Rest);
        assert!(log.visited().is_empty());
        area.obstacles.pop();
        for _ in 0..sim.ticks_per_day() / 24 {
            sim.advance();
            if log.advance(&mut sim, &id, 10, &area) == Progress::Market {
                break;
            }
        }
        assert_eq!(log.visited()[0].road, [p(0, 0), p(0, 10), p(10, 10)]);
    }

    #[test]
    fn a_wall_pause_or_displacement_cannot_manufacture_a_visit() {
        let (mut sim, id, mut log, mut area) = caravan();
        area.obstacles.push(WalkRect {
            min: p(4, -1),
            max: p(6, 1),
        });
        sim.advance();
        assert_eq!(log.advance(&mut sim, &id, 10, &area), Progress::Blocked);
        assert!(log.rejoin(&area));
        sim.execute(SimulationCommand::Pause).unwrap();
        assert_eq!(log.advance(&mut sim, &id, 10, &area), Progress::Rest);
        sim.execute(SimulationCommand::Resume).unwrap();
        sim.relocate_debug(&id, p(10, 10), &area).unwrap();
        sim.advance();
        assert_eq!(log.advance(&mut sim, &id, 10, &area), Progress::Interrupted);
        assert!(log.visited().is_empty());
    }
}
