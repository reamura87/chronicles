//! Deterministic cardinal routing. A visit retains its original goal and
//! return address. A detour never edits patrol cursors.
use super::{GroundPoint as Point, SpatialState, VisitPhase, WalkArea};
use std::collections::VecDeque;

impl SpatialState {
    pub fn next_position_in(&self,area:Option<&WalkArea>)->Point {
        let Some(area)=area else { return self.next_position() };
        let Some((goal,speed))=self.goal() else { return self.position };
        // Whoever found the way round something goes on along it.
        let aim=match (self.detour.first(),self.detour.last()) {
            (Some(&next),Some(&last)) if last==goal=>next,
            _=>goal,
        };
        area.next_leg(self.position,aim,speed).unwrap_or(self.position)
    }

    /// Where they are bound for by whatever way, and how fast.
    fn goal(&self)->Option<(Point,u32)> {
        Some(if let Some(visit)=self.visit {
            (match visit.phase {
                VisitPhase::Seeking=>visit.site.position,
                VisitPhase::Returning=>visit.origin,
            },visit.units_per_tick)
        } else if let Some(route)=&self.route {
            (*route.waypoints.get(self.cursor)?,route.units_per_tick)
        } else { return None })
    }

    /// Looks for the way round what is before them once, and not anew at
    /// every step of it.
    pub(super) fn look_ahead(&mut self, area: &WalkArea) -> bool {
        let Some((goal, _)) = self.goal() else {
            self.detour.clear();
            return false;
        };
        if area.elbow(self.position, goal).is_some() {
            self.detour.clear();
            return true;
        }
        // A construction edit can block a previously usable segment.
        if self.detour.last() == Some(&goal) && area.clear_segment(self.position, self.detour[0]) {
            return true;
        }
        if self.position == goal || !area.bounds.contains(self.position) || !area.open(goal) {
            self.detour.clear();
            return false;
        }
        self.detour = area.way_round(self.position, goal).unwrap_or_default();
        // An unsuccessful search already covered every allowed corridor.
        // Retrying it immediately from next_leg cannot find another exit.
        !self.detour.is_empty()
    }
}

impl WalkArea {
    pub(super) fn clear_segment(&self,a:Point,b:Point)->bool {
        !self.obstacles.iter().any(|r|r.min.x<=a.x.max(b.x) && r.max.x>=a.x.min(b.x)
            && r.min.z<=a.z.max(b.z) && r.max.z>=a.z.min(b.z))
    }

    /// Advance at most one straight leg per tick. Fast path for either
    /// clear Manhattan elbow, otherwise flood the bounded local map.
    pub fn next_leg(&self, start: Point, end: Point, speed: u32) -> Option<Point> {
        if !self.bounds.contains(start) || !self.open(end) || speed == 0 {
            return None;
        }
        if start == end {
            return Some(end);
        }
        let goal = if let Some(corner) = self.elbow(start, end) {
            if corner == start { end } else { corner }
        } else {
            *self.way_round(start, end)?.first()?
        };
        let step = |a: i32, b: i32| {
            let limit = i64::from(speed);
            (i64::from(a) + (i64::from(b) - i64::from(a)).clamp(-limit, limit)) as i32
        };
        Some(Point {
            x: step(start.x, goal.x),
            z: step(start.z, goal.z),
        })
    }

    /// Whether two straight legs lead there.
    fn elbow(&self, start: Point, end: Point) -> Option<Point> {
        [
            Point {
                x: end.x,
                z: start.z,
            },
            Point {
                x: start.x,
                z: end.z,
            },
        ]
        .into_iter()
        .find(|&c| self.clear_segment(start, c) && self.clear_segment(c, end))
    }

    /// The corners of the shortest way to `end` where no plain elbow leads
    /// there, or nothing.
    fn way_round(&self, start: Point, end: Point) -> Option<Vec<Point>> {
        for pad in [48, 256, 4096] {
            let lo = Point {
                x: start
                    .x
                    .min(end.x)
                    .saturating_sub(pad)
                    .max(self.bounds.min.x),
                z: start
                    .z
                    .min(end.z)
                    .saturating_sub(pad)
                    .max(self.bounds.min.z),
            };
            let hi = Point {
                x: start
                    .x
                    .max(end.x)
                    .saturating_add(pad)
                    .min(self.bounds.max.x),
                z: start
                    .z
                    .max(end.z)
                    .saturating_add(pad)
                    .min(self.bounds.max.z),
            };
            if let Some(way) = self.flood_route(start, end, lo, hi, 8_388_608) {
                return Some(way);
            }
            if lo == self.bounds.min && hi == self.bounds.max {
                break;
            }
        }
        None
    }

