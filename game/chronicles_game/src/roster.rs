//! Dynamic seeded resident roster and world-specific population persistence.
//!
//! Default gameplay generates a random procedural world (`seed` from clock or
//! `--seed`) populated with many distinct residents (`DEFAULT_PROCEDURAL_NPCS`)
//! drawn from `chronicles_mind::Society`, each with their own home, role,
//! schedule, and lineage — with NO Arthur, Selena, or Luna.
//!
//! Passing `--debug-001` restores the classic three-resident fixture (`Arthur`,
//! `Selena`, `Luna`) used by existing previews and unit tests.
//!
//! A `thread_local!` mirror of the active Bevy `Roster` resource provides fast,
//! race-free indexed lookup across parallel test threads and helper functions.

use super::*;
use chronicles_build::{HousePreset, generate_house};
use chronicles_core::{ResourceAction, WalkArea};
use chronicles_mind::Society;
use chronicles_mind::body::Body;
use chronicles_mind::culture::{CULTURES, CultureKey};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_sim::food::FoodRole;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[cfg(test)]
use std::cell::RefCell;
#[cfg(not(test))]
use std::sync::{OnceLock, RwLock};

/// Default resident count in a freshly generated procedural world
/// (1 player character + 15 autonomous living NPCs).
pub const DEFAULT_PROCEDURAL_NPCS: usize = 16;
pub(super) const LOCAL_CAPACITY: usize = 32;

/// Autonomous daily vocation assigned to each procedural resident.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LifeRole {
    #[default]
    Farmer,
    Merchant,
    Builder,
    Scholar,
    Forager,
    Homemaker,
}

impl LifeRole {
    pub const ALL: [LifeRole; 6] = [
        LifeRole::Farmer,
        LifeRole::Merchant,
        LifeRole::Builder,
        LifeRole::Scholar,
        LifeRole::Forager,
        LifeRole::Homemaker,
    ];

    pub fn label_id(self) -> &'static str {
        match self {
            LifeRole::Farmer => "Petani",
            LifeRole::Merchant => "Pedagang",
            LifeRole::Builder => "Tukang Bangun",
            LifeRole::Scholar => "Cendekia",
            LifeRole::Forager => "Peramu",
            LifeRole::Homemaker => "Pengurus Rumah",
        }
    }

    pub fn food_role(self) -> FoodRole {
        match self {
            LifeRole::Farmer => FoodRole::Farmer,
            LifeRole::Merchant => FoodRole::Vendor,
            _ => FoodRole::Student,
        }
    }
}

/// Persistent identity, role, home, and daily-routine anchors for one resident.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidentEntry {
    pub id: CharacterId,
    pub name: String,
    pub birth_year: i64,
    pub role: LifeRole,
    pub spawn: GroundPoint,
    pub home: GroundPoint,
    pub work_spot: GroundPoint,
    pub hangout_spot: GroundPoint,
    pub waypoints: Vec<GroundPoint>,
    #[serde(default)]
    pub home_building: Option<u64>,
    #[serde(default)]
    pub yard_spot: Option<GroundPoint>,
    #[serde(default)]
    pub routine_spots: Vec<GroundPoint>,
    #[serde(default)]
    pub shift_offset: i8,
}

/// Complete active roster for a world (saved in `saves/world-<seed>.json` for
/// procedural worlds; omitted for classic `--debug-001` saves).
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roster {
    pub procedural: bool,
    pub world_seed: u64,
    pub era: Era,
    pub culture: CultureKey,
    pub entries: Vec<ResidentEntry>,
}

impl Default for Roster {
    fn default() -> Self {
        Self::classic()
    }
}

impl Roster {
    /// Classic three-resident debug fixture (`Arthur`, `Selena`, `Luna`).
    pub fn classic() -> Self {
        let entries = RESIDENTS
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let side_sites = if r.position.x < 10 {
                    needs::WEST
                } else {
                    needs::EAST
                };
                let bed = side_sites[2].position;
                let home = GroundPoint {
                    x: bed.x + [-4, 0, 4][i % 3],
                    z: bed.z,
                };
                let role = match i {
                    1 => LifeRole::Farmer,
                    2 => LifeRole::Merchant,
                    _ => LifeRole::Scholar,
                };
                ResidentEntry {
                    id: CharacterId::from(r.id),
                    name: r.name.to_owned(),
                    birth_year: r.birth_year,
                    role,
                    spawn: r.position,
                    home,
                    work_spot: side_sites[0].position,
                    hangout_spot: side_sites[1].position,
                    waypoints: r.waypoints.to_vec(),
                    home_building: None,
                    yard_spot: None,
                    routine_spots: Vec::new(),
                    shift_offset: 0,
                }
            })
            .collect();
        Self {
            procedural: false,
            world_seed: profile::SEED,
            era: Era::Medieval,
            culture: CultureKey::RiverCurrent,
            entries,
        }
    }

    /// Push this roster into the active lookup mirror (global in live builds, thread-local in tests).
    pub fn activate(&self) {
        set_active(self.clone());
    }

    /// Validate deserialized roster integrity against its `SimulationEngine`.
    pub fn valid(&self, engine: &SimulationEngine) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        let world = engine.world();
        if world.characters.len() != self.entries.len() {
            return false;
        }
        let mut seen = BTreeSet::new();
        for entry in &self.entries {
            if entry.name.trim().is_empty() || !seen.insert(&entry.id) {
                return false;
            }
            if !world.characters.contains_key(&entry.id)
                || world.spatial_state(&entry.id).is_none()
            {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
thread_local! {
    static ACTIVE: RefCell<Roster> = RefCell::new(Roster::classic());
}

#[cfg(not(test))]
fn global_active() -> &'static RwLock<Roster> {
    static ACTIVE: OnceLock<RwLock<Roster>> = OnceLock::new();
    ACTIVE.get_or_init(|| RwLock::new(Roster::classic()))
}

pub(super) fn with_active<R>(f: impl FnOnce(&Roster) -> R) -> R {
    #[cfg(test)]
    {
        ACTIVE.with(|cell| f(&cell.borrow()))
    }
    #[cfg(not(test))]
    {
        let guard = global_active()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&guard)
    }
}

fn set_active(next: Roster) {
    crate::country::enter(next.era, next.culture);
    #[cfg(test)]
    {
        ACTIVE.with(|cell| {
            *cell.borrow_mut() = next;
        });
    }
    #[cfg(not(test))]
    {
        let mut guard = global_active()
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = next;
    }
}

/// Bevy system keeping the active roster mirror in sync with the resource.
pub(super) fn sync_active(roster: Option<Res<Roster>>) {
    if let Some(r) = roster {
        let stale = with_active(|cur| {
            cur.world_seed != r.world_seed
                || cur.procedural != r.procedural
                || cur.era != r.era
                || cur.culture != r.culture
                || cur.entries.len() != r.entries.len()
                || cur.entries.first().map(|e| &e.id) != r.entries.first().map(|e| &e.id)
                || cur.entries.last().map(|e| &e.id) != r.entries.last().map(|e| &e.id)
        });
        if stale {
            set_active(r.clone());
        }
    }
}

pub(super) fn len() -> usize {
    with_active(|r| r.entries.len())
}

pub(super) fn is_procedural() -> bool {
    with_active(|r| r.procedural)
}

pub(super) fn world_seed() -> u64 {
    with_active(|r| r.world_seed)
}

