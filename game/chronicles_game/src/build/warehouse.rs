//! A finished player-built house with a storage room is a supply point.
//! Building numbers, never render entities, identify the contents.
use super::*;
use chronicles_core::{
    WalkRect,
    harvest::{minerals::Mineral, warehouse::Warehouse},
};

pub(crate) fn is_store(b: &BuildingRecord) -> bool {
    b.stock.is_some()
        && b.is_complete()
        && b.blueprint.cells.values().any(|&r| r == RoomKind::Storage)
}

pub(crate) fn valid(ledger: &VillageLedger, sim: &SimulationEngine) -> bool {
    ledger.buildings.values().all(|b| {
        b.blueprint.origin.x.unsigned_abs() < planet::EAST as u32
            && b.blueprint.origin.z.unsigned_abs() < planet::POLE as u32
    }) && sim.pastures().all(|(id, pen)| {
        pen.valid(id)
            && planet::bounds().bounds.contains(pen.at)
            && ledger.buildings.get(&BuildingId(id)).is_some_and(|b| {
                is_store(b) && beside(&b.blueprint, pen.at).is_some_and(|d| d <= country::FAR * 10)
            })
    }) && sim
        .world()
        .harvest
        .warehouses()
        .all(|id| ledger.buildings.get(&BuildingId(id)).is_some_and(is_store))
}

pub(crate) fn nearest(
    ledger: &VillageLedger,
    post: GroundPoint,
    far: i32,
    accepts: impl Fn(u64) -> bool,
) -> Option<(&BuildingRecord, Warehouse)> {
    ledger
        .buildings
        .values()
        .filter(|b| b.stock.is_some() && b.is_complete() && !b.scorched())
        .filter_map(|b| {
            let origin = b.blueprint.origin;
            let range = far + 10 * i32::from(chronicles_build::blueprint::MAX_GRID);
            if (origin.x - post.x).abs().max((origin.z - post.z).abs()) > range {
                return None;
            }
            let d = beside(&b.blueprint, post)?;
            let building = b.blueprint.id.0;
            if d > far || !is_store(b) || !accepts(building) {
                return None;
            }
            Some((
                d,
                b,
                Warehouse {
                    building,
                    access: b.blueprint.footprint_rect(BESIDE)?,
                },
            ))
        })
        .min_by_key(|(d, _, _)| *d)
        .map(|(_, b, w)| (b, w))
}

/// Supply only local mouths, once at the ordinary daily meal. A remote
/// assignment belongs to its work post, even if the worker is out cutting
/// wood. Ordinary residents use their actual home. Serve the hungriest first.
pub(crate) fn distribute(
    f: &folk::Folk,
    sim: &mut SimulationEngine,
    village: Option<&Village>,
) -> chronicles_mind::VillageDay {
    use chronicles_core::BiologicalNeedKind;
    use chronicles_sim::{SimulationCommand, company::Role};
    let mut day = chronicles_mind::VillageDay::default();
    let stocked = village.filter(|_| {
        let h = &sim.world().harvest;
        h.warehouses().any(|id| h.stored(id).food > 0)
    });
    if sim.is_paused() || stocked.is_none() && f.company.is_empty() {
        return day;
    }
    roster::with_active(|r| {
        let mut people = Vec::new();
        let mut mouths = BTreeMap::new();
        for (i, e) in r.entries.iter().enumerate().take(f.minds_slice().len()) {
            let Some(k) = f.society.idx(f.mind(i)) else {
                continue;
            };
            let person = &f.society.people[k];
            if !person.alive()
                || person.is_player
                || f.society.player.as_ref() == Some(f.mind(i))
                || f.travelling(&e.id)
                || f.resettled(i)
                || !identity::alive(sim, &e.id)
            {
                continue;
            }
            if matches!(f.company.role(&e.id), Some(Role::Farmer | Role::Herder)) {
                day.working.insert(k);
            }
            if stocked.is_none() {
                continue;
            }
            let Some(state) = sim.world().spatial_state(&e.id) else {
                continue;
            };
            let at = f.company.post(&e.id).unwrap_or_else(|| {
                if f.company.role(&e.id).is_some() {
                    state.position()
                } else {
                    e.home
                }
            });
            let Ok(needs) = sim.world().biological_needs(&e.id) else {
                continue;
            };
            *mouths.entry(person.household).or_insert(0u32) += 1;
            people.push((needs.food, k, i, at, person.household));
        }
        let Some(v) = stocked else { return };
        people.sort_unstable_by_key(|&(food, k, ..)| (food, k));
        for (level, k, i, at, h) in people {
            let Some(house) = f.society.households.get(h as usize) else {
                continue;
            };
            if level > crate::needs::threshold(BiologicalNeedKind::Food)
                && house.food >= mouths[&h] as f32
            {
                continue;
            }
            let Some((_, store)) = nearest(&v.ledger, at, followers::WORK_RADIUS, |id| {
                sim.world().harvest.stored(id).food > 0
            }) else {
                continue;
            };
            if sim.issue_food(store.building, 1) != 1 {
                continue;
            }
            *mouths.get_mut(&h).unwrap() -= 1;
            day.fed.insert(k);
            if level < 100 {
                let _ = sim.execute(SimulationCommand::SetBiologicalNeedLevel {
                    character: r.entries[i].id.clone(),
                    kind: BiologicalNeedKind::Food,
                    level: 100,
                });
            }
        }
    });
    day
}

