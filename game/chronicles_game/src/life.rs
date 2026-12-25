//! Autonomous daily life routines for residents in procedural worlds.
//!
//! Each resident runs on an individual chronotype (`shift_offset`) and rotates
//! across personal home, porch/yard, work, errand, and social destinations.
//! Scheduling is staggered per resident (`(tick + i) % 12 == 0`) with a flat
//! L1-cached occupancy scan so CPU cost stays minimal and zero NPCs clump onto
//! the same tile. Classic `--debug-001` mode returns immediately at zero cost.

use super::*;
use chronicles_core::{WalkArea, WalkingRoute};

/// Coarse time-of-day life phase for procedural residents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DailyPhase {
    Sleep,
    Morning,
    Work,
    Social,
    Evening,
}

impl DailyPhase {
    pub fn personal(engine: &SimulationEngine, shift_offset: i8) -> Self {
        let period = u64::from(engine.ticks_per_day().max(1));
        let world_hour = ((engine.tick() % period) * 24 / period) as i32;
        let local_hour = (world_hour + i32::from(shift_offset)).rem_euclid(24);
        match local_hour {
            6..=7 => Self::Morning,
            8..=13 => Self::Work,
            14..=17 => Self::Social,
            18..=20 => Self::Evening,
            _ => Self::Sleep,
        }
    }
}

fn slot_for(engine: &SimulationEngine, index: usize) -> usize {
    let day = engine.date().day as u64;
    (engine.tick() / 72 + (index as u64) * 17 + day * 7) as usize
}

pub(super) fn activity_label_id(
    engine: &SimulationEngine,
    entry: &roster::ResidentEntry,
    index: usize,
) -> &'static str {
    let slot = slot_for(engine, index);
    match DailyPhase::personal(engine, entry.shift_offset) {
        DailyPhase::Sleep => "Istirahat di rumah",
        DailyPhase::Morning => {
            if slot % 2 == 0 {
                "Menyambut pagi di teras"
            } else {
                "Bersiap di rumah"
            }
        }
        DailyPhase::Work => match (entry.role, slot % 3) {
            (roster::LifeRole::Farmer, 0) => "Merawat kebun",
            (roster::LifeRole::Farmer, 1) => "Memeriksa ladang",
            (roster::LifeRole::Farmer, _) => "Mengangkut hasil panen",
            (roster::LifeRole::Merchant, 0) => "Menjaga lapak pasar",
            (roster::LifeRole::Merchant, 1) => "Menata dagangan",
            (roster::LifeRole::Merchant, _) => "Berkeliling mencari pembeli",
            (roster::LifeRole::Builder, 0) => "Membangun desa",
            (roster::LifeRole::Builder, 1) => "Memeriksa lahan bangunan",
            (roster::LifeRole::Builder, _) => "Mengukur & menyiapkan kayu",
            (roster::LifeRole::Scholar, 0) => "Belajar & mencatat",
            (roster::LifeRole::Scholar, 1) => "Mengamati lingkungan",
            (roster::LifeRole::Scholar, _) => "Meninjau arsitektur desa",
            (roster::LifeRole::Forager, 0) => "Mencari kayu di hutan",
            (roster::LifeRole::Forager, 1) => "Meramu hasil alam",
            (roster::LifeRole::Forager, _) => "Membawa hasil hutan",
            (roster::LifeRole::Homemaker, 0) => "Mengurus rumah",
            (roster::LifeRole::Homemaker, 1) => "Merapikan halaman",
            (roster::LifeRole::Homemaker, _) => "Menyiapkan kebutuhan rumah",
        },
        DailyPhase::Social => match slot % 3 {
            0 => "Mengobrol santai di desa",
            1 => "Berkunjung ke teras tetangga",
            _ => "Jalan-jalan sore",
        },
        DailyPhase::Evening => {
            if slot % 2 == 0 {
                "Bersantai di teras"
            } else {
                "Pulang ke rumah"
            }
        }
    }
}

/// Claim an open spot near `desired` that stays at least `min_sep` dm clear of `occupied`,
/// optionally ignoring one coordinate (`exclude`, e.g. the resident's own current tile).
/// Bounded to at most 17 checks (O(1)).
fn claim_free_spot(
    area: &WalkArea,
    desired: GroundPoint,
    occupied: &[(i32, i32)],
    min_sep: i32,
    exclude: Option<GroundPoint>,
) -> Option<GroundPoint> {
    let crowded = |p: GroundPoint| {
        occupied.iter().any(|&(ox, oz)| {
            if let Some(ex) = exclude
                && ox == ex.x
                && oz == ex.z
            {
                return false;
            }
            (ox - p.x).abs().max((oz - p.z).abs()) < min_sep
        })
    };
    if area.open(desired) && !crowded(desired) {
        return Some(desired);
    }
    const DIRS: [(i32, i32); 8] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ];
    for radius in [12, 20] {
        for (dx, dz) in DIRS {
            let cand = GroundPoint {
                x: desired.x + dx * radius,
                z: desired.z + dz * radius,
            };
            if area.open(cand) && !crowded(cand) {
                return Some(cand);
            }
        }
    }
    None
}