pub(super) fn era() -> Era {
    with_active(|r| r.era)
}

pub(super) fn id(index: usize) -> CharacterId {
    with_active(|r| {
        r.entries
            .get(index)
            .or_else(|| r.entries.first())
            .map(|e| e.id.clone())
            .expect("roster is never empty")
    })
}

pub(super) fn name(index: usize) -> String {
    with_active(|r| {
        r.entries
            .get(index)
            .map_or_else(|| "?".to_owned(), |e| e.name.clone())
    })
}

pub(super) fn home(index: usize) -> GroundPoint {
    with_active(|r| {
        r.entries
            .get(index)
            .map_or(GroundPoint { x: 0, z: 0 }, |e| e.home)
    })
}

pub(super) fn entry(index: usize) -> ResidentEntry {
    with_active(|r| {
        r.entries
            .get(index)
            .cloned()
            .unwrap_or_else(|| r.entries[0].clone())
    })
}

pub(super) fn index_of(character: &CharacterId) -> Option<usize> {
    with_active(|r| r.entries.iter().position(|e| &e.id == character))
}

pub(super) fn vendor_index() -> Option<usize> {
    with_active(|r| {
        r.entries
            .iter()
            .position(|e| e.role == LifeRole::Merchant)
            .or_else(|| (!r.procedural && r.entries.len() > 2).then_some(2))
    })
}

/// Deterministic mixer helper for world population generation.
fn mix(seed: u64, a: u64, salt: u64) -> u64 {
    let mut v = seed
        ^ a.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}

/// Find the closest open decimetre ground point around `center` staying at least `min_sep` away from `taken`.
fn nearest_open_min(
    area: &WalkArea,
    center: GroundPoint,
    taken: &BTreeSet<(i32, i32)>,
    min_sep: i32,
) -> GroundPoint {
    let free = |p: GroundPoint| {
        area.open(p)
            && !taken
                .iter()
                .any(|&(tx, tz)| (tx - p.x).abs().max((tz - p.z).abs()) < min_sep)
    };
    if free(center) {
        return center;
    }
    for radius in (4..=84).step_by(4) {
        for dx in [-radius, 0, radius] {
            for dz in [-radius, 0, radius] {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let cand = GroundPoint {
                    x: center.x + dx,
                    z: center.z + dz,
                };
                if free(cand) {
                    return cand;
                }
            }
        }
    }
    for dx in (-24..=24).step_by(4) {
        for dz in (-24..=24).step_by(4) {
            let cand = GroundPoint {
                x: center.x + dx,
                z: center.z + dz,
            };
            if area.open(cand) {
                return cand;
            }
        }
    }
    center
}

fn shift_for_role(role: LifeRole, seed: u64, idx: usize) -> i8 {
    let jitter = (mix(seed, idx as u64, 19) % 2) as i8;
    match role {
        LifeRole::Farmer => -2 + jitter,
        LifeRole::Forager => -2 + jitter,
        LifeRole::Builder => -1 + jitter,
        LifeRole::Homemaker => -1 + jitter,
        LifeRole::Merchant => jitter,
        LifeRole::Scholar => 1 + jitter,
    }
}

/// Choose distinct personal work, errand, and social spots spread across the valley.
fn spots_for_role(
    role: LifeRole,
    area: &WalkArea,
    yard_points: &[GroundPoint],
    seed: u64,
    idx: usize,
    taken: &mut BTreeSet<(i32, i32)>,
) -> (GroundPoint, GroundPoint, Vec<GroundPoint>) {
    let jx = |salt: u64, span: i32| ((mix(seed, idx as u64, salt) % (span as u64 * 2 + 1)) as i32) - span;
    let pick_spot = |raw: GroundPoint, taken: &mut BTreeSet<(i32, i32)>| {
        let clamped = GroundPoint {
            x: raw.x.clamp(-160, 160),
            z: raw.z.clamp(-150, 120),
        };
        let mut p = nearest_open_min(area, clamped, taken, 16);
        if area.route(GroundPoint { x: 0, z: 0 }, p, 24).is_none() {
            let closer = GroundPoint {
                x: p.x / 2,
                z: p.z / 2,
            };
            p = nearest_open_min(area, closer, taken, 12);
        }
        taken.insert((p.x, p.z));
        p
    };

    let raw_work = match role {
        LifeRole::Farmer => GroundPoint {
            x: 68 + jx(31, 46),
            z: -10 + jx(37, 46),
        },
        LifeRole::Merchant => {
            if idx == 2 {
                needs::WEST[0].position
            } else {
                GroundPoint {
                    x: -18 + jx(31, 52),
                    z: 22 + jx(37, 40),
                }
            }
        }
        LifeRole::Builder => GroundPoint {
            x: -20 + jx(31, 90),
            z: -95 + jx(37, 45),
        },
        LifeRole::Scholar => GroundPoint {
            x: 25 + jx(31, 75),
            z: 55 + jx(37, 50),
        },
        LifeRole::Forager => GroundPoint {
            x: -115 + jx(31, 60),
            z: 18 + jx(37, 65),
        },
        LifeRole::Homemaker => yard_points
            .get(idx % yard_points.len().max(1))
            .map(|p| GroundPoint {
                x: p.x + jx(31, 18),
                z: p.z + jx(37, 18),
            })
            .unwrap_or(GroundPoint {
                x: jx(31, 60),
                z: 40 + jx(37, 40),
            }),
    };
    let work_spot = pick_spot(raw_work, taken);

    let quadrant = (mix(seed, idx as u64, 59) as usize + idx) % 6;
    let raw_hangout = match quadrant {
        0 => GroundPoint { x: -55 + jx(61, 32), z: 24 + jx(67, 28) },
        1 => GroundPoint { x: 64 + jx(61, 32), z: 16 + jx(67, 28) },
        2 => GroundPoint { x: -92 + jx(61, 35), z: -28 + jx(67, 28) },
        3 => GroundPoint { x: 88 + jx(61, 35), z: -55 + jx(67, 28) },
        4 => GroundPoint { x: -16 + jx(61, 40), z: 88 + jx(67, 28) },
        _ => GroundPoint { x: 18 + jx(61, 45), z: -102 + jx(67, 28) },
    };
    let hangout_spot = pick_spot(raw_hangout, taken);

    // Three additional personal waypoints spread widely so every NPC has an individual path.
    let mut routine_spots = Vec::with_capacity(3);
    for leg in 0..3_u64 {
        let angle_idx = (idx as u64 + leg * 3 + mix(seed, idx as u64, 101 + leg)) % 8;
        let radius = 65 + (mix(seed, idx as u64, 131 + leg) % 95) as i32;
        let (dx, dz) = match angle_idx {
            0 => (radius, 0),
            1 => (radius * 7 / 10, radius * 7 / 10),
            2 => (0, radius),
            3 => (-radius * 7 / 10, radius * 7 / 10),
            4 => (-radius, 0),
            5 => (-radius * 7 / 10, -radius * 7 / 10),
            6 => (0, -radius),
            _ => (radius * 7 / 10, -radius * 7 / 10),
        };
        let raw = GroundPoint {
            x: dx + jx(151 + leg, 24),
            z: dz + jx(171 + leg, 24),
        };
        routine_spots.push(pick_spot(raw, taken));
    }
    (work_spot, hangout_spot, routine_spots)
}

