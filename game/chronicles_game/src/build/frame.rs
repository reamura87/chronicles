//! How a drawn house stands in space: its walls bay by bay, where posts go,
//! and the roofs over its wings. What it is made of is decided elsewhere,
//! and the camera asks here how high it may go.
use super::kit::ease;
use bevy::prelude::*;
use chronicles_build::{
    ArchitecturalStyle, Blueprint, Purpose, RoofProfile, RoomKind, WallAxis, WallEdge, WallKind,
    style_for,
};
use chronicles_mind::era::Era;
use std::collections::BTreeMap;

/// The way a house is put together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Make {
    /// Bent poles under hides, thatch or felt.
    Hut,
    /// Posts, wattle and daub.
    Daub,
    /// Columns, dressed stone, plaster and tiles.
    Classic,
    /// A pegged frame of oak with panels between.
    Framed,
    Brick,
    Modern,
}

/// The ground round a house, above the place it is anchored to.
#[derive(Clone)]
pub(super) struct Land(Vec<f32>, i32);

impl Land {
    const LOW: i32 = -4;

    pub fn new(high: impl Fn(f32, f32) -> f32) -> Self {
        Self::sample(10, high)
    }

    pub fn sample(side: i32, high: impl Fn(f32, f32) -> f32) -> Self {
        let n = side - 2 * Self::LOW + 1;
        let at = |i: i32| (Self::LOW + i) as f32;
        Self((0..n * n).map(|k| high(at(k % n), at(k / n))).collect(), n)
    }

    pub fn flat() -> Self {
        Self(Vec::new(), 0)
    }

    pub fn at(&self, x: f32, z: f32) -> f32 {
        if self.1 == 0 {
            return 0.;
        }
        let c = |v: f32| (v - Self::LOW as f32).clamp(0., (self.1 - 1) as f32 - 0.001);
        let (x, z) = (c(x), c(z));
        let g = |i: f32, j: f32| self.0[(i as i32 + j as i32 * self.1) as usize];
        let (i, j) = (x.floor(), z.floor());
        let (a, b) = (
            ease(g(i, j), g(i + 1., j), x - i),
            ease(g(i, j + 1.), g(i + 1., j + 1.), x - i),
        );
        ease(a, b, z - j)
    }

    /// The lowest ground along a line.
    pub fn least(&self, a: Vec3, b: Vec3) -> f32 {
        (0..=4)
            .map(|i| a.lerp(b, i as f32 / 4.))
            .map(|p| self.at(p.x, p.z))
            .fold(f32::INFINITY, f32::min)
    }
}

/// One step down from a floor: two corners at the height of its top.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tread {
    pub low: Vec3,
    pub high: Vec3,
    /// The way down.
    pub down: Vec3,
}

/// How much further in than the last each step begins.
const RUN: f32 = 0.29;

pub(super) fn treads(bp: &Blueprint, land: &Land) -> Vec<Tread> {
    let style = style_for(bp.era, bp.culture);
    let mut out = Vec::new();
    for (edge, facing) in bp.stairs() {
        let (dx, dz) = facing.step();
        let down = Vec3::new(f32::from(dx), 0., f32::from(dz));
        let u = match edge.axis {
            WallAxis::Horizontal => Vec3::X,
            WallAxis::Vertical => Vec3::Z,
        };
        let o = Vec3::new(f32::from(edge.x), style.floor_height, f32::from(edge.z))
            + down * (style.wall_thickness * 0.5 + 0.05);
        for i in 0..18 {
            let top = style.floor_height - 0.165 * (i + 1) as f32;
            let a = o + down * (RUN * i as f32) + u * 0.02;
            let mid = a + u * 0.48 + down * RUN * 0.5;
            if top <= land.at(mid.x, mid.z) + 0.03 {
                break;
            }
            let c = a + u * 0.96 + down * (RUN + 0.03);
            out.push(Tread {
                low: a.min(c).with_y(top),
                high: a.max(c).with_y(top),
                down,
            });
        }
    }
    out
}

/// One metre of wall.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bay {
    pub edge: WallEdge,
    pub kind: WallKind,
    /// Its foot at the start of the edge, and the way it runs.
    pub o: Vec3,
    pub u: Vec3,
    /// Towards the open air, or either way for a wall between two rooms.
    pub out: Vec3,
    pub outer: bool,
    /// Nothing goes on straight at its start and end.
    pub ends: [bool; 2],
    /// A corner of the house is at its start or end.
    pub corner: [bool; 2],
    /// The rooms on the `out` side and on the other.
    pub rooms: [Option<RoomKind>; 2],
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Post {
    pub at: Vec3,
    /// Two walls meet at an angle here.
    pub corner: bool,
    /// Under a porch, with no wall.
    pub porch: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// Open air: the roof goes on past the wall.
    Free,
    /// Partly against a lower wing.
    Part,
    /// Under or against another wing altogether.
    None,
}

