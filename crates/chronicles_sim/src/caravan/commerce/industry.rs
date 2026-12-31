//! Only completed work and actual deliveries add stock. One pass through
//! active markets when a day closes, independent of the number of caravans.
use super::*;
use Ware::{Axe, Food, Pick, Stone, Sword, Wood};

#[derive(Clone, Copy, Debug, Default)]
pub struct Activity {
    produced: Counts,
    consumed: Counts,
    pub smiths: u32,
}

impl Activity {
    pub fn supply(&mut self, w: Ware, units: u32) {
        let n = &mut self.produced[w as usize];
        *n = n.saturating_add(units);
    }

    pub fn planned(&self, w: Ware) -> u32 {
        self.produced[w as usize]
    }

    pub fn limit(&mut self, w: Ware, available: u32) {
        let n = &mut self.produced[w as usize];
        *n = (*n).min(available);
    }

    pub fn use_goods(&mut self, w: Ware, units: u32) {
        let n = &mut self.consumed[w as usize];
        *n = n.saturating_add(units);
    }
}

impl Depot {
    pub fn meals(&self) -> f64 {
        f64::from(self.stock[Food as usize]) + self.partial_meal
    }

    /// Food in one ordinary opening basket represents one resident-day
    /// per portion. Extra export lots do not create extra workers.
    pub fn district_size(&self) -> u32 {
        Ware::ALL
            .into_iter()
            .map(|w| {
                let i = w as usize;
                self.usual[i].min(self.need[i]) / LOT[i]
            })
            .min()
            .unwrap_or_default()
            .min(u32::from(u8::MAX) + 1)
            * LOT[Food as usize]
    }

    fn close(&mut self, today: u64, work: Activity) {
        for w in Ware::ALL {
            let i = w as usize;
            // Stop making surplus for a full store. Never discard imports.
            let room = self.usual[i].saturating_sub(self.stock[i]);
            let surplus = work.produced[i].saturating_sub(work.consumed[i]);
            let deficit = work.consumed[i].saturating_sub(work.produced[i]);
            self.stock[i] = self.stock[i].saturating_sub(deficit) + surplus.min(room);
        }
        // Batch by tool, scarcest first. A failed recipe spends nothing.
        let mut hands = work.smiths;
        if hands != 0 {
            let mut tools = [Axe, Pick, Sword];
            tools.sort_unstable_by_key(|&w| {
                let i = w as usize;
                std::cmp::Reverse(self.need[i].saturating_sub(self.stock[i]))
            });
            for w in tools {
                let (wood, stone) = w.inputs();
                let i = w as usize;
                let n = hands
                    .min(self.need[i].saturating_sub(self.stock[i]))
                    .min(self.stock[Wood as usize] / wood as u32)
                    .min(self.stock[Stone as usize] / stone as u32);
                self.stock[Wood as usize] -= n * wood as u32;
                self.stock[Stone as usize] -= n * stone as u32;
                self.stock[i] += n;
                hands -= n;
            }
        }
        self.day = today;
    }
}

impl Commerce {
    /// Settle the named households at this market once. Their neighbours'
    /// cached work and consumption are then applied by close_day.
    pub fn newcomers(&mut self, today: u64, at: GroundPoint, meals: f64, work: Activity) {
        if let Some(depot) = self
            .depots
            .iter_mut()
            .find(|d| d.at == at && d.at != HOME && d.day < today)
            && meals.is_finite()
            && meals >= 0.
        {
            depot.stock[Food as usize] = meals as u32;
            depot.partial_meal = meals.fract();
            depot.close(depot.day, work);
        }
    }

    pub fn close_day(
        &mut self,
        today: u64,
        home: Activity,
        meals: f64,
        mut district: impl FnMut(&Depot) -> Activity,
    ) {
        for d in &mut self.depots {
            if d.day >= today {
                continue;
            }
            let work = if d.at == HOME {
                if meals.is_finite() && meals >= 0. {
                    d.stock[Food as usize] = meals as u32;
                    d.partial_meal = meals.fract();
                }
                home
            } else {
                let work = d.district.unwrap_or_else(|| district(d));
                d.district = Some(work);
                work
            };
            d.close(today, work);
        }
    }

    /// A stall takes stock once, at issue. Subsequent sales from the
    /// keeper's bag cannot debit the depot a second time.
    pub fn issue(
        &mut self,
        sim: &mut SimulationEngine,
        keeper: &CharacterId,
        ware: Ware,
        requested: u32,
    ) -> u32 {
        let depot = self.depots.iter_mut().find(|d| d.at == HOME);
        let quantity = depot
            .as_ref()
            .map_or(requested, |d| requested.min(d.stock[ware as usize]));
        if quantity == 0
            || !order(
                sim,
                ResourceAction::Supply {
                    character: keeper.clone(),
                    ware,
                    quantity,
                },
            )
        {
            return 0;
        }
        if let Some(d) = depot {
            d.stock[ware as usize] -= quantity;
        }
        quantity
    }

    /// Harvest on behalf of an NPC. Only the increase in the bag can be
    /// handed over, even if a failed pickup reports a nominal yield.
    pub fn tend_field(
        &mut self,
        sim: &mut SimulationEngine,
        farmer: &CharacterId,
        bed: (i32, i32),
        crop: chronicles_core::farm::Crop,
    ) -> Result<u32, chronicles_core::farm::FarmError> {
        if self.depot(HOME).is_none() {
            sim.farm(farmer, bed, crop)?;
            return Ok(0);
        }
        let before = [Food, Ware::Fibre].map(|w| sim.world().wares(farmer, w));
        let result = sim.farm(farmer, bed, crop)?;
        if result.task != chronicles_core::farm::Task::Reap {
            return Ok(0);
        }
        let meals = sim.world().wares(farmer, Food).saturating_sub(before[0]);
        let fibre = sim
            .world()
            .wares(farmer, Ware::Fibre)
            .saturating_sub(before[1]);
        if fibre > 0 {
            self.deposit(sim, farmer, Ware::Fibre, fibre);
        }
        // The family stores the grain. Only its surplus is sold at day end.
        if meals > 0
            && let Some(pos) = sim.world().spatial_state(farmer)
            && order(
                sim,
                ResourceAction::Deliver {
                    character: farmer.clone(),
                    ware: Food,
                    quantity: meals,
                    gate: pos.position(),
                },
            )
        {
            return Ok(meals);
        }
        Ok(0)
    }

    /// Only goods surrendered by the keeper can be exported again.
    pub fn consign(&mut self, sim: &mut SimulationEngine, keeper: &CharacterId, ware: Ware) {
        self.deposit(sim, keeper, ware, 1);
    }

    fn deposit(
        &mut self,
        sim: &mut SimulationEngine,
        keeper: &CharacterId,
        ware: Ware,
        quantity: u32,
    ) {
        let Some(d) = self.depots.iter_mut().find(|d| d.at == HOME) else {
            return;
        };
        let Some(position) = sim.world().spatial_state(keeper) else {
            return;
        };
        let stock = &mut d.stock[ware as usize];
        if let Some(next) = stock.checked_add(quantity)
            && order(
                sim,
                ResourceAction::Deliver {
                    character: keeper.clone(),
                    ware,
                    quantity,
                    gate: position.position(),
                },
            )
        {
            *stock = next;
        }
    }
}
