//! The footprint is in decimetres, heights in metres. Only the instant of
//! crossing a missing guard needs a search for the nearest surface below.
use super::*;
#[cfg(test)]
mod tests;
#[cfg(test)]
use chronicles_mind::body::Cause;
use chronicles_mind::body::Site;

const GRAVITY: f32 = 9.81;

#[derive(Clone, Copy)]
pub(super) struct Fall {
    from: GroundPoint,
    start: f32,
    end: f32,
    landing: f32,
    elapsed: f32,
    ground: bool,
    landed: bool,
}

impl Fall {
    fn distance(self) -> f32 {
        (self.start - self.end).max(0.)
    }
    fn duration(self) -> f32 {
        (2. * self.distance() / GRAVITY).sqrt()
    }
    pub(super) fn height(self) -> f32 {
        if self.landed {
            self.end
        } else {
            (self.start - 0.5 * GRAVITY * self.elapsed * self.elapsed).max(self.end)
        }
    }
}

fn world(p: GroundPoint) -> Vec2 {
    Vec2::new(scene_units(p.x), scene_units(p.z))
}
fn cell(p: Vec2) -> (i8, i8) {
    (p.x.floor() as i8, p.y.floor() as i8)
}

impl Aloft {
    pub(crate) fn falling(&self) -> bool {
        self.fall.is_some()
    }

    fn run(&self, k: u8) -> Option<Flight> {
        if k == 0 {
            Some(self.flight)
        } else {
            self.next.get(usize::from(k - 1)).copied().flatten()
        }
    }

    fn gap(&self, k: u8, a: Vec2, b: Vec2) -> bool {
        let gaps = &self.gaps[usize::from(k)];
        let ((x, z), (i, j)) = (cell(a), cell(b));
        // A diagonal step can cross both edges of a corner.
        (x != i
            && [z, j]
                .into_iter()
                .any(|t| gaps.contains(&WallEdge::west(x.max(i), t))))
            || (z != j
                && [x, i]
                    .into_iter()
                    .any(|t| gaps.contains(&WallEdge::north(t, z.max(j)))))
    }

    fn drop_to(&self, k: u8, p: Vec2) -> Option<f32> {
        // A staircase is solid under an open well. Prefer its actual
        // tread to the floor underneath, even with aligned shafts.
        for below in (0..k).rev() {
            if let Some(f) = self.run(below)
                && f.cells().contains(&cell(p))
                && let Some(up) = f.height(p.x, p.y)
            {
                return Some(f32::from(below) + up);
            }
            if self.has_floor(below, p) {
                return Some(f32::from(below));
            }
        }
        None
    }

    /// A guard opening is not a shortcut up the wall of a stairwell.
    pub(crate) fn climbs_lip(&self, from: GroundPoint, to: GroundPoint) -> bool {
        let k = self.storey();
        if k == 0
            || f32::from(k) - self.high <= 1. / RISERS as f32
            || self.gaps[k as usize].is_empty()
        {
            return false;
        }
        let (a, b) = (self.on_plan(world(from)), self.on_plan(world(to)));
        self.gap(k, a, b)
            && self.run(k - 1).is_some_and(|f| {
                let steps = f.cells();
                steps.contains(&cell(a)) && !steps.contains(&cell(b))
            })
    }

    /// A running escort can cross a whole metre in one world tick. Limit
    /// only those steps on floors where a guard was actually removed.
    pub(crate) fn stair_pace(&self, from: GroundPoint, to: GroundPoint, pace: u32) -> u32 {
        let k = self.storey();
        if k == 0 || self.gaps[k as usize].is_empty() {
            return pace;
        }
        let start = self.on_plan(world(from));
        for n in 1..=pace {
            let p = from.road_step(to, n);
            if self.gap(k, start, self.on_plan(world(p))) {
                return n - u32::from(self.climbs_lip(from, p));
            }
            if p == to {
                break;
            }
        }
        pace
    }