/// A part of the house under one straight ridge.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wing {
    /// The corner at the height of the wall plate, the way of the ridge and
    /// the way across.
    pub o: Vec3,
    pub a: Vec3,
    pub b: Vec3,
    pub long: f32,
    pub wide: f32,
    pub ends: [End; 2],
    pub hip: [bool; 2],
}

/// One side of a roof. `s` runs along the eave and `t` up the slope.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slope {
    pub o: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub nor: Vec3,
    pub long: f32,
    pub high: f32,
    /// How much shorter it is at each end a metre further up.
    pub cut: [f32; 2],
}

impl Slope {
    pub fn at(&self, s: f32, t: f32) -> Vec3 {
        self.o + self.along * s + self.up * t
    }
    pub fn span(&self, t: f32) -> [f32; 2] {
        [self.cut[0] * t, self.long - self.cut[1] * t]
    }
}

pub(super) struct Frame {
    pub make: Make,
    pub style: ArchitecturalStyle,
    pub bays: Vec<Bay>,
    pub posts: Vec<Post>,
    pub wings: Vec<Wing>,
    pub joined: bool,
    /// The height of the floor and of the wall plate, and half a wall.
    pub floor: f32,
    pub plate: f32,
    pub half: f32,
    pub over: f32,
    pub pitch: f32,
    pub flat: bool,
    /// How far over the wall plate the roof begins, so that its rafters lie
    /// on the plate and not in it.
    pub lift: f32,
    /// Boards or coffers at the height of the walls instead of open rafters.
    pub ceiling: bool,
    pub cells: BTreeMap<(i8, i8), RoomKind>,
    /// There are rooms above.
    pub over_rooms: bool,
    /// Its walls are of dressed stone, whatever those round it are of.
    pub church: bool,
}

pub(super) fn make_of(style: &ArchitecturalStyle, roof: RoofProfile) -> Make {
    if style.era == Era::Paleolithic || roof == RoofProfile::DomedYurt {
        return Make::Hut;
    }
    match style.era {
        Era::Classical | Era::Renaissance => Make::Classic,
        Era::Medieval => Make::Framed,
        Era::Industrial => Make::Brick,
        Era::Modern => Make::Modern,
        _ => Make::Daub,
    }
}

impl Frame {
    pub fn new(bp: &Blueprint) -> Self {
        let style = style_for(bp.era, bp.culture);
        let roof = if style.era == Era::Paleolithic {
            RoofProfile::DomedYurt
        } else {
            style.resolve_roof(bp.roof)
        };
        let make = make_of(&style, roof);
        let (pitch, over): (f32, f32) = match (make, roof) {
            (Make::Hut, _) => (0.7, 0.30),
            (_, RoofProfile::SteepThatch) => (0.86, 0.48),
            (Make::Daub, _) => (0.80, 0.46),
            (Make::Classic, _) => (0.42, 0.44),
            (Make::Framed, _) => (0.84, 0.36),
            (Make::Brick, _) => (0.72, 0.30),
            (Make::Modern, _) => (0.45, 0.50),
        };
        let floor = style.floor_height;
        let mut style = style;
        // A church is of stone where the houses are of logs.
        let stone =
            bp.purpose == Purpose::Church || bp.purpose == Purpose::Keep && make == Make::Framed;
        style.log_courses &= !stone;
        let mut frame = Self {
            make,
            style,
            bays: Vec::new(),
            posts: Vec::new(),
            wings: Vec::new(),
            joined: false,
            floor,
            plate: floor + style.wall_height,
            half: style.wall_thickness * 0.5,
            over,
            pitch,
            flat: roof == RoofProfile::FlatModern,
            lift: match make {
                _ if roof == RoofProfile::FlatModern => 0.,
                Make::Framed | Make::Daub => 0.30,
                _ => 0.17,
            },
            ceiling: matches!(make, Make::Classic | Make::Brick | Make::Modern)
                || roof == RoofProfile::FlatModern,
            cells: bp.cells.clone(),
            over_rooms: bp.floors > 1 && !bp.purpose.sacred(),
            church: stone,
        };
        frame.lay_walls(bp);
        frame.lay_wings(roof == RoofProfile::Hip);
        frame
    }

    fn indoor(&self, c: (i8, i8)) -> bool {
        self.cells.get(&c).is_some_and(|k| k.is_indoor())
    }