fn claim_home_tile(
    slots: &[GroundPoint],
    area: &WalkArea,
    taken: &mut BTreeSet<(i32, i32)>,
) -> GroundPoint {
    for &pt in slots {
        let free = area.open(pt)
            && !taken
                .iter()
                .any(|&(tx, tz)| (tx - pt.x).abs().max((tz - pt.z).abs()) < 10);
        if free {
            taken.insert((pt.x, pt.z));
            return pt;
        }
    }
    let fallback = slots.first().copied().unwrap_or(GroundPoint { x: 0, z: 0 });
    let picked = nearest_open_min(area, fallback, taken, 10);
    taken.insert((picked.x, picked.z));
    picked
}

/// Deterministic river-terrace building candidate origins (in decimetres).
/// For procedural worlds, houses fan organically along Hub 0's flat river
/// terrace first and then onto outer tributary/confluence settlement terraces.
pub(super) fn village_candidate_origins(seed: u64) -> Vec<(GroundPoint, HousePreset)> {
    use std::f32::consts::TAU;
    let presets = [
        HousePreset::FamilyHome,
        HousePreset::Cottage,
        HousePreset::ScholarHome,
        HousePreset::VillageHall,
        HousePreset::Cottage,
        HousePreset::FamilyHome,
        HousePreset::Cottage,
        HousePreset::FamilyHome,
    ];
    let mut out = Vec::with_capacity(28);
    let gw = crate::geology::GeoWorld::for_seed(seed);
    if !gw.settlements().is_empty() && !terrain::Region(seed).is_classic() {
        let mut idx = 0_usize;
        for (s_idx, site) in gw.settlements().iter().enumerate() {
            let away = (site.center - site.river_point).normalize_or(Vec2::X);
            let along = Vec2::new(-away.y, away.x);
            let slots: &[(f32, f32)] = if s_idx == 0 {
                // Main starting village: spread along the flat riverfront terrace around (0, 0).
                &[
                    (0.0, -14.0),
                    (0.0, 14.0),
                    (11.0, -11.0),
                    (11.0, 11.0),
                    (14.0, 0.0),
                    (-6.0, -18.0),
                    (-6.0, 18.0),
                    (16.0, -18.0),
                    (16.0, 18.0),
                    (22.0, 0.0),
                ]
            } else {
                // Outer tributary settlements: compact hamlet on the dry terrace beside each branch.
                &[
                    (0.0, 0.0),
                    (6.0, -9.0),
                    (6.0, 9.0),
                    (11.0, 0.0),
                    (-3.0, -11.0),
                    (-3.0, 11.0),
                ]
            };
            for &(back, side) in slots {
                let jitter_b = (mix(seed, idx as u64, 311) as f32 / u64::MAX as f32 - 0.5) * 3.0;
                let jitter_s = (mix(seed, idx as u64, 317) as f32 / u64::MAX as f32 - 0.5) * 3.0;
                let pt = site.center + away * (back + jitter_b) + along * (side + jitter_s);
                let gx = pt.x.round() as i32 * 10;
                let gz = pt.y.round() as i32 * 10;
                let preset = presets[(idx + (mix(seed, idx as u64, 331) as usize % 3)) % presets.len()];
                out.push((GroundPoint { x: gx, z: gz }, preset));
                idx += 1;
            }
        }
        return out;
    }
    let base_angle = (mix(seed, 7, 303) as f32 / u64::MAX as f32) * TAU;
    for ring in 0..3_usize {
        let count = 8_usize;
        let ring_r = match ring {
            0 => 17.0,
            1 => 27.0,
            _ => 38.0,
        };
        let ring_twist = base_angle + ring as f32 * 0.42;
        for i in 0..count {
            let k = (ring * count + i) as u64;
            let jitter_a = (mix(seed, k, 311) as f32 / u64::MAX as f32 - 0.5) * 0.36;
            let jitter_r = (mix(seed, k, 317) as f32 / u64::MAX as f32 - 0.5) * 6.0;
            let angle = ring_twist + (i as f32 / count as f32) * TAU + jitter_a;
            let r = (ring_r + jitter_r).clamp(13.0, 48.0);
            let gx = (angle.cos() * r).round() as i32 * 10;
            let gz = (angle.sin() * r).round() as i32 * 10;
            let preset = presets[(i + ring * 2 + (mix(seed, k, 331) as usize % 3)) % presets.len()];
            out.push((GroundPoint { x: gx, z: gz }, preset));
        }
    }
    out
}

/// Customizable options passed from World Creation or CLI flags.
#[derive(Clone, Debug)]
pub(super) struct WorldOptions {
    pub seed: u64,
    pub era: Era,
    pub culture: Option<CultureKey>,
    pub resident_count: usize,
    pub player_name: Option<String>,
    pub player_male: Option<bool>,
    /// A whole town instead of a few houses.
    pub city: bool,
}

/// Build an entire deterministic procedural world from `seed` (defaulting to
/// `Era::Paleolithic` with prehistoric huts and clothing).
pub(super) fn build_procedural_world(
    seed: u64,
    count: usize,
) -> (
    Roster,
    SimulationEngine,
    direct::Control,
    build::Village,
    folk::Folk,
) {
    build_procedural_world_with_options(WorldOptions {
        seed,
        era: Era::Paleolithic,
        culture: None,
        resident_count: count,
        player_name: None,
        player_male: None,
        city: false,
    })
}

