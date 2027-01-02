//! Escorts share the leader's compiled walking areas. Only walkers who
//! actually go upstairs keep a cursor. Each stair corner is a waypoint.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Crossing {
    run: usize,
    down: bool,
    cursor: usize,
}

impl Aloft {
    fn waypoint(&mut self, at: GroundPoint, target: u8) -> Option<GroundPoint> {
        loop {
            let level = self.storey();
            if self.crossing.is_none() {
                if level == target {
                    return None;
                }
                let down = target < level;
                self.crossing = Some(Crossing {
                    run: usize::from(level - u8::from(down)),
                    down,
                    cursor: 0,
                });
            }
            let crossing = self.crossing.as_mut()?;
            let path = self.path.get(crossing.run)?;
            if crossing.cursor >= path.len() {
                self.crossing = None;
                // An interruption can leave a walker short of the landing.
                if self.high.fract() != 0. {
                    return None;
                }
                continue;
            }
            let i = if crossing.down {
                path.len() - 1 - crossing.cursor
            } else {
                crossing.cursor
            };
            if at != path[i] {
                return Some(path[i]);
            }
            crossing.cursor += 1;
        }
    }
}

impl direct::Control {
    pub(crate) fn stair_goal(
        &mut self,
        i: usize,
        at: GroundPoint,
        follow: bool,
    ) -> Option<GroundPoint> {
        let leader = self
            .aloft
            .as_deref()
            .filter(|a| follow && a.storey() > 0 && !a.falling());
        if let Some(a) = leader
            && !self.occupants.contains_key(&i)
            && a.areas[0].bounds.contains(at)
        {
            let mut visitor = a.clone();
            visitor.player = i;
            visitor.high = 0.;
            visitor.last = Some(at);
            visitor.crossing = None;
            self.occupants.insert(i, visitor);
        }
        let a = self.occupants.get_mut(&i)?;
        if a.falling() {
            return None;
        }
        let target = leader
            .filter(|p| p.house == a.house)
            .map_or(0, Aloft::storey);
        let next = a.waypoint(at, target);
        if next.is_none() && a.high == 0. && target == 0 {
            self.occupants.remove(&i);
        }
        next
    }

    /// Retain the floor when control passes from one resident to another.
    pub(super) fn exchange_walker(&mut self, i: usize) {
        if self.aloft.as_ref().is_some_and(|a| a.player != i)
            && let Some(old) = self.aloft.take()
            && (old.high > 0. || old.falling())
        {
            self.occupants.insert(old.player, *old);
        }
        if self.aloft.is_none()
            && let Some(new) = self.occupants.remove(&i)
        {
            self.aloft = Some(Box::new(new));
        }
    }
}