pub(crate) fn use_store(
    sim: &mut SimulationEngine,
    v: &Village,
    id: &CharacterId,
    take: bool,
) -> String {
    let Some(p) = sim.world().spatial_state(id).map(|s| s.position()) else {
        return String::new();
    };
    let Some((_, place)) = nearest(&v.ledger, p, BESIDE, |_| true) else {
        return "Dekati bangunan desa yang memiliki ruang Gudang.".into();
    };
    let stock = sim.world().harvest.stored(place.building);
    let mut ores = [0u32; 6];
    for m in sim.world().harvest.stored_minerals(place.building) {
        ores[m as usize] += 1;
    }
    let empty = stock == Default::default() && ores == [0; 6];
    if empty && (take || sim.pasture(place.building).is_none()) {
        return "Gudang kosong".into();
    }
    if take && sim.take_stock(id, place, None).is_none() {
        return "Tidak dapat mengambil persediaan".into();
    }
    use Mineral::*;
    use std::fmt::Write;
    let mut s = if take {
        "Diambil dari gudang".to_string()
    } else if empty {
        "Gudang kosong".to_string()
    } else {
        "Gudang · Ctrl+Shift+E ambil semua".to_string()
    };
    if !stock.materials.is_empty() {
        let _ = write!(s, "\n{}", materials::words(stock.materials));
    }
    if stock.food != 0 {
        let _ = write!(s, " · {} makanan", stock.food);
        let p = stock.produce;
        if !p.empty() {
            let _ = write!(
                s,
                "\n{} hasil panen · {} telur · {} susu",
                p.harvest, p.eggs, p.milk
            );
        }
    }
    if !take && let Some(pen) = sim.pasture(place.building) {
        use chronicles_sim::{company::Pasture, wildlife::Species};
        let mut stock = [[0; 2]; 2];
        for a in pen
            .residents(place.building)
            .filter(|a| sim.casualty(a.id).is_none())
        {
            stock[usize::from(a.species == Species::Goat)][usize::from(!a.adult())] += 1;
        }
        let [[hens, chicks], [goats, kids]] = stock;
        if pen.fenced() {
            s.push_str("\nKandang siap");
        } else {
            let _ = write!(
                s,
                "\nKandang {}/{} · perlu {} kayu",
                pen.rails,
                Pasture::SIDES,
                pen.wood().wood
            );
        }
        let ration = pen.ration(sim, place.building);
        if ration == 0 {
            s.push_str(" · ternak habis");
        } else {
            let _ = write!(
                s,
                " · ayam {hens} dewasa + {chicks} anak · kambing {goats} dewasa + {kids} anak\n{ration} serat/hari"
            );
            match pen.ready {
                None => s.push_str(" · menunggu pakan"),
                Some(ready) if ready <= sim.tick() => s.push_str(" · siap dikumpulkan"),
                Some(ready) => {
                    let hours = (ready - sim.tick())
                        .saturating_mul(24)
                        .div_ceil(u64::from(sim.ticks_per_day()));
                    let _ = write!(s, " · siap dalam {hours} jam");
                }
            }
            let _ = write!(s, " · sisa pakan {}", pen.fodder);
            if pen.fenced() {
                let [egg, goat] = pen.pending();
                if egg > 0 {
                    s.push_str(" · telur dierami");
                }
                if goat > 0 {
                    s.push_str(" · kambing bunting");
                }
                if pen.fodder < chronicles_core::harvest::load::Loose::Fibre.yields().fibre {
                    s.push_str(" · pembiakan ditunda hingga pakan cukup");
                }
            }
        }
    }
    let mut separator = "\n";
    for m in [Iron, Copper, Gold, Silver, Coal, Quartz] {
        let n = ores[m as usize];
        if n > 0 {
            let _ = write!(s, "{separator}{n} {}", cave::name(m));
            separator = " · ";
        }
    }
    s
}

struct Floor {
    origin: Vec2,
    inverse: Vec2,
    frontage: Option<chronicles_build::Frontage>,
    bounds: [f32; 4],
    height: f32,
}
type Floors = Vec<Floor>;