/// Build a deterministic procedural world honoring explicit World Creation choices:
/// - `opts.era` and `opts.culture` (auto-selected from `seed` when `None`),
/// - Up to 7 completed era-authentic procedural houses across all valley quadrants,
/// - `opts.resident_count` living adult residents drawn from `Society` (no Arthur/Selena/Luna!),
/// - Optional custom player name & sex mapped onto resident `0`,
/// - World starts at 07:00 clear morning with distinct homes, yards, schedules, and itineraries.
pub(super) fn build_procedural_world_with_options(
    opts: WorldOptions,
) -> (
    Roster,
    SimulationEngine,
    direct::Control,
    build::Village,
    folk::Folk,
) {
    let seed = opts.seed;
    let solo = opts.resident_count == 1;
    let target = if solo {1} else {opts.resident_count.clamp(4, 24)};
    let era = opts.era;
    let culture = opts
        .culture
        .unwrap_or_else(|| CULTURES[(mix(seed, 2, 13) as usize) % CULTURES.len()].key);

    // Activate procedural roster metadata before building Control & checking site_clear
    // so debug clock-house / market-stall obstacles are excluded immediately.
    set_active(Roster {
        procedural: true,
        world_seed: seed,
        era,
        culture,
        entries: Vec::new(),
    });

    let mut control = direct::Control::default();
    let mut village = build::Village::default();

    // Place up to 7 completed procedural houses organically clustered around the hearth.
    let mut homes: Vec<(u64, Vec<GroundPoint>, Option<GroundPoint>)> = Vec::new();
    for (idx, (origin, preset)) in village_candidate_origins(seed).into_iter().enumerate() {
        if solo || opts.city || homes.len() >= 7 {
            break;
        }
        let bp = generate_house(
            mix(seed, idx as u64, 99),
            era,
            culture,
            origin,
            preset,
        );
        if build::clear_plot(&bp, &mut control, &village)
            && let Ok(bid) = village.ledger.start_construction(bp)
            && let Some(rec) = village.ledger.buildings.get_mut(&bid)
        {
            rec.progress = 1.0;
            let inner = rec.blueprint.interior_walk_points();
            if !inner.is_empty() {
                homes.push((bid.0, inner, rec.blueprint.porch_or_yard_point()));
            }
        }
    }
    if opts.city {
        build::town::found(&mut control, &mut village, seed, era, culture);
        for (id, rec) in village.ledger.buildings.iter().take(target.max(8)) {
            let inner = rec.blueprint.interior_walk_points();
            if !inner.is_empty() {
                homes.push((id.0, inner, rec.blueprint.porch_or_yard_point()));
            }
        }
    }
    build::rebuild_walk_area(&mut control, &village);
    let yard_points: Vec<GroundPoint> = homes
        .iter()
        .filter_map(|(_, _, y)| *y)
        .collect();

    // Generate the full 40-person mind society and settle 5 days of history.
    let mut society = if solo { Society::solitary(seed, era, culture, Lang::Id) }
        else { Society::generate(seed, era, culture, 40, Lang::Id) };
    society.seat = crate::realm::read(seed).filter(|_| opts.city).map(|r| r.standing);
    for _ in 0..if solo {0} else {5} {
        society.tick_day();
    }

    let today = society.date;
    let mut candidates: Vec<usize> = (0..society.people.len())
        .filter(|&k| {
            let p = &society.people[k];
            p.alive() && !p.is_player && (18..=72).contains(&p.age(today))
        })
        .collect();
    // Deterministically shuffle candidates so two seeds produce totally distinct rosters.
    candidates.sort_by_key(|&k| mix(seed, k as u64, 53));
    // Whoever is played is a man or a woman of this village from the start,
    // with the family that they have.
    let sex = opts.player_male.map(|male| {
        if male { chronicles_mind::soul::Sex::Male } else { chronicles_mind::soul::Sex::Female }
    });
    if let Some(at) = candidates.iter().position(|&k| Some(society.people[k].sex) == sex) {
        candidates[..=at].rotate_right(1);
    }
    let spare = candidates.split_off(target.min(candidates.len()));
    // At least two in five have nobody yet, men and women. Those who make
    // room for them have a wife or a husband who does not live here either.
    let single = |society: &Society, k: usize| {
        let p = &society.people[k];
        p.spouse.is_none() && p.age(today) <= 45
    };
    let mut free: Vec<usize> = spare.iter().copied().filter(|&k| single(&society, k)).collect();
    let want = target * 2 / 5;
    for sex in [chronicles_mind::soul::Sex::Female, chronicles_mind::soul::Sex::Male] {
        loop {
            let of = |k: usize| society.people[k].sex == sex;
            let has = candidates.iter().skip(1).filter(|&&k| single(&society, k) && of(k)).count();
            let Some(at) = free.iter().position(|&k| of(k)).filter(|_| has < want.div_ceil(2)) else {
                break;
            };
            let here = |id: &CharacterId| candidates.iter().any(|&k| society.people[k].id == *id);
            let gives = (1..candidates.len()).rev().find(|&i| {
                let p = &society.people[candidates[i]];
                p.spouse.as_ref().is_some_and(|s| !here(s))
            });
            let gives = gives.or_else(|| (1..candidates.len()).rev().find(|&i| !single(&society, candidates[i])));
            let Some(i) = gives else { break };
            candidates[i] = free.remove(at);
        }
        // A place with too few of them: some never married at all.
        for i in 1..candidates.len() {
            let k = candidates[i];
            let of = |k: usize| society.people[k].sex == sex;
            if candidates.iter().skip(1).filter(|&&k| single(&society, k) && of(k)).count() >= 2 {
                break;
            }
            let p = &society.people[k];
            let apart = p.spouse.as_ref().is_some_and(|s| !candidates.iter().any(|&k| society.people[k].id == *s));
            if of(k) && apart && p.age(today) <= 45 {
                let id = p.id.clone();
                chronicles_mind::tie::unwed(&mut society, &id);
            }
        }
        // Or somebody of the neighbourhood who never did moves in.
        for &k in &spare {
            let of = |k: usize| society.people[k].sex == sex;
            let here = |id: &CharacterId| candidates.iter().any(|&k| society.people[k].id == *id);
            if candidates.iter().skip(1).filter(|&&k| single(&society, k) && of(k)).count() >= 2 {
                break;
            }
            let p = &society.people[k];
            let fits = of(k) && p.age(today) <= 45 && !candidates.contains(&k);
            if !fits || p.spouse.as_ref().is_some_and(here) {
                continue;
            }
            let Some(i) = (1..candidates.len()).rev().find(|&i| !single(&society, candidates[i])) else {
                break;
            };
            let id = p.id.clone();
            chronicles_mind::tie::unwed(&mut society, &id);
            candidates[i] = k;
        }
    }

    // A town has those who rule it, and they live in its castle.
    let ruled = opts.city && era > Era::Paleolithic;
    let noble = |s: &chronicles_mind::society::Society, k: usize| -> u8 {
        use chronicles_mind::soul::Rank;
        let p = &s.people[k];
        let wed = p.spouse.as_ref().and_then(|id| s.get(id)).map(|p| p.rank);
        match p.rank {
            Rank::Sovereign => 3,
            _ if wed == Some(Rank::Sovereign) => 2,
            Rank::Noble => 1,
            _ => 0,
        }
    };
    if ruled {
        let mut court: Vec<usize> = (0..society.people.len())
            .filter(|&k| {
                let p = &society.people[k];
                let grown = p.alive() && !p.is_player && p.age(today) >= 18;
                grown && noble(&society, k) > 0
            })
            .collect();
        court.sort_by_key(|&k| (3 - noble(&society, k), mix(seed, k as u64, 57)));
        court.truncate(5);
        candidates.retain(|k| !court.contains(k));
        // After the player and the two everybody needs.
        let at = candidates.len().min(3);
        candidates.splice(at..at, court);
        candidates.truncate(target);
    }
    let keep = village
        .ledger
        .buildings
        .iter()
        .find(|(_, r)| ruled && r.blueprint.purpose == chronicles_build::Purpose::Keep)
        .map(|(id, r)| {
            let bp = &r.blueprint;
            (id.0, bp.interior_walk_points(), bp.porch_or_yard_point())
        })
        .filter(|k| !k.1.is_empty());

    // Ensure healthy starting body and clear lingering storm/illness activity on spawn.
    for &k in &candidates {
        let p = &mut society.people[k];
        p.body = Body::of(0.);
        if matches!(
            p.doing,
            chronicles_mind::person::Activity::Ail
                | chronicles_mind::person::Activity::Shelter
                | chronicles_mind::person::Activity::Flee
                | chronicles_mind::person::Activity::Nurse
        ) {
            p.doing = chronicles_mind::person::Activity::Leisure;
        }
    }

    // Apply custom player name & sex onto resident 0 so body, voice, and mind stay aligned.
    if let Some(&first_k) = candidates.first() {
        if let Some(sex) = sex {
            let id = society.people[first_k].id.clone();
            society.set_sex(&id, sex);
        }
        let p = &mut society.people[first_k];
        if let Some(custom_name) = opts.player_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            p.name = sanitize_ascii(custom_name, 0);
        }
    }

    // Seed gentle neighbor familiarity among residents sharing or bordering homes
    // so autonomous NPC-to-NPC conversations feel lively right from morning.
    let house_count = homes.len().max(1);
    let cand_ids: Vec<CharacterId> = candidates
        .iter()
        .map(|&k| society.people[k].id.clone())
        .collect();
    for i in 0..cand_ids.len() {
        let next = (i + 1) % cand_ids.len();
        for j in 0..cand_ids.len() {
            if i == j {
                continue;
            }
            if j == next || i % house_count == j % house_count {
                let (a, b) = (cand_ids[i].clone(), cand_ids[j].clone());
                if let Some(pa) = society.get_mut(&a) {
                    let bond = pa.bond(&b);
                    bond.familiarity = bond.familiarity.max(0.45);
                    bond.affection = bond.affection.max(0.20);
                }
            }
        }
    }

    let start_date = GameDate::new(era.anchor_year(), today.month, today.day)
        .unwrap_or_else(|_| GameDate::new(2026, 1, 1).expect("valid fallback date"));
    // Start the procedural village at 07:00 clear morning instead of midnight (00:00).
    let mut engine = SimulationEngine::new(start_date, seed, 24);
    // A town is shown when the mist of the morning is gone.
    for _ in 0..if opts.city { 11 } else { 7 } {
        let _ = engine.advance();
    }
    engine.rescale_day(DAY).expect("valid day rescale");

    let mut entries = Vec::with_capacity(candidates.len());
    let mut minds = Vec::with_capacity(candidates.len());
    let mut taken_homes = BTreeSet::new();
    let mut taken_spawns = BTreeSet::new();
    let mut taken_spots = BTreeSet::new();

    for (idx, &k) in candidates.iter().enumerate() {
        let p = &society.people[k];
        let char_id = CharacterId::from(format!("npc_{seed:x}_{idx:02}"));
        let role = match idx {
            0 => LifeRole::Scholar,
            1 => LifeRole::Farmer,
            2 => LifeRole::Merchant,
            _ => LifeRole::ALL[(mix(seed, idx as u64, 71) as usize) % LifeRole::ALL.len()],
        };
        let shift_offset = shift_for_role(role, seed, idx);
        let (home_building, home_spot, yard_spot) = if !homes.is_empty() {
            let court = keep.as_ref().filter(|_| idx > 0 && noble(&society, k) > 0);
            let (bid, inner, yard) = court.unwrap_or(&homes[idx % homes.len()]);
            let home_tile = claim_home_tile(inner, &control.area, &mut taken_homes);
            let yard_tile = yard.map(|y| {
                let offset = GroundPoint {
                    x: y.x + ((idx / homes.len()) as i32) * 12,
                    z: y.z,
                };
                nearest_open_min(&control.area, offset, &BTreeSet::new(), 10)
            });
            (Some(*bid), home_tile, yard_tile)
        } else {
            let fallback = if idx % 2 == 0 {
                needs::WEST[2].position
            } else {
                needs::EAST[2].position
            };
            let home_tile = nearest_open_min(&control.area, fallback, &taken_homes, 10);
            taken_homes.insert((home_tile.x, home_tile.z));
            (None, home_tile, None)
        };

        let (work_spot, hangout_spot, routine_spots) =
            spots_for_role(role, &control.area, &yard_points, seed, idx, &mut taken_spots);

        // Start player at plaza center; spread every NPC around their own morning spot.
        let raw_spawn = if solo {
            crate::first_night::spawn(&mut control, seed)
        } else if idx == 0 {
            GroundPoint { x: 0, z: 0 }
        } else if idx == 2 && role == LifeRole::Merchant {
            needs::WEST[0].position
        } else {
            match idx % 3 {
                0 => work_spot,
                1 => yard_spot.unwrap_or(hangout_spot),
                _ => routine_spots.first().copied().unwrap_or(work_spot),
            }
        };
        let spawn = nearest_open_min(&control.area, raw_spawn, &taken_spawns, 14);
        taken_spawns.insert((spawn.x, spawn.z));

        let birth_year = start_date.year - i64::from(p.age(today)).max(18);
        let mut safe_name = sanitize_ascii(&p.name, idx);
        if ruled && idx > 0 {
            let male = p.sex == chronicles_mind::soul::Sex::Male;
            let seat = society.seat.map(|s| s.ruler(era, male).id);
            let title = match (noble(&society, k), era == Era::Classical) {
                (2.., _) if seat.is_some() => [seat.unwrap_or_default(); 2],
                (2.., false) => ["Ratu", "Raja"],
                (2.., true) => ["Permaisuri", "Kaisar"],
                (1, false) => ["Lady", "Lord"],
                (1, true) => ["Domina", "Senator"],
                _ => ["", ""],
            }[usize::from(male)];
            safe_name = format!("{title} {safe_name}").trim().to_owned();
        }

        engine
            .execute(SimulationCommand::AddCharacter(Character {
                id: char_id.clone(),
                name: safe_name.clone(),
                birth_date: GameDate::new(birth_year, 1, 1).expect("valid birth date"),
                home_village: None,
            }))
            .expect("procedural resident valid");
        engine
            .execute(SimulationCommand::PlaceCharacter {
                character: char_id.clone(),
                position: spawn,
            })
            .expect("unique open spawn");

        let mind_id = p.id.clone();
        minds.push(mind_id);
        entries.push(ResidentEntry {
            id: char_id,
            name: safe_name,
            birth_year,
            role,
            spawn,
            home: home_spot,
            work_spot,
            hangout_spot,
            waypoints: Vec::new(),
            home_building,
            yard_spot,
            routine_spots,
            shift_offset,
        });
    }

    let roster = Roster {
        procedural: true,
        world_seed: seed,
        era,
        culture,
        entries,
    };
    roster.activate();

    // Initialize wallets, vendor food stall, public supplies, and mild varied needs.
    if solo {
        engine.execute(SimulationCommand::SetBiologicalNeedLevel {
            character: roster.entries[0].id.clone(),
            kind: chronicles_core::BiologicalNeedKind::Food,
            level: 68,
        }).expect("first-night player");
    } else {
        needs::start(&mut engine, true);
    }
    let folk = folk::Folk::from_procedural(society, minds);
    (roster, engine, control, village, folk)
}