    pub(crate) fn walked(&mut self, from: GroundPoint, to: GroundPoint) {
        if self.falling() {
            return;
        }
        self.last = Some(to);
        let k = self.storey();
        let at = self.on_plan(world(to));
        if k > 0 && !self.gaps[k as usize].is_empty() {
            let before = self.on_plan(world(from));
            let incoming = self.run(k - 1);
            let into_well = incoming.is_some_and(|f| {
                !f.cells().contains(&cell(before)) && f.cells().contains(&cell(at))
            });
            if (!self.has_floor(k, at) || into_well) && self.gap(k, before, at) {
                let below = self.drop_to(k, at);
                let target = below.unwrap_or(0.);
                if below.is_none() || self.high - target > 1. / RISERS as f32 {
                    self.fall = Some(Fall {
                        from,
                        start: self.floor + self.high * self.rise,
                        end: self.floor + target * self.rise,
                        landing: target,
                        elapsed: 0.,
                        ground: below.is_none(),
                        landed: false,
                    });
                    self.crossing = None;
                    return;
                }
            }
        }
        self.high = if self.has_floor(k, at) {
            self.storeys_at(at)
        } else {
            0.
        };
    }

    fn recovery(&self) -> f32 {
        // Time to flex and extend the knees through one riser.
        2. * (2. * self.rise / (GRAVITY * RISERS as f32)).sqrt()
    }

    /// Normalised descent and recovery. The rig uses the same clock as
    /// contact, independent of render LOD and animation frame rate.
    pub(crate) fn descent(&self) -> Option<(f32, f32)> {
        let f = self.fall?;
        let air = f.duration();
        Some((
            (f.elapsed / air.max(f32::EPSILON)).min(1.),
            ((f.elapsed - air) / self.recovery()).clamp(0., 1.),
        ))
    }

    fn advance(&mut self, c: &direct::Control, seconds: f32) -> Option<f32> {
        let mut f = self.fall?;
        if f.ground && f.elapsed == 0. {
            let at = c.local(self.last?);
            f.end = c.ground_y(at.x, at.y);
        }
        f.elapsed += seconds;
        let duration = f.duration();
        let impact = !f.landed && f.elapsed >= duration;
        if impact {
            f.landed = true;
            self.high = f.landing;
        }
        self.fall = (f.elapsed < duration + self.recovery()).then_some(f);
        if !impact {
            return None;
        }
        // Potential energy is linear in drop distance. One normal step
        // is harmless. The tallest editable drop uses full wound depth.
        let step = self.rise / RISERS as f32;
        let full = self.rise * f32::from(chronicles_build::storeys::MAX_FLOORS - 1);
        let depth = ((f.distance() - step) / (full - step)).clamp(0., 1.);
        (depth > 0.).then_some(depth)
    }
}

/// Saves contain actor and house IDs, never compiled colliders. Rebuild
/// the landing from the guard crossing so loading cannot apply a hit twice.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Saved {
    pub who: CharacterId,
    pub house: BuildingId,
    high: f32,
    air: Option<(GroundPoint, f32)>,
}

impl Saved {
    pub(crate) fn restore(
        self,
        i: usize,
        bp: &Blueprint,
        p: GroundPoint,
        area: &WalkArea,
    ) -> Option<Aloft> {
        let mut a = Aloft::new(self.house, bp, 0., i, area)?;
        if !(0.0..=f32::from(bp.floors - 1)).contains(&self.high) {
            return None;
        }
        a.high = self.high;
        a.last = Some(p);
        if let Some((from, elapsed)) = self.air {
            if !elapsed.is_finite()
                || elapsed < 0.
                || a.within(world(from)).is_none()
                || !a.area().bounds.contains(p)
            {
                return None;
            }
            a.walked(from, p);
            a.fall.as_mut()?.elapsed = elapsed;
        } else {
            a.within(world(p))?;
        }
        Some(a)
    }
}
impl Aloft {
    pub(crate) fn anchor(&mut self, bp: &Blueprint, c: &direct::Control) {
        self.floor = anchor_ground_y(bp, c) + style_for(bp.era, bp.culture).floor_height;
        if let Some(f) = self.fall.as_mut() {
            f.start += self.floor;
            if f.ground {
                let p = c.local(self.last.expect("a falling walker has crossed an edge"));
                f.end = c.ground_y(p.x, p.y);
            } else {
                f.end += self.floor;
            }
        }
    }
}

