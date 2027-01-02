//! One worker can look for a new bed or pasture each world tick. The
//! field itself belongs to the normal farm ledger and survives dismissal.
use super::*;
use chronicles_build::district::Land;

type Cell = (i32, i32);

impl Job<'_> {
    fn hour_later(&self, t: &mut Task) {
        t.retry = self.sim.tick() + u64::from((self.sim.ticks_per_day() / 24).max(1));
        t.blocked = None;
    }

    fn plot(
        &self,
        t: &mut Task,
        center: GroundPoint,
        village: Option<&build::Village>,
    ) -> Option<Cell> {
        let radius = WORK_RADIUS / 10;
        let district = village.map(|v| &v.ledger.district);
        let origin = (center.x.div_euclid(10), center.z.div_euclid(10));
        let assigned = |cell, land| {
            if self.role == Role::Herder {
                land == Land::Pen(cell)
            } else {
                land == Land::Field
            }
        };
        // Probe designated cells directly. A distant single pen should not
        // take thousands of unsuccessful probes to find. An exhausted zone
        // pauses new work instead of tilling the neighbour's open ground.
        let mut zones = district
            .into_iter()
            .flat_map(|d| d.near(origin, radius))
            .filter_map(|(p, land)| assigned(p, land).then_some(p))
            .peekable();
        let zoned = zones.peek().is_some();
        let mut choices = zones.skip(t.plot);
        let cells = (2 * radius + 1).pow(2) as usize;
        for _ in 0..build::farm::FIELD.0 {
            let cell = if zoned {
                let Some(p) = choices.next() else {
                    t.plot = 0;
                    self.hour_later(t);
                    return None;
                };
                t.plot += 1;
                p
            } else {
                let (i, j) = square(t.plot);
                t.plot = (t.plot + 1) % cells;
                (origin.0 + i, origin.1 + j)
            };
            let p = farm::spot(cell);
            if (zoned || district.is_none_or(|d| d.at(cell).is_none()))
                && self.sim.world().farm.bed(cell).is_none()
                && !self.c.paving.0.contains(&cell)
                && self.area.open(p)
                && t.blocked.is_none_or(|b| b.point() != p)
                && !self.claims.iter().any(|b| match *b {
                    Target::Herd(_, c) | Target::Fence(_, c) => {
                        (c.x - p.x).abs().max((c.z - p.z).abs()) <= Pasture::HALF
                    }
                    _ => b.point() == p,
                })
                && !self
                    .sim
                    .pastures()
                    .any(|(_, pen)| pen.footprint().contains(p))
                && !village.is_some_and(|v| {
                    v.ledger.buildings.values().any(|b| {
                        let o = b.blueprint.origin;
                        let limit =
                            10 * i32::from(chronicles_build::blueprint::MAX_GRID) + build::BESIDE;
                        (p.x - o.x).abs() <= limit
                            && (p.z - o.z).abs() <= limit
                            && build::beside(&b.blueprint, p).is_some_and(|d| d <= build::BESIDE)
                    })
                })
                && build::farm::fits(self.c, cell)
            {
                if self.role == Role::Herder && !self.yard_clear(cell, village?) {
                    // At most one whole fence footprint per turn.
                    return None;
                }
                return Some(cell);
            }
            if t.plot == 0 {
                self.hour_later(t);
                break;
            }
        }
        None
    }

    fn crop(&self, cell: Cell) -> Option<Crop> {
        let fields = &self.sim.world().farm;
        let (x, z) = cell;
        let warm = if planet::home(x, z) {
            biome::climate(0., 0.).temp
        } else {
            self.c.surface(IVec2::new(x, z)).site.climate.temp
        };
        // Alternate the two food crops across rows. Sow legumes on depleted soil.
        let [a, b] = if (x + z) % 2 == 0 {
            [Crop::Grain, Crop::Cabbage]
        } else {
            [Crop::Cabbage, Crop::Grain]
        };
        let rotation = if fields.bed(cell).is_some_and(|bed| bed.heart < farm::FRESH) {
            [Crop::Beans, a, b]
        } else {
            [a, b, Crop::Beans]
        };
        rotation
            .into_iter()
            .find(|&c| warm >= c.least_warmth() && fields.seeds(self.who, c) > 0)
    }

    pub(super) fn bed_task(&self, cell: Cell) -> Option<Chore> {
        match self.sim.world().farm.bed(cell) {
            None => Some(Chore::Till),
            Some(b) if b.owner == *self.who && b.crop != Some(Crop::Flax) => b.wants(),
            _ => None,
        }
    }

    pub(super) fn cultivate(&mut self, t: &mut Task, cell: Cell) {
        let Some(task) = self.bed_task(cell) else {
            return;
        };
        if task == Chore::Till && !build::farm::fits(self.c, cell) {
            return;
        }
        let crop = if task == Chore::Sow {
            let Some(c) = self.crop(cell) else { return };
            c
        } else {
            Crop::Grain
        };
        if let Ok(out) = self.company.cultivate(self.sim, self.who, cell, crop)
            && out.task == Chore::Till
        {
            t.tilled = Some(cell);
        }
    }

    fn next_bed(
        &self,
        t: &mut Task,
        post: GroundPoint,
        v: Option<&build::Village>,
    ) -> Option<Cell> {
        // Beds are already sorted by world x and z. Ignore other villages.
        let beds = self.sim.world().farm.beds();
        let first = beds.partition_point(|b| b.place().x < post.x - WORK_RADIUS);
        let mut own = 0;
        let mut best = None;
        for b in &beds[first..] {
            let p = b.place();
            if p.x > post.x + WORK_RADIUS {
                break;
            }
            if b.owner != *self.who
                || (p.z - post.z).abs() > WORK_RADIUS
                || b.crop == Some(Crop::Flax)
            {
                continue;
            }
            own += 1;
            let cell = (b.x, b.z);
            let Some(task) = b.wants() else { continue };
            if t.blocked == Some(Target::Bed(cell))
                || self.c.roofs.covers(p)
                || task == Chore::Sow && self.crop(cell).is_none()
            {
                continue;
            }
            let priority = match task {
                Chore::Water => 0,
                Chore::Weed | Chore::Clear => 1,
                Chore::Reap => 2,
                _ => 3,
            };
            let key = (priority, p.distance_squared(self.at), cell);
            if best.is_none_or(|old| key < old) {
                best = Some(key);
            }
        }
        if let Some((_, _, cell)) = best {
            return Some(cell);
        }
        if own >= build::farm::FIELD.0 * build::farm::FIELD.1 {
            self.hour_later(t);
            return None;
        }
        self.plot(t, post, v)
    }

    pub(super) fn farm(
        &mut self,
        t: &mut Task,
        post: GroundPoint,
        v: Option<&build::Village>,
    ) -> Option<GroundPoint> {
        if t.target.is_none() && self.can_search {
            let cell = self.next_bed(t, post, v)?;
            t.target = Some(Target::Bed(cell));
            self.claims.push(Target::Bed(cell));
        }
        self.harvest(t, t.target?)
    }

    fn yard_clear(&self, cell: Cell, v: &build::Village) -> bool {
        let center = farm::spot(cell);
        let radius = Pasture::HALF;
        let close =
            |p: GroundPoint, gap: i32| (p.x - center.x).abs().max((p.z - center.z).abs()) <= gap;
        if self.sim.pastures().any(|(_, p)| close(p.at, 2 * radius))
            || self.claims.iter().any(|t| {
                close(
                    t.point(),
                    if matches!(t, Target::Herd(..) | Target::Fence(..)) {
                        2 * radius
                    } else {
                        radius
                    },
                )
            })
            || v.ledger.buildings.values().any(|b| {
                build::beside(&b.blueprint, center).is_some_and(|d| d <= radius + build::BESIDE)
            })
        {
            return false;
        }
        let mut low = f32::MAX;
        let mut top = f32::MIN;
        let span = radius / 10;
        for x in cell.0 - span..=cell.0 + span {
            for z in cell.1 - span..=cell.1 + span {
                let p = (x, z);
                if v.ledger
                    .district
                    .at(p)
                    .is_some_and(|land| land != Land::Pen(cell))
                    || self.sim.world().farm.bed(p).is_some()
                    || self.c.paving.0.contains(&p)
                    || !self.area.open(farm::spot(p))
                    || !build::farm::fits(self.c, p)
                {
                    return false;
                }
                let y = if planet::home(x, z) {
                    self.c.earth.vertex(x, z)
                } else {
                    self.c.surface(IVec2::new(x, z)).site.bed
                };
                low = low.min(y);
                top = top.max(y);
                if top - low >= 0.45 {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn herd(
        &mut self,
        t: &mut Task,
        post: GroundPoint,
        pack: Haul,
        v: &build::Village,
    ) -> Option<GroundPoint> {
        t.returning = false;
        if t.target.is_none() && self.can_search {
            let Some((b, store)) =
                build::warehouse::nearest(&v.ledger, post, country::FAR * 10, |id| {
                    self.sim.herd_alive(id) || !pack.materials.is_empty()
                })
            else {
                self.hour_later(t);
                return None;
            };
            let id = store.building;
            let pen = self.sim.pasture(id);
            let now = self.sim.tick();
            let feeding = pen.is_none_or(|p| p.wants_feed(now));
            let due = pen.is_some_and(|p| p.ready.is_some_and(|t| t <= now));
            let building = pen.is_some_and(|p| !p.fenced());
            // Another keeper may already have taken the delivery. Return
            // any unneeded wood or fibre, including a load from an old order.
            if !pack.materials.is_empty()
                && (!self.sim.herd_alive(id)
                    || pack.materials.fibre > 0 && !feeding
                    || pack.materials.wood > 0 && (!building || due || feeding))
            {
                if store.access.contains(self.at) {
                    self.company.deposit(self.sim, self.who, store);
                    return None;
                }
                t.cargo = Some(if pack.materials.wood > 0 {
                    build::chores::Load::Wood
                } else {
                    build::chores::Load::Basket
                });
                return workplace(b, self.at, self.area).map(|p| p.0);
            }
            if self
                .claims
                .iter()
                .any(|n| matches!(*n, Target::Herd(k,_) | Target::Fence(k,_) if k == id))
            {
                self.hour_later(t);
                return None;
            }
            let target = if pack.materials.wood > 0 {
                let yard = pen?;
                let at = if yard.plotted {
                    yard.at
                } else {
                    farm::spot(self.plot(t, b.blueprint.origin, Some(v))?)
                };
                Target::Fence(id, at)
            } else if due || pack.materials.fibre > 0 {
                let at = match pen {
                    Some(p) => p.at,
                    None => farm::spot(self.plot(t, b.blueprint.origin, Some(v))?),
                };
                Target::Herd(id, at)
            } else if feeding || building {
                let want = if feeding {
                    Loose::Fibre.yields()
                } else {
                    pen?.wood()
                };
                let stock = self.sim.world().harvest.stored(id);
                if !stock.materials.least(want).is_empty() {
                    if store.access.contains(self.at) {
                        self.company.fetch(self.sim, self.who, store, want);
                        return None;
                    }
                    return workplace(b, self.at, self.area).map(|p| p.0);
                }
                let Some(target) = self.search(t, post, want) else {
                    // Exhausted local patches: don't rescan a barren area on
                    // every frame or sleep through the next harvest.
                    if t.scan == 0 {
                        self.hour_later(t);
                        if let Some(ready) = pen.and_then(|p| p.ready) {
                            t.retry = t.retry.min(ready);
                        }
                    }
                    return None;
                };
                target
            } else {
                t.retry = pen?.ready?;
                return None;
            };
            t.target = Some(target);
            self.claims.push(target);
        }
        if let Some(target @ (Target::Herd(id, p) | Target::Fence(id, p))) = t.target {
            if !v
                .ledger
                .buildings
                .get(&BuildingId(id))
                .is_some_and(|b| build::warehouse::is_store(b) && !b.scorched())
                || self.c.roofs.covers(p)
            {
                t.pause();
                self.hour_later(t);
                return None;
            }
            if !target.near(self.at) && !pack.materials.is_empty() {
                t.cargo = Some(if pack.materials.wood > 0 {
                    build::chores::Load::Wood
                } else {
                    build::chores::Load::Basket
                });
            }
        }
        self.harvest(t, t.target?)
    }
}