/// Spawn one additional living NPC from the village society into the active
/// procedural world and record them in `Roster` (saved on `F5`).
pub(super) fn add_new_npc(
    roster: &mut Roster,
    engine: &mut SimulationEngine,
    folk: &mut folk::Folk,
    control: &direct::Control,
    village: &build::Village,
) -> Result<String, &'static str> {
    if !roster.procedural {
        return Err("Mode --debug-001 memakai 3 warga tetap");
    }
    if roster.entries.len() >= LOCAL_CAPACITY {
        return Err("Populasi lokal sudah penuh (32 warga)");
    }
    let existing: BTreeSet<_> = folk.minds_slice().iter().cloned().collect();
    let today = folk.society.date;
    let Some(person_idx) = folk
        .society
        .people
        .iter()
        .position(|p| p.alive() && !p.is_player && p.age(today) >= 18 && !existing.contains(&p.id))
    else {
        return Err("Semua warga dewasa desa sudah hadir di peta");
    };
    {
        let p = &mut folk.society.people[person_idx];
        p.body = Body::of(0.);
        if matches!(
            p.doing,
            chronicles_mind::person::Activity::Ail
                | chronicles_mind::person::Activity::Shelter
                | chronicles_mind::person::Activity::Flee
                | chronicles_mind::person::Activity::Nurse
        ) {
            p.doing = chronicles_mind::person::Activity::Leisure;
        }
    }
    let person = &folk.society.people[person_idx];

    let idx = roster.entries.len();
    let char_id = CharacterId::from(format!("npc_{:x}_{idx:02}", roster.world_seed));
    let safe_name = sanitize_ascii(&person.name, idx);
    let birth_year = engine.date().year - i64::from(person.age(today)).max(18);
    let role = LifeRole::ALL[(mix(roster.world_seed, idx as u64, 83) as usize) % LifeRole::ALL.len()];
    let shift_offset = shift_for_role(role, roster.world_seed, idx);

    let mut taken_spawns = BTreeSet::new();
    let mut taken_homes = BTreeSet::new();
    let mut taken_spots = BTreeSet::new();
    for e in &roster.entries {
        if let Some(st) = engine.world().spatial_state(&e.id) {
            let p = st.position();
            taken_spawns.insert((p.x, p.z));
        }
        taken_homes.insert((e.home.x, e.home.z));
        taken_spots.insert((e.work_spot.x, e.work_spot.z));
        taken_spots.insert((e.hangout_spot.x, e.hangout_spot.z));
        for rp in &e.routine_spots {
            taken_spots.insert((rp.x, rp.z));
        }
    }
    let houses = village.ledger.completed_home_slots();
    let (home_building, home_spot, yard_spot) = if !houses.is_empty() {
        let (bid, inner, yard) = &houses[idx % houses.len()];
        let home_tile = claim_home_tile(inner, &control.area, &mut taken_homes);
        let yard_tile = yard.map(|y| {
            nearest_open_min(
                &control.area,
                GroundPoint {
                    x: y.x + ((idx / houses.len()) as i32) * 12,
                    z: y.z,
                },
                &BTreeSet::new(),
                10,
            )
        });
        (Some(bid.0), home_tile, yard_tile)
    } else {
        let fallback = nearest_open_min(&control.area, needs::WEST[2].position, &taken_homes, 10);
        (None, fallback, None)
    };
    let yard_points: Vec<GroundPoint> = houses.iter().filter_map(|(_, _, y)| *y).collect();
    let (work_spot, hangout_spot, routine_spots) = spots_for_role(
        role,
        &control.area,
        &yard_points,
        roster.world_seed,
        idx,
        &mut taken_spots,
    );
    let raw_spawn = yard_spot.unwrap_or(work_spot);
    let spawn = nearest_open_min(&control.area, raw_spawn, &taken_spawns, 12);
    let mind_id = person.id.clone();

    engine
        .execute(SimulationCommand::AddCharacter(Character {
            id: char_id.clone(),
            name: safe_name.clone(),
            birth_date: GameDate::new(birth_year, 1, 1).expect("valid birth date"),
            home_village: None,
        }))
        .map_err(|_| "Gagal menambah warga")?;
    engine
        .execute(SimulationCommand::PlaceCharacter {
            character: char_id.clone(),
            position: spawn,
        })
        .map_err(|_| "Posisi warga tidak valid")?;
    needs::order(
        engine,
        ResourceAction::OpenWallet {
            character: char_id.clone(),
            balance: 5,
        },
    );

    folk.add_mind(mind_id);
    roster.entries.push(ResidentEntry {
        id: char_id,
        name: safe_name.clone(),
        birth_year,
        role,
        spawn,
        home: home_spot,
        work_spot,
        hangout_spot,
        waypoints: Vec::new(),
        home_building,
        yard_spot,
        routine_spots,
        shift_offset,
    });
    roster.activate();
    Ok(format!(
        "Warga baru hadir: {safe_name} ({}). F5 untuk simpan.",
        role.label_id()
    ))
}

