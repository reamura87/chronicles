//! Only a visit can start the next feeding cycle. Missing days don't bank food.
use super::*;
use chronicles_core::farm::{Crop, FarmError, REACH, Yield};

impl Company {
    pub fn cultivate(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        at: (i32, i32),
        crop: Crop,
    ) -> Result<Yield, FarmError> {
        if self.role(who) != Some(Role::Farmer)
            || crop == Crop::Flax
            || self.haul(sim, who) != Haul::default()
        {
            return Err(FarmError::Unavailable);
        }
        let before = sim.world().resources.carried(who).food;
        let yield_ = sim.farm(who, at, crop)?;
        let food = sim
            .world()
            .resources
            .carried(who)
            .food
            .saturating_sub(before);
        if food > 0 {
            self.hauls.insert(
                who.clone(),
                Haul {
                    food,
                    produce: Produce {
                        harvest: food,
                        ..Produce::default()
                    },
                    ..Haul::default()
                },
            );
        }
        Ok(yield_)
    }

    fn at_herd(
        &self,
        sim: &SimulationEngine,
        who: &CharacterId,
        building: u64,
        at: GroundPoint,
    ) -> bool {
        self.role(who) == Some(Role::Herder)
            && !sim.is_paused()
            && sim
                .world()
                .spatial_state(who)
                .is_some_and(|s| s.position().distance_squared(at) <= i128::from(REACH).pow(2))
            && sim.herd_alive(building)
    }

    /// One piece of timber per side. Supply consumes real cargo and records
    /// spent wood in the same ledger as other village construction.
    pub fn build_pen(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        building: u64,
        at: GroundPoint,
    ) -> bool {
        let Some(mut pen) = sim.pasture(building) else {
            return false;
        };
        if pen.plotted && pen.at != at || pen.fenced() || !self.at_herd(sim, who, building, at) {
            return false;
        }
        let paid = self.supply(sim, who, pen.wood()).wood;
        if paid == 0 {
            return false;
        }
        pen.at = at;
        pen.plotted = true;
        pen.rails += paid as u8;
        sim.record_herd(building, pen);
        true
    }

    pub fn tend_herd(
        &mut self,
        sim: &mut SimulationEngine,
        who: &CharacterId,
        building: u64,
        at: GroundPoint,
    ) -> bool {
        if !self.at_herd(sim, who, building, at) {
            return false;
        }
        let mut pen = sim.pasture(building).unwrap_or_else(|| Pasture::new(at));
        if !pen.valid(building) || pen.at != at {
            return false;
        }
        let pack = self.haul(sim, who);
        let feed = pack.materials.fibre;
        let collect = pen.ready.is_some_and(|tick| tick <= sim.tick());
        if pack.food != 0
            || pack.ore.is_some()
            || pack.materials.total() != u64::from(feed)
            || feed > Loose::Fibre.yields().fibre
            || feed > 0 && !pen.wants_feed(sim.tick())
            || feed == 0 && !collect
        {
            return false;
        }
        // Stage changes on a copy. If inventory rejects a transfer, no
        // pregnancy, age, harvest or ration can be applied a second time.
        pen.fodder += feed;
        let mut produce = if collect {
            pen.finish_day(sim, building)
        } else {
            Produce::default()
        };
        if collect || pen.ready.is_none() {
            pen.start_day(sim, building, &mut produce);
        }
        let food = produce.eggs + produce.milk;
        if !pen.valid(building) || !sim.tend_livestock(who, feed, food) {
            return false;
        }
        sim.record_herd(building, pen);
        if food > 0 {
            self.hauls.insert(
                who.clone(),
                Haul {
                    food,
                    produce,
                    ..Haul::default()
                },
            );
        } else {
            self.hauls.remove(who);
        }
        true
    }
}
