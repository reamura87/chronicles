//! A single incremental breadth-first survey per occupied cave. Each metre
//! stores one byte pointing back to the entrance, including ramp transitions.
//! The player's own cave and camera never move when a worker changes floors.
use super::*;
use chronicles_core::harvest::{NodeId, Source};
use chronicles_sim::company::{Company, Haul};
use jobs::Target;
use std::collections::VecDeque;

// The gallery network uses twelve 16 m bins on each axis.
const HALF: i16 = 96;
const SIDE: usize = 2 * HALF as usize + 1;
const DIR: [(i16, i16); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cell {
    u: i16,
    v: i16,
    level: u8,
}

impl Cell {
    fn at(self, c: cave::Cave) -> GroundPoint {
        c.point(self.u as f32, self.v as f32)
    }
    fn index(self) -> usize {
        (self.level as usize * SIDE + (self.v + HALF) as usize) * SIDE + (self.u + HALF) as usize
    }
    fn inside(self) -> bool {
        self.u.abs() <= HALF && self.v.abs() <= HALF
    }
    fn near(c: cave::Cave, p: GroundPoint) -> Self {
        let q = c.position(p).round();
        Self {
            u: q.x as i16,
            v: q.y as i16,
            level: c.level,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Survey {
    pub cave: cave::Cave,
    parent: Vec<u8>,
    queue: VecDeque<Cell>,
    faces: Vec<(NodeId, Cell)>,
}

impl Survey {
    fn new(cave: cave::Cave) -> Self {
        let root = Cell::default();
        let mut parent = vec![0; SIDE * SIDE * usize::from(cave::FLOORS)];
        parent[root.index()] = 1;
        let mut faces = Vec::new();
        for level in 0..cave::FLOORS {
            let v = cave.layer(level);
            for (node, _) in v.seams() {
                let cell = Cell::near(v, node.position());
                for du in -2..=2 {
                    for dv in -2..=2 {
                        let p = Cell {
                            u: cell.u + du,
                            v: cell.v + dv,
                            level,
                        };
                        if p.inside() && node.in_reach(p.at(cave)) && v.fits(p.at(cave)) {
                            faces.push((node, p));
                        }
                    }
                }
            }
        }
        Self {
            cave,
            parent,
            queue: VecDeque::from([root]),
            faces,
        }
    }

    fn extend(&mut self) {
        // At most a row of the grid for the entire party on a world tick.
        for _ in 0..SIDE {
            let Some(from) = self.queue.pop_front() else {
                break;
            };
            let layer = self.cave.layer(from.level);
            for (i, (du, dv)) in DIR.into_iter().enumerate() {
                let mut q = Cell {
                    u: from.u + du,
                    v: from.v + dv,
                    level: from.level,
                };
                if !q.inside() {
                    continue;
                }
                let p = q.at(layer);
                q.level = layer.level_at(layer.position(p));
                if self.parent[q.index()] != 0 || !layer.layer(q.level).fits(p) {
                    continue;
                }
                let mid = layer.point(
                    from.u as f32 + du as f32 * 0.5,
                    from.v as f32 + dv as f32 * 0.5,
                );
                if !layer.layer(layer.level_at(layer.position(mid))).fits(mid) {
                    continue;
                }
                self.parent[q.index()] = 2 + (from.level * 4) + i as u8;
                self.queue.push_back(q);
            }
        }
    }

    fn path(&self, mut at: Cell, steps: &mut Vec<Cell>) {
        steps.clear();
        loop {
            steps.push(at);
            let n = self.parent[at.index()];
            if n == 1 {
                break;
            }
            let (du, dv) = DIR[((n - 2) % 4) as usize];
            at = Cell {
                u: at.u - du,
                v: at.v - dv,
                level: (n - 2) / 4,
            };
        }
        steps.reverse();
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Trip {
    pub gallery: Option<cave::Cave>,
    path: Vec<Cell>,
    index: usize,
    back: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn advance(
    sim: &mut SimulationEngine,
    company: &mut Company,
    who: &CharacterId,
    step: &mut Step,
    cave: cave::Cave,
    at: GroundPoint,
    pace: u32,
    maps: &mut Vec<Survey>,
    claims: &mut Vec<Target>,
    search: bool,
    tools: Option<&timber::Timber>,
) {
    let t = &mut step.task;
    let trip = &mut step.trip;
    let carried = company.haul(sim, who) != Haul::default();
    if carried {
        t.cargo = Some(build::chores::Load::Sack);
    }
    trip.gallery = company.level(who).map(|l| cave.layer(l));
    if trip.path.is_empty() {
        if !search {
            return;
        }
        let k = maps.iter().position(|s| s.cave == cave).unwrap_or_else(|| {
            maps.push(Survey::new(cave));
            maps.len() - 1
        });
        let m = &mut maps[k];
        m.extend();
        if let Some(layer) = trip.gallery {
            // After a reload rebuild the way home from the saved sheet,
            // never infer the sheet from the player or a surface projection.
            let here = Cell::near(layer, at);
            if !here.inside() || m.parent[here.index()] == 0 {
                return;
            }
            m.path(here, &mut trip.path);
            trip.index = trip.path.len() - 1;
            trip.back = true;
        } else {
            let Some(&(node, face)) = m.faces.iter().find(|(n, p)| {
                m.parent[p.index()] != 0
                    && !claims.contains(&Target::Node(*n))
                    && !sim.world().harvest.exhausted(*n)
                    && !tools.is_some_and(|t| t.reserves(*n))
            }) else {
                if m.queue.is_empty() {
                    t.blocked(sim.tick());
                }
                return;
            };
            m.path(face, &mut trip.path);
            trip.index = 0;
            trip.back = false;
            t.target = Some(Target::Node(node));
            claims.push(Target::Node(node));
            company.set_level(who, Some(0));
            trip.gallery = Some(cave);
        }
    }
    if !trip.back {
        match t.target {
            Some(Target::Node(n))
                if !sim.world().harvest.exhausted(n) && !tools.is_some_and(|s| s.reserves(n)) => {}
            _ => {
                trip.back = true;
                t.pause();
            }
        }
    }
    let here = trip.path[trip.index];
    if at == here.at(cave) {
        if trip.back {
            if trip.index == 0 {
                trip.path.clear();
                trip.gallery = None;
                company.set_level(who, None);
                t.pause();
                return;
            }
            trip.index -= 1;
        } else if trip.index + 1 < trip.path.len() {
            trip.index += 1;
        } else if let Some(Target::Node(n)) = t.target {
            let (duration, hits) = timber::work_seconds(Source::Boulder);
            let start = *t.started.get_or_insert(sim.tick());
            t.active = true;
            if (sim.tick() - start) as f32 * TICK_SECONDS >= duration * f32::from(hits) {
                company.mine(sim, who, n, here.level, |n| cave.layer(here.level).ore(n));
                t.pause();
                trip.back = true;
            }
            return;
        }
    }
    let next = trip.path[trip.index];
    let goal = next.at(cave);
    let Some(s) = company.step(sim, who, goal, pace, &planet::bounds()) else {
        return;
    };
    let current = trip.gallery.unwrap_or(cave);
    let level = current.level_at(current.position(s.to));
    company.set_level(who, Some(level));
    trip.gallery = Some(cave.layer(level));
    step.last = Some((sim.tick(), s.from, s.to));
}