/// Somebody from elsewhere, with a mind of their own already, comes to live
/// at `at` by the fire at `fire`. They have no house and no coins.
pub(super) fn join(
    roster: &mut Roster,
    engine: &mut SimulationEngine,
    folk: &mut folk::Folk,
    control: &direct::Control,
    mind: chronicles_ids::CharacterId,
    at: GroundPoint,
    fire: GroundPoint,
) -> Result<String, &'static str> {
    let person = folk.society.get(&mind).ok_or("Tidak dikenal")?;
    let idx = roster.entries.len();
    let id = CharacterId::from(format!("npc_{:x}_{idx:02}", roster.world_seed));
    let name = sanitize_ascii(&person.name, idx);
    let birth_year = engine.date().year - i64::from(person.age(folk.society.date)).max(18);
    let taken: BTreeSet<_> = roster
        .entries
        .iter()
        .filter_map(|e| engine.world().spatial_state(&e.id))
        .map(|s| (s.position().x, s.position().z))
        .collect();
    // A traveller can be at a real camp outside the town navigation grid.
    let spawn = if !control.area.bounds.contains(at) && planet::bounds().open(at) {
        at
    } else {
        nearest_open_min(&control.area, at, &taken, 10)
    };
    engine
        .execute(SimulationCommand::AddCharacter(Character {
            id: id.clone(),
            name: name.clone(),
            birth_date: GameDate::new(birth_year, 1, 1).expect("valid birth date"),
            home_village: None,
        }))
        .map_err(|_| "Sudah ada")?;
    engine
        .execute(SimulationCommand::PlaceCharacter {
            character: id.clone(),
            position: spawn,
        })
        .map_err(|_| "Tidak ada tempat")?;
    needs::order(engine, ResourceAction::OpenWallet { character: id.clone(), balance: 0 });
    folk.add_mind(mind);
    roster.entries.push(ResidentEntry {
        id,
        name: name.clone(),
        birth_year,
        role: LifeRole::Forager,
        spawn,
        home: spawn,
        work_spot: spawn,
        hangout_spot: fire,
        waypoints: Vec::new(),
        home_building: None,
        yard_spot: None,
        routine_spots: Vec::new(),
        shift_offset: 0,
    });
    roster.activate();
    Ok(name)
}

/// A child of somebody who lives here goes about on their own feet from now
/// on, and lives where their parent does.
pub(super) fn raise(
    roster: &mut Roster,
    engine: &mut SimulationEngine,
    folk: &mut folk::Folk,
    control: &direct::Control,
    mind: CharacterId,
    parent: usize,
) -> Result<usize, &'static str> {
    let of = roster.entries.get(parent).cloned().ok_or("Tidak dikenal")?;
    let person = folk.society.get(&mind).ok_or("Tidak dikenal")?;
    let born = engine.date().year - i64::from(person.age(folk.society.date));
    let at = engine
        .world()
        .spatial_state(&of.id)
        .map_or(of.home, |s| s.position());
    let idx = roster.entries.len();
    join(roster, engine, folk, control, mind, at, of.hangout_spot)?;
    let mut taken: BTreeSet<_> = roster.entries.iter().map(|e| (e.home.x, e.home.z)).collect();
    let near = |p: GroundPoint, taken: &mut BTreeSet<(i32, i32)>| {
        nearest_open_min(&control.area, p, taken, 10)
    };
    let home = near(of.home, &mut taken);
    // Whoever is played may go on as their child one day.
    let child = roster.entries[idx].id.clone();
    let parents = folk.society.get(&folk.mind(idx).clone()).map(|p| p.parents.clone());
    for k in (0..idx).filter(|&k| parents.iter().flatten().any(|p| p == folk.mind(k))) {
        let parent = roster.entries[k].id.clone();
        let kind = chronicles_core::KinshipKind::Biological;
        let known = SimulationCommand::RecordParentage { parent, child: child.clone(), kind };
        if let Err(e) = engine.execute(known) {
            warn!("roster: {e}");
        }
    }
    let entry = &mut roster.entries[idx];
    entry.birth_year = born;
    entry.role = LifeRole::Homemaker;
    entry.home = home;
    entry.home_building = of.home_building;
    entry.yard_spot = of.yard_spot;
    // Where the parent goes the child is not far.
    entry.work_spot = near(of.yard_spot.unwrap_or(of.hangout_spot), &mut taken);
    entry.routine_spots = of.routine_spots.iter().take(3).copied().collect();
    roster.activate();
    Ok(idx)
}

