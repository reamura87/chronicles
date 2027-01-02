//! A yard can support one bundle per day, shared by two heads per fibre.
//! No daily scan: only the keeper's completed visit advances a fed day.
use super::*;
use crate::wildlife::Species;
use chronicles_core::farm::Crop;
use chronicles_ids::AnimalId;

const STOCK: [Species; 2] = [Species::Chicken, Species::Goat];
const DAM: u8 = u8::MAX;
const SIRE: u8 = DAM - 1;
const FIRST_BORN: u8 = SIRE - 1;
// Keep the lower half of the ordinal space for wild spawns.
const LAST_BORN: u8 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Family {
    sire: bool,
    /// Remaining fed days before hatching or kidding.
    due: u8,
    /// Zero until the first birth. Never reuse a fallen animal's ID.
    offspring: u8,
    age: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pasture {
    pub at: GroundPoint,
    pub fodder: u32,
    pub ready: Option<u64>,
    #[serde(default)]
    pub rails: u8,
    /// Early saves reserved just the trough. Choose a full site before fencing.
    #[serde(default)]
    pub plotted: bool,
    #[serde(default)]
    families: [Family; 2],
}

#[derive(Debug, Clone, Copy)]
pub struct Domestic {
    pub id: AnimalId,
    pub species: Species,
    pub male: bool,
    pub age: u8,
    pub maturity: u8,
    pub stall: usize,
}

impl Domestic {
    pub fn adult(self) -> bool {
        self.age >= self.maturity
    }
}

fn id(building: u64, species: Species, slot: u8) -> AnimalId {
    species.slot([(building >> 24) as i32, building as i32], slot)
}

// The same compressed growing season as the fields. Hatching takes a
// feeding cycle, kidding a grain season. Maturity takes two such stages.
fn term(kind: usize) -> u8 {
    if kind == 0 {
        1
    } else {
        Crop::Grain.hours().div_ceil(24) as u8
    }
}

impl Pasture {
    pub const SIDES: u8 = 4;
    /// Half the fenced plot in decimetres, including the post line.
    pub const HALF: i32 = 25;

    pub(super) fn new(at: GroundPoint) -> Self {
        Self {
            at,
            fodder: 0,
            ready: None,
            rails: 0,
            plotted: true,
            families: Default::default(),
        }
    }

    pub fn fenced(self) -> bool {
        self.rails == Self::SIDES
    }

    pub fn footprint(self) -> chronicles_core::WalkRect {
        let point = |d| GroundPoint {
            x: self.at.x.saturating_add(d),
            z: self.at.z.saturating_add(d),
        };
        chronicles_core::WalkRect {
            min: point(-Self::HALF),
            max: point(Self::HALF),
        }
    }

    pub fn wood(self) -> Load {
        Load {
            wood: u32::from(Self::SIDES.saturating_sub(self.rails)),
            ..Load::default()
        }
    }

    /// A full nursery needs one paid day plus the following day's reserve.
    /// Accept whole bundles, including the last partial bundle of headroom.
    pub fn wants_feed(self, tick: u64) -> bool {
        self.ready.is_none()
            || self.fenced()
                && self.ready.is_some_and(|t| tick < t)
                && self.fodder < 2 * Loose::Fibre.yields().fibre
    }

    pub fn pending(self) -> [u8; 2] {
        self.families.map(|f| f.due)
    }

    /// These two IDs were already present in saves before fenced yards.
    pub fn animals(building: u64) -> [(Species, AnimalId); 2] {
        STOCK.map(|s| (s, id(building, s, DAM)))
    }

    pub fn residents(self, building: u64) -> impl Iterator<Item = Domestic> {
        STOCK
            .into_iter()
            .enumerate()
            .flat_map(move |(kind, species)| {
                let line = self.families[kind];
                let maturity = 2 * term(kind);
                [DAM, if line.sire { SIRE } else { 0 }, line.offspring]
                    .into_iter()
                    .enumerate()
                    .filter(|&(_, slot)| slot != 0)
                    .map(move |(i, slot)| Domestic {
                        id: id(building, species, slot),
                        species,
                        male: slot == SIRE,
                        age: if slot == line.offspring {
                            line.age
                        } else {
                            maturity
                        },
                        maturity,
                        stall: 2 * i + kind,
                    })
            })
    }

    pub fn valid(self, building: u64) -> bool {
        let bundle = Loose::Fibre.yields().fibre;
        (1..(1u64 << 48)).contains(&building)
            && self.rails <= Self::SIDES
            && (self.plotted || self.rails == 0)
            && self.fodder < if self.fenced() { 3 * bundle } else { bundle }
            && (self.ready.is_some() || self.fodder < bundle)
            && self.families.into_iter().enumerate().all(|(k, f)| {
                if !self.fenced() || !f.sire {
                    return f == Family::default();
                }
                f.due <= term(k)
                    && (f.due == 0 || f.offspring != LAST_BORN)
                    && (f.offspring == 0 && f.age == 0
                        || (LAST_BORN..=FIRST_BORN).contains(&f.offspring) && f.age <= 2 * term(k))
            })
    }

    pub fn ration(self, sim: &SimulationEngine, building: u64) -> u32 {
        let mouths = self
            .residents(building)
            .filter(|a| sim.casualty(a.id).is_none())
            .count() as u32;
        mouths.div_ceil(2)
    }

    /// Collect only from females that were already adult at the start of
    /// this cycle. Incubating eggs never appear in the warehouse.
    pub(super) fn finish_day(&mut self, sim: &SimulationEngine, building: u64) -> Produce {
        let mut out = Produce::default();
        for animal in self.residents(building) {
            if animal.male || sim.casualty(animal.id).is_some() {
                continue;
            }
            let k = animal.stall % 2;
            if animal.adult() {
                if k == 0 {
                    out.eggs += 1;
                } else {
                    out.milk += 1;
                }
            } else {
                self.families[k].age += 1;
            }
        }
        for (k, species) in STOCK.into_iter().enumerate() {
            let alive = |slot| sim.casualty(id(building, species, slot)).is_none();
            let line = &mut self.families[k];
            if line.due != 0 {
                if !alive(DAM) {
                    line.due = 0;
                } else if self.fodder >= Loose::Fibre.yields().fibre {
                    line.due -= 1;
                    if line.due == 0 {
                        line.offspring = if line.offspring == 0 {
                            FIRST_BORN
                        } else {
                            line.offspring - 1
                        };
                        line.age = 0;
                    }
                }
            }
        }
        out
    }

    pub(super) fn start_day(&mut self, sim: &SimulationEngine, building: u64, out: &mut Produce) {
        let bundle = Loose::Fibre.yields().fibre;
        let paired = self.families.map(|f| self.ready.is_some() && f.sire);
        // One-time starter males join an enclosed herd only with a full
        // reserve. A dead parent cannot be replaced by building again.
        if self.fenced() && self.fodder >= bundle + STOCK.len() as u32 {
            for (k, (_, dam)) in Self::animals(building).into_iter().enumerate() {
                if sim.casualty(dam).is_none() {
                    self.families[k].sire = true;
                }
            }
        }
        let ration = self.ration(sim, building);
        if self.fodder < ration {
            self.ready = None;
            return;
        }
        self.fodder -= ration;
        self.ready = Some(sim.tick().saturating_add(u64::from(sim.ticks_per_day())));
        // Reserve enough for the whole enlarged herd before allowing mating.
        if !self.fenced() || self.fodder < bundle {
            return;
        }
        for (k, species) in STOCK.into_iter().enumerate() {
            let alive = |slot| sim.casualty(id(building, species, slot)).is_none();
            let f = &mut self.families[k];
            if !paired[k]
                || !alive(DAM)
                || !alive(SIRE)
                || f.due != 0
                || f.offspring != 0 && (f.offspring <= LAST_BORN || alive(f.offspring))
            {
                continue;
            }
            if k == 0 {
                if out.eggs == 0 {
                    continue;
                }
                out.eggs -= 1;
            }
            f.due = term(k);
        }
    }
}

impl SimulationEngine {
    pub fn pasture(&self, building: u64) -> Option<Pasture> {
        self.wildlife.pastures.get(&building).copied()
    }

    pub fn pastures(&self) -> impl ExactSizeIterator<Item = (u64, Pasture)> + '_ {
        self.wildlife.pastures.iter().map(|(&k, &v)| (k, v))
    }

    pub fn herd_revision(&self) -> u64 {
        self.wildlife.herd_revision
    }

    pub fn herd_alive(&self, building: u64) -> bool {
        self.pasture(building).is_none_or(|pen| {
            pen.residents(building)
                .any(|a| self.casualty(a.id).is_none())
        })
    }

    pub(super) fn record_herd(&mut self, building: u64, pen: Pasture) {
        let prev = self.wildlife.pastures.insert(building, pen);
        if prev.is_none_or(|old| {
            old.families != pen.families
                || old.rails != pen.rails
                || old.ready != pen.ready && pen.residents(building).any(|a| !a.adult())
        }) {
            self.wildlife.herd_revision = self.wildlife.herd_revision.wrapping_add(1);
        }
    }
}