    /// Return a complete axis-aligned multi-leg waypoint sequence from `start`
    /// to `end` using zero-allocation 1/2/3-leg fast paths before a single
    /// bounded local flood fallback (`max_pad` clamped to `8..=48`, grid ≤ 256 KB).
    pub fn route(&self, start: Point, end: Point, max_pad: i32) -> Option<Vec<Point>> {
        if !self.bounds.contains(start) || !self.open(end) {
            return None;
        }
        if start == end {
            return Some(Vec::new());
        }
        // Fast path 1: single straight leg.
        if (start.x == end.x || start.z == end.z) && self.clear_segment(start, end) {
            return Some(vec![end]);
        }
        // Fast path 1b: 2-leg Manhattan elbow.
        for corner in [
            Point {
                x: end.x,
                z: start.z,
            },
            Point {
                x: start.x,
                z: end.z,
            },
        ] {
            if corner != start
                && corner != end
                && self.clear_segment(start, corner)
                && self.clear_segment(corner, end)
            {
                return Some(vec![corner, end]);
            }
        }
        // Fast path 2: 3-leg Z-bypass around a house or grove (zero heap BFS).
        let push_z = |m1: Point, m2: Point| -> Option<Vec<Point>> {
            if !self.bounds.contains(m1)
                || !self.bounds.contains(m2)
                || m1 == start
                || m1 == m2
                || m2 == end
            {
                return None;
            }
            let leg1 = (start.x == m1.x) != (start.z == m1.z);
            let leg2 = (m1.x == m2.x) != (m1.z == m2.z);
            let leg3 = (m2.x == end.x) != (m2.z == end.z);
            if leg1
                && leg2
                && leg3
                && self.clear_segment(start, m1)
                && self.clear_segment(m1, m2)
                && self.clear_segment(m2, end)
            {
                return Some(vec![m1, m2, end]);
            }
            None
        };
        let mx = (start.x + end.x) / 2;
        let mz = (start.z + end.z) / 2;
        for (m1, m2) in [
            (
                Point {
                    x: mx,
                    z: start.z,
                },
                Point { x: mx, z: end.z },
            ),
            (
                Point {
                    x: start.x,
                    z: mz,
                },
                Point { x: end.x, z: mz },
            ),
            (
                Point {
                    x: start.x.saturating_add(24),
                    z: start.z,
                },
                Point {
                    x: start.x.saturating_add(24),
                    z: end.z,
                },
            ),
            (
                Point {
                    x: start.x.saturating_sub(24),
                    z: start.z,
                },
                Point {
                    x: start.x.saturating_sub(24),
                    z: end.z,
                },
            ),
            (
                Point {
                    x: start.x,
                    z: start.z.saturating_add(24),
                },
                Point {
                    x: end.x,
                    z: start.z.saturating_add(24),
                },
            ),
            (
                Point {
                    x: start.x,
                    z: start.z.saturating_sub(24),
                },
                Point {
                    x: end.x,
                    z: start.z.saturating_sub(24),
                },
            ),
        ] {
            if let Some(path) = push_z(m1, m2) {
                return Some(path);
            }
        }
        // Bounded single-pass flood fallback.
        let pad = max_pad.clamp(8, 48);
        let lo = Point {
            x: start.x.min(end.x).saturating_sub(pad).max(self.bounds.min.x),
            z: start.z.min(end.z).saturating_sub(pad).max(self.bounds.min.z),
        };
        let hi = Point {
            x: start.x.max(end.x).saturating_add(pad).min(self.bounds.max.x),
            z: start.z.max(end.z).saturating_add(pad).min(self.bounds.max.z),
        };
        self.flood_route(start, end, lo, hi, 262_144)
    }