/// Whoever came last moves into one of the houses, and wakes and sleeps like
/// everybody else.
pub(super) fn settle(roster: &mut Roster, control: &direct::Control, village: &build::Village) {
    let mut taken: BTreeSet<_> = roster.entries.iter().map(|e| (e.home.x, e.home.z)).collect();
    let houses = village.ledger.completed_home_slots();
    let n = roster.entries.len();
    if houses.is_empty() || n == 0 {
        return;
    }
    let (bid, inner, _) = &houses[(n * 7) % houses.len()];
    let home = claim_home_tile(inner, &control.area, &mut taken);
    let entry = &mut roster.entries[n - 1];
    (entry.home, entry.home_building) = (home, Some(bid.0));
    roster.activate();
}

/// Press `\` (Backslash) in a procedural world to spawn an extra living NPC from Society.
/// Avoids colliding with `Insert` (which locks daylight preview to 12:00).
pub(super) fn handle_add_npc(
    keys: Res<ButtonInput<KeyCode>>,
    mut roster: ResMut<Roster>,
    mut session: ResMut<SimulationSession>,
    mut folk: Option<ResMut<folk::Folk>>,
    control: Res<direct::Control>,
    village: Option<Res<build::Village>>,
    mut player: ResMut<market::Player>,
) {
    if terrain::solo() || !keys.just_pressed(KeyCode::Backslash) || !roster.procedural {
        return;
    }
    let Some(folk) = folk.as_deref_mut() else {
        return;
    };
    let empty = build::Village::default();
    let v = village.as_deref().unwrap_or(&empty);
    player.feedback = match add_new_npc(&mut roster, &mut session.0, folk, &control, v) {
        Ok(msg) => msg,
        Err(err) => err.into(),
    };
}