    fn lay_walls(&mut self, bp: &Blueprint) {
        let next = |e: WallEdge, d: i8| match e.axis {
            WallAxis::Horizontal => WallEdge { x: e.x + d, ..e },
            WallAxis::Vertical => WallEdge { z: e.z + d, ..e },
        };
        let mut at: BTreeMap<(i8, i8), u8> = BTreeMap::new();
        for (&edge, &kind) in &bp.walls {
            let [a, b] = edge.neighbors();
            let (ia, ib) = (self.indoor(a), self.indoor(b));
            let (u, v) = match edge.axis {
                WallAxis::Horizontal => (Vec3::X, Vec3::Z),
                WallAxis::Vertical => (Vec3::Z, Vec3::X),
            };
            let out = if ia && !ib { v } else { -v };
            let rooms = if out == v { [b, a] } else { [a, b] };
            let foot = (edge.x, edge.z);
            let head = match edge.axis {
                WallAxis::Horizontal => (edge.x + 1, edge.z),
                WallAxis::Vertical => (edge.x, edge.z + 1),
            };
            let outer = ia != ib;
            for p in [foot, head] {
                let e = at.entry(p).or_default();
                *e |= if edge.axis == WallAxis::Horizontal {
                    1
                } else {
                    2
                };
            }
            self.bays.push(Bay {
                edge,
                kind,
                o: Vec3::new(f32::from(edge.x), self.floor, f32::from(edge.z)),
                u,
                out,
                outer,
                ends: [-1, 1].map(|d| !bp.walls.contains_key(&next(edge, d))),
                corner: [false; 2],
                rooms: rooms.map(|c| self.cells.get(&c).copied()),
            });
        }
        for bay in &mut self.bays {
            let foot = (bay.edge.x, bay.edge.z);
            let head = (foot.0 + bay.u.x as i8, foot.1 + bay.u.z as i8);
            bay.corner = [foot, head].map(|p| at.get(&p).is_some_and(|e| *e == 3));
        }
        let floor = self.floor;
        let spot = |p: (i8, i8)| Vec3::new(f32::from(p.0), floor, f32::from(p.1));
        for (&p, &ways) in &at {
            self.posts.push(Post {
                at: spot(p),
                corner: ways == 3,
                porch: false,
            });
        }
        if bp.upper_view() {
            return;
        }
        for (p, corner) in bp.porch_posts() {
            self.posts.push(Post {
                at: spot(p),
                corner,
                porch: true,
            });
        }
    }

    fn lay_wings(&mut self, hipped: bool) {
        let Some(&first) = self.cells.keys().next() else {
            return;
        };
        let (mut low, mut high) = (first, first);
        for &(x, z) in self.cells.keys() {
            low = (low.0.min(x), low.1.min(z));
            high = (high.0.max(x), high.1.max(z));
        }
        // One continuous roof over communicating wings. Keep special
        // roofs and open porches on their own construction paths.
        if self.make != Make::Hut
            && !self.church
            && low.0 >= 0
            && low.1 >= 0
            && high.0.max(high.1) < chronicles_build::MAX_GRID
            && self.cells.len() < (high.0 - low.0 + 1) as usize * (high.1 - low.1 + 1) as usize
            && self.cells.values().all(|r| r.is_indoor())
        {
            self.joined = true;
            self.ceiling = true;
            return;
        }
        let by_x = high.0 - low.0 >= high.1 - low.1;
        let has = |i: i8, j: i8| self.cells.contains_key(&if by_x { (i, j) } else { (j, i) });
        let (i0, i1, j0, j1) = if by_x {
            (low.0, high.0, low.1, high.1)
        } else {
            (low.1, high.1, low.0, high.0)
        };
        let runs = |i: i8| {
            let mut out: Vec<(i8, i8)> = Vec::new();
            for j in j0..=j1 {
                if !has(i, j) {
                    continue;
                }
                match out.last_mut() {
                    Some(r) if r.1 == j => r.1 = j + 1,
                    _ => out.push((j, j + 1)),
                }
            }
            out
        };
        // (start, end, span)
        let mut spans: Vec<(i8, i8, (i8, i8))> = Vec::new();
        for i in i0..=i1 {
            for r in runs(i) {
                match spans.iter_mut().find(|s| s.1 == i && s.2 == r) {
                    Some(s) => s.1 = i + 1,
                    None => spans.push((i, i + 1, r)),
                }
            }
        }
        for &(s0, s1, r) in &spans {
            let end = |i: i8| {
                if i < i0 || i > i1 {
                    return End::Free;
                }
                let beside: Vec<_> = runs(i)
                    .into_iter()
                    .filter(|q| q.0 < r.1 && q.1 > r.0)
                    .collect();
                if beside.is_empty() {
                    End::Free
                } else if beside.iter().any(|q| q.0 <= r.0 && q.1 >= r.1) {
                    End::None
                } else {
                    End::Part
                }
            };
            let ends = [end(s0 - 1), end(s1)];
            let (long, wide) = (f32::from(s1 - s0), f32::from(r.1 - r.0));
            let (a, b) = if by_x {
                (Vec3::X, Vec3::Z)
            } else {
                (Vec3::Z, Vec3::X)
            };
            self.wings.push(Wing {
                o: a * f32::from(s0) + b * f32::from(r.0) + Vec3::Y * (self.plate + self.lift),
                a,
                b,
                long,
                wide,
                ends,
                hip: ends.map(|e| hipped && e == End::Free && long >= wide),
            });
        }
    }