impl direct::Control {
    pub(crate) fn saved_floors(&self) -> Vec<Saved> {
        self.aloft
            .as_deref()
            .into_iter()
            .chain(self.occupants.values())
            .filter(|a| a.high > 0.)
            .map(|a| Saved {
                who: direct::actor(a.player),
                house: a.house,
                high: a.high,
                air: a.fall.filter(|f| !f.landed).map(|f| (f.from, f.elapsed)),
            })
            .collect()
    }
    pub(crate) fn walker(&self, i: usize) -> Option<&Aloft> {
        self.aloft
            .as_deref()
            .filter(|a| a.player == i)
            .or_else(|| self.occupants.get(&i))
    }

    /// An aid interaction needs a shared surface. Nearby walkers on
    /// adjacent treads can reach each other, never through a ceiling.
    pub(crate) fn shared_floor(&self, by: usize, of: usize) -> Option<&WalkArea> {
        if !self.upstairs(by) && !self.upstairs(of) {
            return Some(&self.area);
        }
        let (a, b) = (self.walker(by)?, self.walker(of)?);
        (a.house == b.house
            && !a.falling()
            && !b.falling()
            && (a.high - b.high).abs() <= 1. / RISERS as f32)
            .then(|| b.area())
    }

    pub(crate) fn advance_falls(
        &mut self,
        sim: &mut SimulationEngine,
        mut people: Option<&mut folk::Folk>,
        seconds: f32,
    ) {
        if seconds <= 0. || sim.is_paused() {
            return;
        }
        let mut collapsed = false;
        let mut advance = |a: &mut Aloft, c: &direct::Control, player: bool| {
            let Some(depth) = a.advance(c, seconds) else {
                return;
            };
            let i = a.player;
            // An intact lower rail may occupy the lip of the tread. Keep
            // the landing on that tread instead of trapping the walker.
            let actor = direct::actor(i);
            if let Some(at) = a.last
                && !a.area().open(at)
                && sim
                    .world()
                    .spatial_state(&actor)
                    .is_some_and(|s| s.position() == at)
            {
                let landed = cell(a.on_plan(world(at)));
                let close = (1..=10).find_map(|r| {
                    (-r..=r)
                        .flat_map(|x| (-r..=r).map(move |z| (x, z)))
                        .filter(|(x, z)| i32::abs(*x).max(i32::abs(*z)) == r)
                        .map(|(x, z)| GroundPoint {
                            x: at.x + x,
                            z: at.z + z,
                        })
                        .find(|&q| cell(a.on_plan(world(q))) == landed && a.area().open(q))
                });
                if let Some(p) = close.or_else(|| way_out(a.area(), &a.area().obstacles, at))
                    && matches!(sim.relocate_debug(&actor, p, a.area()), Ok(true))
                {
                    a.last = Some(p);
                }
            }
            let Some(f) = people.as_deref_mut() else {
                return;
            };
            let Some(id) = f.minds_slice().get(i).cloned() else {
                return;
            };
            if !identity::alive(sim, &actor) || !f.lives(i) {
                return;
            }
            let site = if i % 2 == 0 {
                Site::LeftLeg
            } else {
                Site::RightLeg
            };
            f.society.land_fall(&id, site, depth);
            if f.condition(i).faint {
                if player {
                    collapsed = true;
                } else {
                    f.take(sim, i);
                }
            }
            f.mirror(sim, i);
        };
        if self.aloft.as_deref().is_some_and(Aloft::falling)
            && let Some(mut a) = self.aloft.take()
        {
            advance(&mut a, self, true);
            self.aloft = Some(a);
        }
        if !self.occupants.is_empty() {
            let mut walkers = std::mem::take(&mut self.occupants);
            for a in walkers.values_mut().filter(|a| a.falling()) {
                advance(a, self, false);
            }
            self.occupants = walkers;
        }
        self.lies |= collapsed;
    }
}