fn sanitize_ascii(raw: &str, idx: usize) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-' || *c == '\'')
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        format!("Warga {}", idx + 1)
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod tests {
    /// A place where everybody is married leaves nobody to get to know.
    #[test]
    fn some_of_every_place_have_nobody_yet() {
        use chronicles_mind::soul::Sex;
        let (mut all, mut free) = (0, 0);
        for seed in 1..=6 {
            let (.., folk) = super::build_procedural_world(seed, 20);
            let today = folk.society.date;
            let of = |sex: Sex| {
                let minds = folk.minds_slice()[1..].iter();
                let who = minds.filter_map(|id| folk.society.get(id));
                who.filter(|p| p.sex == sex && p.spouse.is_none() && p.age(today) <= 45).count()
            };
            let (women, men) = (of(Sex::Female), of(Sex::Male));
            println!("seed {seed}: {women} women and {men} men of 19 are single");
            assert!(women >= 2 && men >= 2, "seed {seed}: {women} {men}");
            all += 19;
            free += women + men;
        }
        assert!((0.25..0.65).contains(&(free as f32 / all as f32)));
    }

    use super::*;

    #[test]
    fn procedural_world_creates_many_distinct_npcs_without_sena_or_luma() {
        let (roster_a, engine_a, control_a, village_a, folk_a) =
            build_procedural_world(0x1234_5678, DEFAULT_PROCEDURAL_NPCS);
        assert!(roster_a.procedural);
        assert_eq!(roster_a.entries.len(), DEFAULT_PROCEDURAL_NPCS);
        assert_eq!(engine_a.world().characters.len(), DEFAULT_PROCEDURAL_NPCS);
        assert_eq!(folk_a.minds_slice().len(), DEFAULT_PROCEDURAL_NPCS);
        assert!(roster_a.valid(&engine_a));

        // Procedural worlds start in clear morning at 07:00, never at midnight (00:00).
        let period = u64::from(engine_a.ticks_per_day().max(1));
        let hour = ((engine_a.tick() % period) * 24) as f32 / period as f32;
        assert!(
            (6.5..=7.5).contains(&hour),
            "expected morning start around 07:00, got {hour:.2}"
        );
        // Neighbor bonds are seeded so NPCs greet and chat naturally.
        let p0 = folk_a.society.get(folk_a.mind(0)).unwrap();
        let p1_id = folk_a.mind(1);
        assert!(
            p0.bonds.get(p1_id).is_some_and(|b| b.familiarity >= 0.45),
            "adjacent procedural villagers should know each other"
        );
        assert!(
            village_a.ledger.len() >= 5,
            "procedural world should generate >= 5 completed houses, got {}",
            village_a.ledger.len()
        );
        for (idx, e) in roster_a.entries.iter().enumerate() {
            let low = e.name.to_lowercase();
            assert!(!matches!(low.as_str(), "aru" | "sena" | "luma"));
            assert!(control_a.area.open(e.spawn));
            assert!(
                e.routine_spots.len() >= 2,
                "every NPC should have multiple personal routine stops"
            );
            let person = folk_a.society.get(folk_a.mind(idx)).unwrap();
            assert!(
                !matches!(
                    person.doing,
                    chronicles_mind::person::Activity::Ail
                        | chronicles_mind::person::Activity::Shelter
                        | chronicles_mind::person::Activity::Flee
                        | chronicles_mind::person::Activity::Nurse
                ),
                "initial villager must not start stuck in illness/shelter"
            );
        }
        // Every home tile and spawn must be separated so nobody stacks at startup.
        for i in 0..roster_a.entries.len() {
            for j in (i + 1)..roster_a.entries.len() {
                let ha = roster_a.entries[i].home;
                let hb = roster_a.entries[j].home;
                let home_gap = (ha.x - hb.x).abs().max((ha.z - hb.z).abs());
                assert!(
                    home_gap >= 10,
                    "homes {i} ({ha:?}) and {j} ({hb:?}) are too close ({home_gap} dm)"
                );
                let sa = roster_a.entries[i].spawn;
                let sb = roster_a.entries[j].spawn;
                let spawn_gap = (sa.x - sb.x).abs().max((sa.z - sb.z).abs());
                assert!(
                    spawn_gap >= 12,
                    "spawns {i} ({sa:?}) and {j} ({sb:?}) are too close ({spawn_gap} dm)"
                );
            }
        }

        // Same seed is deterministic; another seed produces a distinct population.
        let (roster_a2, _, _, _, _) = build_procedural_world(0x1234_5678, DEFAULT_PROCEDURAL_NPCS);
        let (roster_b, _, _, _, _) = build_procedural_world(0x9876_5432, DEFAULT_PROCEDURAL_NPCS);
        assert_eq!(roster_a, roster_a2);
        assert_ne!(
            roster_a.entries.iter().map(|e| &e.name).collect::<Vec<_>>(),
            roster_b.entries.iter().map(|e| &e.name).collect::<Vec<_>>()
        );
        Roster::classic().activate();
    }

    #[test]
    fn a_town_is_ruled_by_somebody_who_lives_in_its_castle() {
        for (era, titles) in [
            (Era::Medieval, ["Raja ", "Ratu "]),
            (Era::Classical, ["Kaisar ", "Permaisuri "]),
        ] {
            let (roster, _, _, village, folk) =
                build_procedural_world_with_options(WorldOptions {
                    seed: 11,
                    era,
                    culture: None,
                    resident_count: DEFAULT_PROCEDURAL_NPCS,
                    player_name: None,
                    player_male: None,
                    city: true,
                });
            assert_eq!(folk.minds_slice().len(), roster.entries.len());
            let ruler = (1..roster.entries.len())
                .find(|&i| folk.nobility(i) == 2)
                .expect("nobody wears the crown");
            let it = &roster.entries[ruler];
            assert!(titles.iter().any(|t| it.name.starts_with(t)), "{}", it.name);
            let keep = village
                .ledger
                .buildings
                .values()
                .find(|r| r.blueprint.purpose == chronicles_build::Purpose::Keep)
                .expect("no castle");
            let all = keep.blueprint.footprint_rect(0).unwrap();
            assert!(all.contains(it.home), "{} lives elsewhere", it.name);
            // Most people are no lords.
            let lords = (0..roster.entries.len()).filter(|&i| folk.nobility(i) > 0);
            assert!(lords.count() <= 6);
        }
    }

    #[test]
    fn whoever_rules_is_dressed_for_it_and_wears_gold() {
        for era in [Era::Classical, Era::Medieval] {
            for broad in [false, true] {
                let plain = profile::Profile {
                    broad,
                    era,
                    ..profile::Profile::from_origin_sex(7, &id(1), profile::Origin { lineage: 0, region: 0 }, Some(broad))
                };
                let crowned = profile::Profile { noble: 2, ..plain };
                let (a, _, fine, ..) = figure::outfit_mesh_stats(plain);
                let (b, _, finer, _, skirt) = figure::outfit_mesh_stats(crowned);
                assert!(fine && finer && skirt);
                assert_ne!(a, b, "{era:?}: dressed like anybody");
            }
        }
    }

    #[test]
    fn procedural_npcs_live_distinct_non_clumping_lives() {
        let (mut roster, mut engine, control, village, mut folk) =
            build_procedural_world(0xCAFE_BABE, DEFAULT_PROCEDURAL_NPCS);
        let before = roster.entries.len();
        add_new_npc(&mut roster, &mut engine, &mut folk, &control, &village)
            .expect("adding a villager must succeed");
        assert_eq!(roster.entries.len(), before + 1);
        assert_eq!(folk.minds_slice().len(), before + 1);
        assert!(roster.valid(&engine));

        let mut distinct_goals = BTreeSet::new();
        for _ in 0..360 {
            let _ = engine.advance_in(
                chronicles_sim::metabolism::NeedPolicy::default(),
                Some(&control.area),
            );
            life::tick_lives(&mut engine, &roster, &folk, &control, Some(&village), 0);
            for entry in roster.entries.iter().skip(1) {
                if let Some(st) = engine.world().spatial_state(&entry.id)
                    && let Some(dst) = st.destination()
                {
                    distinct_goals.insert((dst.x, dst.z));
                }
            }
        }
        assert!(
            distinct_goals.len() >= 6,
            "NPCs should visit many distinct destinations, saw {}",
            distinct_goals.len()
        );

        let positions: Vec<GroundPoint> = (1..roster.entries.len())
            .filter_map(|i| {
                engine
                    .world()
                    .spatial_state(&roster.entries[i].id)
                    .map(|s| s.position())
            })
            .collect();
        let min_x = positions.iter().map(|p| p.x).min().unwrap_or(0);
        let max_x = positions.iter().map(|p| p.x).max().unwrap_or(0);
        let min_z = positions.iter().map(|p| p.z).min().unwrap_or(0);
        let max_z = positions.iter().map(|p| p.z).max().unwrap_or(0);
        assert!(
            (max_x - min_x) >= 60 && (max_z - min_z) >= 60,
            "NPCs should spread across the valley, got span x={} z={}",
            max_x - min_x,
            max_z - min_z
        );

        let idle_positions: Vec<GroundPoint> = (1..roster.entries.len())
            .filter_map(|i| {
                engine
                    .world()
                    .spatial_state(&roster.entries[i].id)
                    .filter(|s| s.destination().is_none())
                    .map(|s| s.position())
            })
            .collect();
        for i in 0..idle_positions.len() {
            for j in (i + 1)..idle_positions.len() {
                let a = idle_positions[i];
                let b = idle_positions[j];
                let gap = (a.x - b.x).abs().max((a.z - b.z).abs());
                assert!(
                    gap >= 8,
                    "idle NPCs {i} ({a:?}) and {j} ({b:?}) clumped together ({gap} dm)"
                );
            }
        }
        Roster::classic().activate();
    }

    #[test]
    fn procedural_npc_visual_and_voice_genders_always_match() {
        let (mut roster, mut engine, control, village, mut folk) =
            build_procedural_world(0x5EED_CAFE, DEFAULT_PROCEDURAL_NPCS);
        add_new_npc(&mut roster, &mut engine, &mut folk, &control, &village)
            .expect("adding villager must succeed");
        roster.activate();

        let mut sexes = std::collections::BTreeMap::new();
        for (i, entry) in roster.entries.iter().enumerate() {
            let is_male = folk.society.get(folk.mind(i)).unwrap().sex
                == chronicles_mind::soul::Sex::Male;
            sexes.insert(entry.id.clone(), is_male);
        }
        let profiles = profile::build_with_sex(
            engine.world(),
            roster.world_seed,
            &studio::Edits::default(),
            &sexes,
        );
        let voices = talk::Voices::default();
        let mut max_male_hz = 0.0_f32;
        let mut min_female_hz = f32::MAX;
        let mut saw_male = false;
        let mut saw_female = false;
        for (i, entry) in roster.entries.iter().enumerate() {
            let id = &entry.id;
            let is_male = sexes[id];
            let p = profiles[id];
            assert_eq!(
                p.broad, is_male,
                "NPC {i} ({}) visual body sex does not match mind sex",
                entry.name
            );
            let tone = talk::Tone::of(&folk, &voices, i).expect("tone must exist");
            let voice_is_male = tone.is_low();
            assert_eq!(
                voice_is_male, is_male,
                "NPC {i} ({}) voice sex does not match mind sex",
                entry.name
            );
            let hz = tone.hertz(talk::Engine::Formant);
            if is_male {
                saw_male = true;
                max_male_hz = max_male_hz.max(hz);
            } else {
                saw_female = true;
                min_female_hz = min_female_hz.min(hz);
            }
        }
        assert!(saw_male && saw_female, "expected both male and female NPCs");
        assert!(
            min_female_hz > max_male_hz,
            "female voices ({min_female_hz:.1} Hz) must stay above male voices ({max_male_hz:.1} Hz)"
        );
        Roster::classic().activate();
    }
}