    /// The sides of a wing's roof: the two long ones, then its hips.
    pub fn slopes(&self, w: &Wing) -> Vec<Slope> {
        let (sin, cos) = self.pitch.sin_cos();
        let mut out = Vec::new();
        let gable = |e: End| if e == End::Free { self.over * 0.85 } else { 0. };
        let past = [0, 1].map(|k| {
            if w.hip[k] {
                self.over
            } else {
                gable(w.ends[k])
            }
        });
        let cut = w.hip.map(|h| if h { cos } else { 0. });
        let wall = self.over / cos;
        let high = (w.wide * 0.5 + self.over) / cos;
        for side in [0, 1] {
            let (edge, inward) = if side == 0 { (0., w.b) } else { (w.wide, -w.b) };
            let up = inward * cos + Vec3::Y * sin;
            let o = w.o + w.b * edge - w.a * past[0] - up * wall;
            out.push(Slope {
                o,
                along: w.a,
                up,
                nor: Vec3::Y * cos - inward * sin,
                long: w.long + past[0] + past[1],
                high,
                cut,
            });
        }
        for k in [0, 1] {
            if !w.hip[k] {
                continue;
            }
            let (edge, inward) = if k == 0 { (0., w.a) } else { (w.long, -w.a) };
            let up = inward * cos + Vec3::Y * sin;
            out.push(Slope {
                o: w.o + w.a * edge - w.b * self.over - up * wall,
                along: w.b,
                up,
                nor: Vec3::Y * cos - inward * sin,
                long: w.wide + 2. * self.over,
                high,
                cut: [cos; 2],
            });
        }
        out
    }

    /// Where a ridge starts and ends.
    pub fn ridge(&self, w: &Wing) -> [Vec3; 2] {
        let rise = w.wide * 0.5 * self.pitch.tan();
        let top = w.o + w.b * (w.wide * 0.5) + Vec3::Y * rise;
        let past = |k: usize| {
            if w.hip[k] {
                -w.wide * 0.5
            } else if w.ends[k] == End::Free {
                self.over * 0.85
            } else {
                0.
            }
        };
        [top - w.a * past(0), top + w.a * (w.long + past(1))]
    }

    /// How far a place is from the open air, for a roof that swells.
    pub(super) fn deep(&self, x: f32, z: f32) -> f32 {
        let (i, j) = (x.floor() as i32, z.floor() as i32);
        let has = |i: i32, j: i32| {
            i8::try_from(i)
                .ok()
                .zip(i8::try_from(j).ok())
                .is_some_and(|c| self.cells.contains_key(&c))
        };
        let mut best = f32::INFINITY;
        for dj in -6..=6 {
            for di in -6..=6 {
                let (u, v) = (i + di, j + dj);
                if has(u, v) {
                    continue;
                }
                let (u, v) = (u as f32, v as f32);
                let d = Vec2::new(
                    (u - x).max(x - u - 1.).max(0.),
                    (v - z).max(z - v - 1.).max(0.),
                );
                best = best.min(d.length());
            }
        }
        best
    }

    /// The top of a hut over a place, above the ground it stands on.
    pub fn dome(&self, x: f32, z: f32) -> f32 {
        let d = self.deep(x, z);
        let foot = self.plate - 0.62;
        let t = (d / 2.6).min(1.);
        foot + (self.style.roof_rise + 0.95) * (1. - (1. - t).powf(2.1))
    }

    /// The highest a head may go over a place, above the ground.
    pub fn head(&self, x: f32, z: f32) -> f32 {
        if self.make == Make::Hut {
            return self.dome(x, z) - 0.16;
        }
        if self.ceiling || self.flat || self.over_rooms {
            return self.plate - 0.20;
        }
        let p = Vec3::new(x, 0., z);
        let tan = self.pitch.tan();
        self.wings
            .iter()
            .filter_map(|w| {
                let (s, t) = ((p - w.o).dot(w.a), (p - w.o).dot(w.b));
                let inside =
                    (-0.01..=w.long + 0.01).contains(&s) && (-0.01..=w.wide + 0.01).contains(&t);
                let mut d = t.min(w.wide - t);
                if w.hip[0] {
                    d = d.min(s);
                }
                if w.hip[1] {
                    d = d.min(w.long - s);
                }
                inside.then(|| self.plate + self.lift + d.max(0.) * tan)
            })
            .fold(self.plate, f32::max)
            - 0.30
    }
}