    /// Like [`Self::route`], for a way that leads round whole blocks of a
    /// town. It looks at much more ground, some milliseconds of it: not for
    /// every frame.
    pub fn route_far(&self, start: Point, end: Point) -> Option<Vec<Point>> {
        self.route(start, end, 48).or_else(|| {
            if !self.bounds.contains(start) || !self.open(end) {
                return None;
            }
            [160, 480].into_iter().find_map(|pad| {
                let lo = Point {
                    x: start.x.min(end.x).saturating_sub(pad).max(self.bounds.min.x),
                    z: start.z.min(end.z).saturating_sub(pad).max(self.bounds.min.z),
                };
                let hi = Point {
                    x: start.x.max(end.x).saturating_add(pad).min(self.bounds.max.x),
                    z: start.z.max(end.z).saturating_add(pad).min(self.bounds.max.z),
                };
                self.flood_route(start, end, lo, hi, 4_194_304)
            })
        })
    }

    fn flood_route(
        &self,
        start: Point,
        end: Point,
        lo: Point,
        hi: Point,
        most: usize,
    ) -> Option<Vec<Point>> {
        let width = usize::try_from(hi.x.abs_diff(lo.x)).ok()?.checked_add(1)?;
        let height = usize::try_from(hi.z.abs_diff(lo.z)).ok()?.checked_add(1)?;
        if width.checked_mul(height)? > most {
            return None;
        }
        // One blocked border lets us expand the frontier with flat offsets.
        // The old coordinate checks and multiplications ran four times per
        // cell, on both the preview and simulation paths. Keep the original
        // east, south, west, north order including ties.
        let stride = width + 2;
        let index = |p: Point| (p.z - lo.z) as usize * stride + (p.x - lo.x) as usize + stride + 1;
        let mut previous = vec![0u8; stride * (height + 2)];
        previous[..stride].fill(255);
        previous[(height + 1) * stride..].fill(255);
        for row in previous.chunks_exact_mut(stride) {
            row[0] = 255;
            row[stride - 1] = 255;
        }
        for r in &self.obstacles {
            let (left, right) = (r.min.x.max(lo.x), r.max.x.min(hi.x));
            if left > right {
                continue;
            }
            for z in r.min.z.max(lo.z)..=r.max.z.min(hi.z) {
                let first = index(Point { x: left, z });
                previous[first..=first + (right - left) as usize].fill(255);
            }
        }
        let origin = index(start);
        let goal = index(end);
        let mut queue = VecDeque::from([origin]);
        previous[origin] = 255;
        while let Some(p) = queue.pop_front() {
            for (i, q) in [p + 1, p + stride, p - 1, p - stride]
                .into_iter()
                .enumerate()
            {
                if previous[q] != 0 {
                    continue;
                }
                previous[q] = i as u8 + 1;
                if q == goal {
                    // A shortest path cannot double back, so only a change
                    // of direction produces a new corner.
                    let mut corners = vec![end];
                    let mut last = previous[q];
                    let mut at = end;
                    while at != start {
                        let code = previous[index(at)];
                        if code != last {
                            corners.push(at);
                            last = code;
                        }
                        let (dx, dz) = [(1, 0), (0, 1), (-1, 0), (0, -1)][usize::from(code - 1)];
                        at.x -= dx;
                        at.z -= dz;
                    }
                    corners.reverse();
                    return Some(corners);
                }
                queue.push_back(q);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WalkRect;
    #[test]
    fn a_way_round_is_looked_for_once_and_again_when_it_is_barred() {
        use super::super::{SpatialState,WalkingRoute};
        let p=|x,z|Point{x,z};
        let mut area=WalkArea{bounds:WalkRect{min:p(-400,-400),max:p(400,400)},
            obstacles:vec![WalkRect{min:p(0,-70),max:p(2,70)}]};
        let mut s=SpatialState{position:p(-20,0),cursor:0,visit:None,detour:vec![],
            route:Some(WalkingRoute{waypoints:vec![p(30,0)],units_per_tick:8,repeat:false})};
        s.advance(Some(&area)).unwrap();
        let way=s.detour.clone();
        assert!(way.len()>=3 && way.last()==Some(&p(30,0)));
        s.advance(Some(&area)).unwrap();
        assert!(!s.detour.is_empty() && way.ends_with(&s.detour),"another way: {:?}",s.detour);
        // It is saved with them, and older saves lack it.
        let saved=serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<SpatialState>(&saved).unwrap(),s);
        // A wall across the way they had.
        let side=way[1].z.signum();
        area.obstacles.push(WalkRect{min:p(-400,side*60),max:p(2,side*60)});
        for _ in 0..80 {
            let from=s.position;
            if s.advance(Some(&area)).is_none() {break;}
            assert!(area.clear_segment(from,s.position),"{from:?} {s:?}");
        }
        assert_eq!((s.position,s.route.clone(),s.detour.len()),(p(30,0),None,0));
    }

    #[test]
    fn boundary_detours_keep_direction_priority_and_closed_routes_can_reopen() {
        use super::super::WalkingRoute;
        let p = |x, z| Point { x, z };
        for x in [i32::MIN, 0, i32::MAX - 4] {
            let (start, end) = (p(x, 0), p(x + 4, 0));
            let mut area = WalkArea {
                bounds: WalkRect {
                    min: p(x, -1),
                    max: p(x + 4, 1),
                },
                obstacles: vec![WalkRect {
                    min: p(x + 2, -1),
                    max: p(x + 2, 1),
                }],
            };
            let mut walker = SpatialState {
                position: start,
                cursor: 0,
                detour: Vec::new(),
                visit: None,
                route: Some(WalkingRoute {
                    waypoints: vec![end],
                    units_per_tick: 4,
                    repeat: false,
                }),
            };
            assert!(walker.advance(Some(&area)).is_none());
            assert_eq!(walker.position(), start);
            area.obstacles[0] = WalkRect {
                min: p(x + 2, 0),
                max: p(x + 2, 0),
            };
            for expected in [p(x + 1, 0), p(x + 1, 1), p(x + 4, 1), end] {
                assert_eq!(walker.next_position_in(Some(&area)), expected);
                assert_eq!(walker.advance(Some(&area)).unwrap().to, expected);
            }
        }
    }

    #[test]
    fn large_map_expands_the_search_around_a_long_cliff(){
        let p=|x,z|Point{x,z};
        let area=WalkArea{bounds:WalkRect{min:p(-1280,-1280),max:p(1280,1280)},
            obstacles:vec![WalkRect{min:p(0,-70),max:p(2,70)}]};
        let mut at=p(-2,0);
        for _ in 0..20 {
            at=area.next_leg(at,p(5,0),12).unwrap();
            assert!(area.open(at));
            if at==p(5,0){return;}
        }
        panic!("did not clear the cliff");
    }

    #[test]
    fn detours_stop_at_turns_and_never_cross_a_closed_wall() {
        let p=|x,z|Point{x,z};
        let mut area=WalkArea{bounds:WalkRect{min:p(-6,-6),max:p(6,6)},
            obstacles:vec![WalkRect{min:p(-1,-6),max:p(1,3)}]};
        let mut at=p(-4,0);
        for _ in 0..20 {
            let next=area.next_leg(at,p(4,0),3).unwrap();
            assert!(area.clear_segment(at,next));
            assert!(next.distance_squared(at)<=9);
            at=next;
        }
        assert_eq!(at,p(4,0));
        area.obstacles[0].max.z=6;
        assert_eq!(area.next_leg(p(-4,0),at,3),None);
    }

    #[test]
    fn route_returns_valid_multi_leg_path_around_obstacle() {
        let p = |x, z| Point { x, z };
        let mut area = WalkArea {
            bounds: WalkRect {
                min: p(-40, -40),
                max: p(40, 40),
            },
            obstacles: vec![WalkRect {
                min: p(-2, -10),
                max: p(2, 10),
            }],
        };
        let start = p(-10, 0);
        let end = p(10, 0);
        let waypoints = area.route(start, end, 32).expect("detour route");
        assert_eq!(waypoints.last().copied(), Some(end));
        let mut prev = start;
        for wp in waypoints {
            assert_eq!(prev.x == wp.x, prev.z != wp.z, "non-cardinal leg {prev:?}->{wp:?}");
            assert!(area.clear_segment(prev, wp), "blocked leg {prev:?}->{wp:?}");
            prev = wp;
        }
        // Fully walled-off end must return None quickly.
        area.obstacles.push(WalkRect {
            min: p(0, -40),
            max: p(0, 40),
        });
        assert_eq!(area.route(start, end, 32), None);
    }
}