/// Steer staggered procedural NPCs toward distinct personal destinations without clumping.
pub(super) fn tick_lives(
    engine: &mut SimulationEngine,
    roster: &roster::Roster,
    folk: &folk::Folk,
    control: &direct::Control,
    village: Option<&build::Village>,
    player: usize,
) {
    if !roster.procedural {
        return;
    }
    let tick = engine.tick();
    // Stagger updates: at most ~1/16 of NPCs re-plan on any tick to avoid frame spikes.
    let any_due = (0..roster.entries.len()).any(|i| {
        i != player && (tick + i as u64) % 16 == 0 && folk.free(i)
    });
    if !any_due {
        return;
    }

    // Build flat occupied buffers only on ticks where at least one NPC is scheduled.
    let cap = roster.entries.len() * 2;
    let mut occupied: Vec<(i32, i32)> = Vec::with_capacity(cap);
    let mut current_pos: Vec<Option<(i32, i32)>> = Vec::with_capacity(roster.entries.len());
    for entry in &roster.entries {
        if let Some(st) = engine.world().spatial_state(&entry.id) {
            let p = st.position();
            current_pos.push(Some((p.x, p.z)));
            occupied.push((p.x, p.z));
            if let Some(dst) = st.destination()
                && dst != p
            {
                occupied.push((dst.x, dst.z));
            }
        } else {
            current_pos.push(None);
        }
    }

    let active_rect = village.and_then(|v| {
        v.ledger
            .buildings
            .values()
            .find(|b| !b.is_complete())
            .and_then(|b| b.blueprint.footprint_rect(14))
    });
    let total = roster.entries.len().max(1);

    for (i, entry) in roster.entries.iter().enumerate() {
        if i == player || (tick + i as u64) % 16 != 0 || !folk.free(i) {
            continue;
        }
        let Some(state) = engine.world().spatial_state(&entry.id) else {
            continue;
        };
        if !identity::alive(engine, &entry.id) || state.need_visit().is_some() {
            continue;
        }
        // Let residents finish an in-progress multi-leg journey before re-evaluating.
        if state.destination().is_some() {
            continue;
        }

        let at = state.position();
        // Check idle de-clumping against every other resident's current position.
        let crowded_here = current_pos.iter().enumerate().any(|(j, pos)| {
            j != i
                && pos.is_some_and(|(ox, oz)| (ox - at.x).abs().max((oz - at.z).abs()) < 10)
        });

        let slot = slot_for(engine, i);
        let phase = DailyPhase::personal(engine, entry.shift_offset);
        let desired = if crowded_here {
            // Immediately step aside from an overlapping neighbor.
            at
        } else {
            match phase {
                DailyPhase::Sleep => entry.home,
                DailyPhase::Morning => {
                    if slot % 2 == 0 {
                        entry.yard_spot.unwrap_or(entry.spawn)
                    } else {
                        entry.home
                    }
                }
                DailyPhase::Work => {
                    if entry.role == roster::LifeRole::Builder
                        && let Some(rect) = active_rect
                    {
                        let span_x = (rect.max.x - rect.min.x).max(1);
                        let span_z = (rect.max.z - rect.min.z).max(1);
                        match (i + slot) % 4 {
                            0 => GroundPoint {
                                x: rect.min.x + ((i as i32 * 13) % span_x),
                                z: rect.max.z,
                            },
                            1 => GroundPoint {
                                x: rect.max.x,
                                z: rect.min.z + ((i as i32 * 13) % span_z),
                            },
                            2 => GroundPoint {
                                x: rect.min.x + ((i as i32 * 17) % span_x),
                                z: rect.min.z,
                            },
                            _ => GroundPoint {
                                x: rect.min.x,
                                z: rect.min.z + ((i as i32 * 17) % span_z),
                            },
                        }
                    } else {
                        let count = 1 + entry.routine_spots.len();
                        let pick = slot % count;
                        if pick == 0 {
                            entry.work_spot
                        } else {
                            entry.routine_spots[pick - 1]
                        }
                    }
                }
                DailyPhase::Social => {
                    if slot % 3 == 1
                        && let Some(yard) = roster.entries[(i + slot) % total].yard_spot
                    {
                        yard
                    } else if slot % 3 == 2 && !entry.routine_spots.is_empty() {
                        entry.routine_spots[entry.routine_spots.len() - 1]
                    } else if slot % 5 == 0 {
                        entry.yard_spot.unwrap_or(entry.hangout_spot)
                    } else {
                        entry.hangout_spot
                    }
                }
                DailyPhase::Evening => {
                    if slot % 2 == 0 {
                        entry.yard_spot.unwrap_or(entry.home)
                    } else {
                        entry.home
                    }
                }
            }
        };

        if !crowded_here && at == desired {
            continue;
        }
        let min_sep = if crowded_here { 14 } else { 12 };
        let Some(goal) = claim_free_spot(&control.area, desired, &occupied, min_sep, Some(at)) else {
            continue;
        };
        if goal == at || !control.area.open(goal) {
            continue;
        }
        if let Some(waypoints) = control.area.route(at, goal, 32)
            && !waypoints.is_empty()
        {
            let _ = engine.execute(SimulationCommand::SetWalkingRoute {
                character: entry.id.clone(),
                route: Some(WalkingRoute {
                    waypoints,
                    units_per_tick: needs::PACE,
                    repeat: false,
                }),
            });
            occupied.push((goal.x, goal.z));
        }
    }
}