/// The ordinary valley has its own walk area. Elsewhere check only the
/// current 16 m bucket, including both corners of a diagonal footstep.
#[derive(Default)]
pub(crate) struct RemoteWalls {
    buckets: BTreeMap<(i32, i32), Vec<WalkRect>>,
    floors: BTreeMap<(i32, i32), Floors>,
}
impl RemoteWalls {
    pub fn rebuild(&mut self, ledger: &VillageLedger) {
        self.buckets.clear();
        self.floors.clear();
        for wall in ledger.district.walls() {
            self.index_walls(&[wall]);
        }
        for b in ledger.buildings.values() {
            let p = b.blueprint.origin;
            if p.x.abs().max(p.z.abs())
                < terrain::LIMIT - 20 * i32::from(chronicles_build::blueprint::MAX_GRID)
            {
                continue;
            }
            self.index_walls(&b.walk_obstacles());
        }
    }
    pub(crate) fn index_walls(&mut self, walls: &[WalkRect]) {
        for &rect in walls {
            for x in rect.min.x.div_euclid(160)..=rect.max.x.div_euclid(160) {
                for z in rect.min.z.div_euclid(160)..=rect.max.z.div_euclid(160) {
                    self.buckets.entry((x, z)).or_default().push(rect);
                }
            }
        }
    }
    /// Keep the fractional part of each doorstep in bucket coordinates.
    /// A world longitude converted to f32 could lose an entire stair tread.
    pub(super) fn floors(&mut self, p: GroundPoint, bp: &Blueprint, boxes: &[([f32; 4], f32)]) {
        let basis = axis(bp);
        let (tx, tz) = (p.x.div_euclid(160), p.z.div_euclid(160));
        let (ox, oz) = (
            scene_units(p.x.rem_euclid(160)),
            scene_units(p.z.rem_euclid(160)),
        );
        for &(bounds @ [a, b, c, d], height) in boxes {
            let centre = basis.rotate(Vec2::new(a + c, b + d) * 0.5);
            let half = Vec2::new(c - a, d - b) * 0.5;
            let extent = basis.abs() * half.x + basis.perp().abs() * half.y;
            let mut min = centre - extent;
            let mut max = centre + extent;
            if let Some(f) = bp.frontage.as_ref() {
                min = Vec2::splat(f32::INFINITY);
                max = Vec2::splat(f32::NEG_INFINITY);
                let (start, end, edges) = if f.along_z() {
                    (b, d, [a, c])
                } else {
                    (a, c, [b, d])
                };
                for j in start.floor() as i32..=end.ceil() as i32 {
                    let v = (j as f32).clamp(start, end);
                    for u in edges {
                        let p = if f.along_z() {
                            Vec2::new(u, v)
                        } else {
                            Vec2::new(v, u)
                        };
                        let corner = basis.rotate(shape(bp, p));
                        min = min.min(corner);
                        max = max.max(corner);
                    }
                }
            }
            let tiles = |l: f32, h: f32| (l / 16.).floor() as i32..=(h / 16.).floor() as i32;
            for i in tiles(ox + min.x, ox + max.x) {
                for j in tiles(oz + min.y, oz + max.y) {
                    let x = ox - (i * 16) as f32;
                    let z = oz - (j * 16) as f32;
                    self.floors
                        .entry((tx + i, tz + j))
                        .or_default()
                        .push(Floor {
                            origin: Vec2::new(x, z),
                            inverse: inverse_axis(basis),
                            frontage: bp.frontage.as_deref().copied(),
                            bounds,
                            height,
                        });
                }
            }
        }
    }
    pub fn floor(&self, g: IVec2, x: f32, z: f32) -> Option<f32> {
        let floors = self.floors.get(&(g.x.div_euclid(16), g.y.div_euclid(16)))?;
        let u = g.x.rem_euclid(16) as f32 + (x - x.floor());
        let v = g.y.rem_euclid(16) as f32 + (z - z.floor());
        floors.iter().find_map(|f| {
            let q = f.inverse.rotate(Vec2::new(u, v) - f.origin);
            let q = f
                .frontage
                .as_ref()
                .map_or(q, |m| Vec2::from_array(m.map(q.x, q.y, true)));
            let [a, b, c, d] = f.bounds;
            (q.x >= a && q.x <= c && q.y >= b && q.y <= d).then_some(f.height)
        })
    }
    pub fn blocks(&self, from: GroundPoint, to: GroundPoint) -> bool {
        if self.buckets.is_empty() {
            return false;
        }
        let hits = |p: GroundPoint| {
            self.buckets
                .get(&(p.x.div_euclid(160), p.z.div_euclid(160)))
                .is_some_and(|rects| rects.iter().any(|r| r.contains(p) && !r.contains(from)))
        };
        hits(to)
            || from.x != to.x
                && from.z != to.z
                && (hits(GroundPoint { x: to.x, z: from.z })
                    || hits(GroundPoint { x: from.x, z: to.z }))
    }
}
