//! Towns drawn from a seed: a camp of clans round their fires, a grid with a
//! forum, or crooked streets inside a wall. The land says where one can walk
//! and build; streets come first and houses fill what is left along them,
//! each with its door to the street.
use crate::style::{FoundationKind, style_for};
use crate::{
    Blueprint, Facing, Fixture, FixtureKind, Purpose, RoofStyle, RoomKind, WallAxis, WallEdge,
    adapt_to_era_culture, mix,
};
use chronicles_core::{GroundPoint, WalkRect};
use chronicles_mind::culture::CultureKey;
use chronicles_mind::era::Era;
use chronicles_mind::standing::Standing;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

/// What the weather asks of those who build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clime {
    /// Long winters: logs and steep roofs.
    Cold,
    Mild,
    /// Little rain: clay walls, and flat roofs to sleep on.
    Dry,
    /// Rain all year: deep eaves of straw.
    Wet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// Huts round the fires of their clans.
    Camp,
    /// Straight streets round a forum.
    Grid,
    /// Streets that grew by themselves, and a wall.
    Grown,
}

impl Pattern {
    pub fn of(era: Era) -> Self {
        match era {
            Era::Paleolithic | Era::Neolithic => Self::Camp,
            Era::Medieval | Era::Renaissance | Era::IronAge => Self::Grown,
            _ => Self::Grid,
        }
    }

    /// How far from its middle such a place reaches, in metres.
    pub fn reach(self, standing: Standing) -> i32 {
        let k = standing as usize;
        match self {
            Self::Camp => [40, 43, 62, 80, 98, 115][k],
            Self::Grid => [44, 58, 62, 82, 98, 113][k],
            Self::Grown => [46, 55, 62, 80, 102, 115][k],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    Square,
    Main,
    Lane,
    /// Trodden ground between a street and the houses.
    Yard,
}

/// What stands about in a town.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThingKind {
    Fire,
    HideRack,
    Bones,
    Menhir,
    Fountain,
    Statue,
    Column,
    Well,
    Stall,
    Cart,
    Barrels,
    Woodpile,
    Garden,
    Torch,
    /// Water to drink from.
    Basin,
    /// Somebody of stone on a horse.
    Rider,
    /// A head and shoulders on a post.
    Bust,
    /// A stone where gifts are burnt.
    Altar,
    Obelisk,
    /// A stone cross on steps.
    Cross,
    /// A small house for a saint or a god.
    Shrine,
    Bench,
    /// Boxes, baskets and sacks that wait to be carried.
    Crates,
    /// A trunk with carved faces.
    Totem,
    Sundial,
    /// A hearth with an anvil before it, or a stone to strike blades on.
    Forge,
    /// Sails on a tower, out where the wind is.
    Windmill,
    /// Hay on a pole, on the fields.
    Haystack,
}

impl ThingKind {
    /// Half of what it takes, across and along, in decimetres.
    pub fn half(self) -> (i32, i32) {
        match self {
            Self::Fire => (7, 7),
            Self::HideRack => (10, 3),
            Self::Bones | Self::Barrels => (6, 6),
            Self::Menhir | Self::Column => (4, 4),
            Self::Fountain => (15, 15),
            Self::Statue => (7, 7),
            Self::Well => (9, 9),
            Self::Stall => (13, 8),
            Self::Cart => (8, 14),
            Self::Woodpile => (10, 5),
            Self::Garden => (0, 0),
            Self::Torch => (1, 1),
            Self::Basin => (8, 5),
            Self::Rider => (8, 15),
            Self::Bust | Self::Totem => (4, 4),
            Self::Altar => (9, 6),
            Self::Obelisk => (7, 7),
            Self::Cross => (11, 11),
            Self::Shrine => (6, 5),
            Self::Bench => (9, 3),
            Self::Crates => (9, 6),
            Self::Sundial => (5, 5),
            Self::Forge => (10, 7),
            Self::Windmill => (24, 24),
            Self::Haystack => (12, 12),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thing {
    pub kind: ThingKind,
    /// Its middle, in metres.
    pub at: [f32; 2],
    /// Where its front looks.
    pub facing: Facing,
    pub seed: u64,
}

/// A straight piece of the town wall, or the way through it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub gate: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Town {
    pub era: Era,
    pub pattern: Pattern,
    pub standing: Standing,
    pub clime: Clime,
    /// Nothing of it lies farther from the middle than this, in metres.
    pub reach: i32,
    pub seed: u64,
    /// By the metre.
    pub ways: BTreeMap<(i32, i32), Way>,
    pub houses: Vec<Blueprint>,
    pub things: Vec<Thing>,
    pub wall: Vec<Stretch>,
    pub towers: Vec<[f32; 2]>,
    /// Where the roads to elsewhere begin.
    pub gates: Vec<[f32; 2]>,
    /// The squares of its quarters, besides the one in the middle.
    pub quarters: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Free,
    /// Water, a cliff, the wall, or outside of it.
    Shut,
    Way,
    Yard,
    House,
}

struct Ground<'a> {
    high: &'a dyn Fn(i32, i32) -> Option<f32>,
    taken: Vec<Use>,
    reach: i32,
}

impl Ground<'_> {
    fn at(&self, x: i32, z: i32) -> Use {
        let n = self.reach;
        if x.abs().max(z.abs()) > n {
            return Use::Shut;
        }
        self.taken[((z + n) * (2 * n + 1) + x + n) as usize]
    }
    fn set(&mut self, x: i32, z: i32, to: Use) {
        let n = self.reach;
        if x.abs().max(z.abs()) <= n {
            self.taken[((z + n) * (2 * n + 1) + x + n) as usize] = to;
        }
    }
}

struct Draw<'a> {
    seed: u64,
    count: i64,
    g: Ground<'a>,
    town: Town,
}

/// Draw a town in a mild land. `high` gives the height of a metre of land, or
/// nothing where it is under water or too steep.
pub fn lay_out(
    seed: u64,
    era: Era,
    culture: CultureKey,
    high: &dyn Fn(i32, i32) -> Option<f32>,
) -> Town {
    plan(seed, era, culture, (Standing::Town, Clime::Mild), high)
}

/// Draw a place of any standing, as its weather asks for.
pub fn plan(
    seed: u64,
    era: Era,
    culture: CultureKey,
    of: (Standing, Clime),
    high: &dyn Fn(i32, i32) -> Option<f32>,
) -> Town {
    let mut d = streets(seed, era, of, high);
    d.landmarks(culture);
    d.parishes(culture);
    d.fill(culture);
    d.furnish();
    d.town
}

/// Where the roads out of such a town begin, whatever land it lies on.
pub fn gates(seed: u64, era: Era, standing: Standing) -> Vec<[f32; 2]> {
    streets(seed, era, (standing, Clime::Mild), &|_, _| Some(0.))
        .town
        .gates
}

fn streets<'a>(
    seed: u64,
    era: Era,
    (standing, clime): (Standing, Clime),
    high: &'a dyn Fn(i32, i32) -> Option<f32>,
) -> Draw<'a> {
    let pattern = Pattern::of(era);
    let reach = pattern.reach(standing);
    let side = 2 * reach + 1;
    let taken = (0..side * side)
        .map(|k| {
            let (x, z) = (k % side - reach, k / side - reach);
            if high(x, z).is_some() {
                Use::Free
            } else {
                Use::Shut
            }
        })
        .collect();
    let mut d = Draw {
        seed,
        count: 0,
        g: Ground { high, taken, reach },
        town: Town {
            era,
            pattern,
            standing,
            clime,
            reach,
            seed,
            ways: BTreeMap::new(),
            houses: Vec::new(),
            things: Vec::new(),
            wall: Vec::new(),
            towers: Vec::new(),
            gates: Vec::new(),
            quarters: Vec::new(),
        },
    };
    match pattern {
        Pattern::Camp => d.camp(),
        Pattern::Grid => d.grid(),
        Pattern::Grown => d.grown(),
    }
    d
}

impl Draw<'_> {
    fn roll(&mut self) -> f32 {
        self.count += 1;
        mix(self.seed, self.count, 0, 0x70A1)
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }

    fn pick(&mut self, a: i8, b: i8) -> i8 {
        let v = self.between(f32::from(a), f32::from(b) + 0.999);
        (v as i8).min(b)
    }

    /// Make a round spot of street.
    fn stamp(&mut self, x: f32, z: f32, r: f32, way: Way) {
        let n = r.ceil() as i32 + 1;
        let (i, j) = (x.floor() as i32, z.floor() as i32);
        for dz in -n..=n {
            for dx in -n..=n {
                let c = (i + dx, j + dz);
                let far = (c.0 as f32 + 0.5 - x).hypot(c.1 as f32 + 0.5 - z);
                if far <= r {
                    self.pave(c, way);
                }
            }
        }
    }

    fn pave(&mut self, c: (i32, i32), way: Way) {
        if matches!(self.g.at(c.0, c.1), Use::Free | Use::Way) {
            self.g.set(c.0, c.1, Use::Way);
            let w = self.town.ways.entry(c).or_insert(way);
            *w = (*w).min(way);
        }
    }

    fn line(&mut self, a: [f32; 2], b: [f32; 2], r: f32, way: Way) {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (long * 2.).ceil().max(1.) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.stamp(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, r, way);
        }
    }

    fn camp(&mut self) {
        // One great fire, and round it the places of the clans.
        self.stamp(0., 0., 8.5, Way::Square);
        let turn = self.between(0., TAU);
        const RINGS: [(f32, i32); 5] = [(23., 6), (42., 11), (60., 16), (78., 21), (95., 26)];
        let rings = (self.town.standing as usize).max(1);
        for (ring, &(far, n)) in RINGS.iter().enumerate().take(rings) {
            let last = ring + 1 == rings;
            for i in 0..n {
                let a = turn
                    + (i as f32 + 0.5 * ring as f32) * TAU / n as f32
                    + self.between(-0.16, 0.16);
                let far = far + self.between(-2.5, 2.5);
                let p = [a.cos() * far, a.sin() * far];
                let r = self.between(2.9, 4.2);
                self.stamp(p[0], p[1], r, Way::Main);
                let kind = if i % 3 == 0 {
                    ThingKind::Bones
                } else {
                    ThingKind::Fire
                };
                self.thing(kind, p, Facing::South);
                // A path to those who live nearer to the middle.
                let from = if ring == 0 {
                    [0., 0.]
                } else {
                    let (near, m) = (RINGS[ring - 1].0, RINGS[ring - 1].1 as f32);
                    let half = if ring > 1 {
                        0.5 * (ring - 1) as f32
                    } else {
                        0.
                    };
                    let b = turn + (((a - turn) * m / TAU - half).round() + half) * TAU / m;
                    [b.cos() * near, b.sin() * near]
                };
                let bend = self.between(-3., 3.);
                let mid = [
                    (p[0] + from[0]) * 0.5 - a.sin() * bend,
                    (p[1] + from[1]) * 0.5 + a.cos() * bend,
                ];
                self.line(from, mid, 1.1, Way::Lane);
                self.line(mid, p, 1.1, Way::Lane);
                if last && i % (n / 3) == 0 && self.town.gates.len() < 3 {
                    let out = (far + 9.) / far;
                    self.town.gates.push([p[0] * out, p[1] * out]);
                }
            }
        }
        let far = [31., 34., 53., 71., 89., 106.][self.town.standing as usize];
        self.shut_outside(|x, z| x.hypot(z) > far);
    }

    fn grid(&mut self) {
        let standing = self.town.standing;
        let k = standing as usize;
        // So many streets on each side of the forum, and none beyond.
        let (most, end) = [(1, 56.), (2, 56.), (4, 56.), (5, 72.), (6, 88.), (7, 102.)][k];
        let forum = [
            self.between(11., 14.).round(),
            self.between(9., 11.).round(),
        ];
        let block = [
            self.between(17., 23.).round(),
            self.between(16., 19.).round(),
        ];
        let lines = |k: usize| -> Vec<f32> {
            let first = forum[k] + 1.5;
            (0..most)
                .map(|i| first + i as f32 * (block[k] + 3.))
                .filter(|v| *v < end)
                .collect()
        };
        let (xs, zs) = (lines(0), lines(1));
        let far = [xs[xs.len() - 1], zs[zs.len() - 1]];
        for z in -(forum[1] as i32)..forum[1] as i32 {
            for x in -(forum[0] as i32)..forum[0] as i32 {
                self.pave((x, z), Way::Square);
            }
        }
        // The two great streets go out by the gates.
        self.line([-far[0] - 9., 0.], [far[0] + 9., 0.], 2.3, Way::Main);
        self.line([0., -far[1] - 9.], [0., far[1] + 9.], 2.3, Way::Main);
        for s in [-1., 1.] {
            for x in &xs {
                self.line([s * x, -far[1]], [s * x, far[1]], 1.5, Way::Lane);
            }
            for z in &zs {
                self.line([-far[0], s * z], [far[0], s * z], 1.5, Way::Lane);
            }
        }
        // Without a wall there are houses beyond the last street as well.
        let walled = standing >= Standing::Town;
        let more = if walled { 4.5 } else { 13. };
        let (w, h) = (far[0] + more, far[1] + more);
        self.town.gates = vec![[-w, 0.], [w, 0.], [0., -h], [0., h]];
        // Each quarter of a great city has a market of its own.
        let quarters = [0, 0, 0, 2, 4, 6][k];
        for i in 0..quarters * 3 {
            if self.town.quarters.len() >= quarters {
                break;
            }
            let (s, t) = ([-1., 1.][i % 2], [-1., 1.][(i / 2) % 2]);
            let (a, b) = (self.roll(), self.roll());
            let middle = |v: &[f32], r: f32| {
                let j = 1 + (r * (v.len() - 2) as f32) as usize;
                (v[j.min(v.len() - 1)] + v[j - 1]) * 0.5
            };
            let at = [s * middle(&xs, a), t * middle(&zs, b)];
            self.quarter(at);
        }
        let c = [[-w, -h], [w, -h], [w, h], [-w, h]];
        if walled {
            self.enclose(&c);
        }
        self.shut_outside(|x, z| x.abs() > w - 1.6 || z.abs() > h - 1.6);
    }

    fn grown(&mut self) {
        let standing = self.town.standing;
        let k = standing as usize;
        let grand = [0.62, 0.86, 1., 1.1, 1.22, 1.36][k];
        let size = [
            self.between(9.5, 12.) * grand,
            self.between(8.5, 11.) * grand,
        ];
        let lean = self.between(-0.5, 0.5);
        let n = (14. * grand).ceil() as i32;
        for z in -n..n {
            for x in -n..n {
                let (u, v) = (x as f32 + 0.5, z as f32 + 0.5);
                let (u, v) = (u + v * lean * 0.4, v - u * lean * 0.3);
                if (u / size[0]).abs().powi(3) + (v / size[1]).abs().powi(3) < 1. {
                    self.pave((x, z), Way::Square);
                }
            }
        }
        let phase = [self.between(0., TAU), self.between(0., TAU)];
        // Where the houses end, with a wall or without one.
        let end: f32 = [35., 44., 52., 69., 91., 104.][k];
        let bulge = (52. / end).min(1.);
        let swell = move |a: f32| {
            1. + bulge * 0.10 * (2. * a + phase[0]).sin() + bulge * 0.06 * (3. * a + phase[1]).sin()
        };
        const RINGS: [(f32, f32); 5] = [(25., 1.5), (41., 1.4), (65., 1.5), (80., 1.4), (93., 1.4)];
        let rings: &[(f32, f32)] = match standing {
            Standing::Hamlet => &[],
            Standing::Village => &[(27., 1.4)],
            Standing::Town => &RINGS[..2],
            Standing::LargeTown => &[(25., 1.5), (41., 1.4), (57., 1.4)],
            Standing::City => &RINGS[..4],
            Standing::Capital => &RINGS,
        };
        let (few, many) = [(2, 3), (3, 4), (4, 6), (5, 6), (5, 7), (6, 8)][k];
        let n = self.pick(few, many);
        let turn = self.between(0., TAU);
        let mut spokes = Vec::new();
        let far = self.town.reach;
        let wide = if standing >= Standing::City { 2.4 } else { 1.9 };
        let quarters = [0, 0, 0, 2, 4, 6][k];
        for i in 0..n {
            let a = turn + f32::from(i) * TAU / f32::from(n) + self.between(-0.22, 0.22);
            let (bend, first) = (self.between(0.10, 0.24), self.between(0., TAU));
            let mut last = [0., 0.];
            let on = |r: f32| {
                let b = a + bend * ((r * 0.075 + first).sin() - first.sin());
                ([b.cos() * r, b.sin() * r], b)
            };
            for k in 0..=far {
                let (p, _) = on(k as f32);
                self.line(last, p, wide, Way::Main);
                last = p;
            }
            let (_, b) = on(end);
            self.town.gates.push(on(end * swell(b) + 3.).0);
            // Where a great street crosses a ring there is a market.
            if quarters > 0 {
                let r = rings[2 + usize::from(i % 2 == 1 && rings.len() > 4) * 2].0;
                if self.town.quarters.len() < quarters {
                    let (_, b) = on(r);
                    self.quarter(on(r * swell(b)).0);
                }
            }
            spokes.push(a);
        }
        for &(r, wide) in rings {
            let mut last = None;
            for k in 0..=90 {
                let a = k as f32 / 90. * TAU;
                let r = r * swell(a);
                let p = [a.cos() * r, a.sin() * r];
                if let Some(q) = last {
                    self.line(q, p, wide, Way::Lane);
                }
                last = Some(p);
            }
        }
        // Alleys where two streets are far apart, more of them farther out.
        for (ring, pair) in rings.windows(2).enumerate() {
            for i in 0..spokes.len() {
                let next = spokes.get(i + 1).copied().unwrap_or(spokes[0] + TAU);
                let arc = (next - spokes[i]) * pair[0].0;
                let count = if ring == 0 {
                    1
                } else {
                    (arc / 27.).round().max(1.) as i32
                };
                for j in 0..count {
                    let t = (j as f32 + self.between(0.36, 0.64)) / count as f32;
                    let a = spokes[i] + (next - spokes[i]) * t;
                    let b = a + self.between(-0.10, 0.10) * (25. / pair[0].0);
                    let (r, s) = (pair[0].0 * swell(a), pair[1].0 * swell(b));
                    self.line(
                        [a.cos() * r, a.sin() * r],
                        [b.cos() * s, b.sin() * s],
                        1.1,
                        Way::Lane,
                    );
                }
            }
        }
        let ring = |r: f32| -> Vec<[f32; 2]> {
            let n = (20. * r / 52.).round();
            (0..n as i32)
                .map(|k| {
                    let a = k as f32 / n * TAU;
                    let r = r * swell(a);
                    [a.cos() * r, a.sin() * r]
                })
                .collect()
        };
        if standing >= Standing::City {
            // The wall from when it was smaller still stands within.
            const OLD: f32 = 53.;
            self.enclose(&ring(OLD));
            self.shut_outside(|x, z| (x.hypot(z) - OLD * swell(z.atan2(x))).abs() < 1.7);
        }
        if standing >= Standing::Town {
            self.enclose(&ring(end));
            self.shut_outside(|x, z| x.hypot(z) > end * swell(z.atan2(x)) - 2.2);
        } else {
            self.shut_outside(|x, z| x.hypot(z) > end * swell(z.atan2(x)));
        }
    }

    /// A small square of its own for a part of the town, if there is land.
    fn quarter(&mut self, at: [f32; 2]) {
        const R: i32 = 6;
        let c = (at[0].floor() as i32, at[1].floor() as i32);
        let dry = (-R..=R).all(|x| (-R..=R).all(|z| (self.g.high)(c.0 + x, c.1 + z).is_some()));
        let apart = |q: &[f32; 2]| (q[0] - at[0]).hypot(q[1] - at[1]) > 26.;
        if dry && self.town.quarters.iter().all(apart) {
            self.stamp(at[0], at[1], 6.6, Way::Square);
            self.town.quarters.push(at);
        }
    }

    /// A wall from corner to corner, open where streets go through.
    fn enclose(&mut self, corners: &[[f32; 2]]) {
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            let long = (b[0] - a[0]).hypot(b[1] - a[1]);
            let n = (long / 1.5).round().max(1.) as i32;
            let at = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let mut run: Option<Stretch> = None;
            let mut ditch = 0;
            // Or the last piece has come as far as here.
            let firm = self.town.wall.last().is_some_and(|w| w.b == *a)
                || (self.g.high)(a[0].floor() as i32, a[1].floor() as i32).is_some();
            for k in 0..n {
                let (p, q) = (at(k as f32 / n as f32), at((k + 1) as f32 / n as f32));
                let c = [
                    ((p[0] + q[0]) * 0.5).floor() as i32,
                    ((p[1] + q[1]) * 0.5).floor() as i32,
                ];
                let near = |r: i32, f: &dyn Fn(i32, i32) -> bool| {
                    (-r..=r).any(|dz| (-r..=r).any(|dx| f(c[0] + dx, c[1] + dz)))
                };
                let gate = near(1, &|x, z| self.g.at(x, z) == Use::Way);
                // It stops at the bank of a river.
                let dry = c[0].abs().max(c[1].abs()) > self.g.reach
                    || (self.g.high)(c[0], c[1]).is_some();
                // It goes on over a ditch.
                if !dry && ditch < 4 && run.is_some() {
                    ditch += 1;
                    continue;
                }
                let over = std::mem::take(&mut ditch) > 0;
                match &mut run {
                    Some(r) if dry && r.gate == gate => r.b = q,
                    _ => {
                        let last = run.take();
                        let a = match &last {
                            Some(r) if over => r.b,
                            // The ditch lies right behind the corner.
                            None if k <= 4 && firm => *a,
                            _ => p,
                        };
                        self.town.wall.extend(last);
                        run = dry.then_some(Stretch { a, b: q, gate });
                    }
                }
            }
            if let Some(r) = run.as_mut().filter(|_| ditch > 0) {
                r.b = b;
            }
            self.town.wall.extend(run);
            let c = (a[0].floor() as i32, a[1].floor() as i32);
            if (self.g.high)(c.0, c.1).is_some() && self.g.at(c.0, c.1) != Use::Way {
                self.town.towers.push(*a);
            }
        }
        // A gate in a corner of the wall is one gate, not two halves.
        let mut whole: Vec<Stretch> = Vec::new();
        for s in std::mem::take(&mut self.town.wall) {
            match whole.last_mut() {
                Some(w) if w.gate && s.gate && w.b == s.a => w.b = s.b,
                _ => whole.push(s),
            }
        }
        self.town.wall = whole;
    }

    fn shut_outside(&mut self, out: impl Fn(f32, f32) -> bool) {
        let n = self.g.reach;
        for z in -n..=n {
            for x in -n..=n {
                if out(x as f32 + 0.5, z as f32 + 0.5) && self.g.at(x, z) == Use::Free {
                    self.g.set(x, z, Use::Shut);
                }
            }
        }
    }

    fn thing(&mut self, kind: ThingKind, at: [f32; 2], facing: Facing) {
        let seed = self.seed ^ (self.town.things.len() as u64).wrapping_mul(0x9E37_79B9);
        self.town.things.push(Thing {
            kind,
            at,
            facing,
            seed,
        });
    }

    /// Places on a street where a front could be, the middle of town first.
    fn fronts(&mut self, only: Option<Way>) -> Vec<((i32, i32), Facing)> {
        let mut out = Vec::new();
        for (&(x, z), &way) in &self.town.ways {
            if only.is_some_and(|w| w != way) {
                continue;
            }
            for f in [Facing::North, Facing::East, Facing::South, Facing::West] {
                let (dx, dz) = f.step();
                let c = (x - i32::from(dx), z - i32::from(dz));
                if self.g.at(c.0, c.1) == Use::Free {
                    out.push((c, f));
                }
            }
        }
        let seed = self.seed;
        let key = |&((x, z), f): &((i32, i32), Facing)| {
            let far = (x as f32).hypot(z as f32);
            let r = mix(seed, i64::from(x) * 512 + i64::from(z), f as i64, 0x0F1);
            ((far + 5. * r) * 100.) as i32
        };
        out.sort_by_key(key);
        out
    }

    fn landmarks(&mut self, culture: CultureKey) {
        let standing = self.town.standing;
        let list: &[(Purpose, i8, i8, u8)] = match self.town.pattern {
            Pattern::Camp if standing == Standing::Hamlet => &[(Purpose::Hall, 7, 6, 1)],
            Pattern::Camp => &[(Purpose::Hall, 8, 8, 1), (Purpose::Hall, 7, 6, 1)],
            // A lord of few people lives in a smaller house.
            Pattern::Grid if standing == Standing::Hamlet => {
                &[(Purpose::Keep, 8, 8, 1), (Purpose::Temple, 6, 7, 1)]
            }
            Pattern::Grid if standing == Standing::Village => &[
                (Purpose::Keep, 9, 9, 2),
                (Purpose::Temple, 7, 9, 1),
                (Purpose::Hall, 8, 7, 1),
            ],
            Pattern::Grown if standing == Standing::Hamlet => {
                &[(Purpose::Keep, 8, 8, 2), (Purpose::Church, 5, 7, 1)]
            }
            Pattern::Grown if standing == Standing::Village => &[
                (Purpose::Keep, 9, 9, 2),
                (Purpose::Church, 6, 9, 1),
                (Purpose::Hall, 8, 7, 2),
            ],
            Pattern::Grown if standing >= Standing::LargeTown => &[
                (Purpose::Keep, 10, 10, 4),
                (Purpose::Church, 6, 10, 3),
                (Purpose::Tower, 4, 4, 4),
                (Purpose::Hall, 10, 9, 3),
                (Purpose::Hall, 9, 8, 3),
                (Purpose::Tower, 4, 4, 4),
            ],
            Pattern::Grid => &[
                (Purpose::Keep, 10, 10, 2),
                (Purpose::Temple, 8, 10, 1),
                (Purpose::Hall, 10, 9, 2),
                (Purpose::Temple, 7, 9, 1),
                (Purpose::Hall, 9, 7, 2),
            ],
            Pattern::Grown => &[
                (Purpose::Keep, 10, 10, 3),
                (Purpose::Church, 6, 10, 2),
                (Purpose::Tower, 4, 4, 4),
                (Purpose::Hall, 9, 8, 3),
                (Purpose::Hall, 8, 7, 2),
            ],
        };
        let mut sides = BTreeSet::new();
        for &(kind, w, d, floors) in list {
            // A street may run round the square: what looks over it to the
            // middle stands on it as well.
            let on_square = |&((x, z), f): &((i32, i32), Facing)| {
                let (dx, dz) = f.step();
                let (over, along) = if dx == 0 { (z, x) } else { (x, z) };
                let ahead = i32::from(dx + dz) * over < 0;
                ahead && along.abs() < 14 && over.abs() < 22
            };
            let mut fronts = self.fronts(Some(Way::Square));
            if fronts.is_empty() {
                fronts = self.fronts(None);
                fronts.retain(on_square);
            }
            // The lord lives in the oldest part, not by some market outside.
            let central = |&((x, z), _): &((i32, i32), Facing)| x * x + z * z < 40 * 40;
            if kind == Purpose::Keep && standing > Standing::Town {
                let more = self.fronts(None);
                fronts.retain(central);
                fronts.extend(more.into_iter().filter(central));
            }
            // On a side of the square that has none yet, if there is one, and
            // smaller where there is no room.
            let most = if kind == Purpose::Keep { 4 } else { 3 };
            let most = if standing > Standing::Town { most } else { 3 };
            let ways = (0..most).flat_map(|less| [(less, false), (less, true)]);
            let size = |less: i8| ((w - less).max(4).max(w.min(6)), (d - less).max(4));
            let best = ways.into_iter().find_map(|(less, any)| {
                let (w, d) = size(less);
                let open = fronts
                    .iter()
                    .filter(|x| any || !sides.contains(&(x.1 as u8)));
                open.copied()
                    .find_map(|(c, f)| Some((self.fits(c, f, w, d)?, f, w, d)))
            });
            if let Some((at, f, w, d)) = best {
                sides.insert(f as u8);
                self.build(kind, at, f, w, d, floors, culture);
            }
        }
    }

    /// Each quarter prays and trades on a square of its own.
    fn parishes(&mut self, culture: CultureKey) {
        let list: &[(Purpose, i8, i8, u8)] = match self.town.pattern {
            Pattern::Camp => return,
            Pattern::Grid => &[(Purpose::Temple, 7, 9, 1), (Purpose::Hall, 8, 7, 2)],
            Pattern::Grown => &[(Purpose::Church, 6, 9, 2), (Purpose::Hall, 8, 7, 3)],
        };
        for q in self.town.quarters.clone() {
            let far = |c: (i32, i32)| (c.0 as f32 - q[0]).hypot(c.1 as f32 - q[1]);
            for &(kind, w, d, floors) in list {
                let mut fronts = self.fronts(None);
                fronts.retain(|f| far(f.0) < 11.);
                fronts.sort_by(|a, b| far(a.0).total_cmp(&far(b.0)));
                let found = (0..3).find_map(|less| {
                    let (w, d) = ((w - less).max(5), d - less);
                    let mut all = fronts.iter();
                    all.find_map(|&(c, f)| Some((self.fits(c, f, w, d)?, f, w, d)))
                });
                if let Some((at, f, w, d)) = found {
                    self.build(kind, at, f, w, d, floors, culture);
                }
            }
        }
    }

    /// Houses along every street, wall to wall as far as eaves allow.
    fn fill(&mut self, culture: CultureKey) {
        for pass in 0..3 {
            for (c, f) in self.fronts(None) {
                if self.g.at(c.0, c.1) != Use::Free {
                    continue;
                }
                let (w, d, floors) = self.measure(pass);
                for less in 0..3 {
                    let (w, d) = ((w - less).max(4), (d - less).max(4));
                    if let Some(at) = self.fits(c, f, w, d) {
                        let tall = self.town.pattern == Pattern::Grown
                            && self.town.standing >= Standing::Town
                            && pass > 0
                            && self.roll() < 0.05;
                        let (kind, floors) = if tall && w <= 5 {
                            (Purpose::Tower, 3)
                        } else {
                            (Purpose::Home, floors)
                        };
                        self.build(kind, at, f, w, d, floors, culture);
                        break;
                    }
                }
            }
        }
    }

    /// How wide, how deep and how high the next house wants to be.
    fn measure(&mut self, pass: i32) -> (i8, i8, u8) {
        if pass == 2 {
            return (4, 4, 1);
        }
        let r = self.roll();
        match self.town.pattern {
            Pattern::Camp => (self.pick(4, 7), self.pick(4, 6), 1),
            Pattern::Grid => {
                let floors = if r < 0.42 { 2 } else { 1 };
                (self.pick(5, 10), self.pick(6, 9), floors)
            }
            // Farmers live low, and with room for a cow.
            Pattern::Grown if self.town.standing < Standing::Town => {
                let floors = if r < 0.25 { 2 } else { 1 };
                (self.pick(5, 8), self.pick(5, 8), floors)
            }
            Pattern::Grown => {
                let floors = if r < 0.16 {
                    3
                } else if r < 0.72 {
                    2
                } else {
                    1
                };
                (self.pick(4, 7), self.pick(6, 9), floors)
            }
        }
    }

    /// The low corner of a plot whose front lies one metre behind `c`.
    fn fits(&self, c: (i32, i32), f: Facing, w: i8, d: i8) -> Option<(i32, i32)> {
        let (dx, dz) = f.step();
        let (dx, dz) = (i32::from(dx), i32::from(dz));
        let (w, d) = (i32::from(w), i32::from(d));
        // Along the front.
        let (ux, uz) = (dz.abs(), dx.abs());
        let mut best: Option<(i32, (i32, i32))> = None;
        for slide in 0..w {
            let cell = |i: i32, j: i32| {
                // i along the front, j backwards from it.
                (
                    c.0 + ux * (i - slide) - dx * (j + 1),
                    c.1 + uz * (i - slide) - dz * (j + 1),
                )
            };
            let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
            let free = (-1..=w).all(|i| {
                (-1..=d).all(|j| {
                    let (x, z) = cell(i, j);
                    let inside = (0..w).contains(&i) && (0..d).contains(&j);
                    let u = self.g.at(x, z);
                    if inside {
                        if let Some(h) = (self.g.high)(x, z) {
                            low = low.min(h);
                            high = high.max(h);
                        }
                        u == Use::Free
                    } else {
                        u != Use::House
                    }
                })
            });
            if !free || high - low > 1.5 {
                continue;
            }
            // From the middle of the front one gets to the street.
            let reaches = (w / 2 - 1..=w / 2).all(|i| {
                (-3..0).any(|j| {
                    let (x, z) = cell(i, j);
                    self.g.at(x, z) == Use::Way
                })
            });
            if !reaches {
                continue;
            }
            let shoulders = [-2, w + 1]
                .iter()
                .flat_map(|&i| (0..d).map(move |j| (i, j)))
                .filter(|&(i, j)| {
                    let (x, z) = cell(i, j);
                    matches!(self.g.at(x, z), Use::House | Use::Shut | Use::Way)
                })
                .count() as i32;
            let on_street = (0..w)
                .filter(|&i| {
                    let (x, z) = cell(i, -2);
                    self.g.at(x, z) == Use::Way
                })
                .count() as i32;
            let score = shoulders + 2 * on_street;
            if best.is_none_or(|b| score > b.0) {
                let (p, q) = (cell(0, 0), cell(w - 1, d - 1));
                best = Some((score, (p.0.min(q.0), p.1.min(q.1))));
            }
        }
        best.map(|b| b.1)
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        &mut self,
        kind: Purpose,
        at: (i32, i32),
        f: Facing,
        w: i8,
        d: i8,
        floors: u8,
        culture: CultureKey,
    ) {
        let seed =
            self.seed ^ (self.town.houses.len() as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let culture = self.people(culture);
        let shape = self.roll();
        let mut bp = design(seed, self.town.era, culture, kind, w, d, shape);
        for _ in 0..match f {
            Facing::South => 0,
            Facing::West => 1,
            Facing::North => 2,
            Facing::East => 3,
        } {
            bp = bp.turned();
        }
        bp.floors = floors;
        bp.make_stairs();
        bp.roof = match (self.town.pattern, kind) {
            (Pattern::Camp, _) => RoofStyle::Auto,
            (_, Purpose::Temple | Purpose::Church) => RoofStyle::Gable,
            (_, Purpose::Tower) => RoofStyle::Hip,
            // Battlements, and a gable full of gods.
            (Pattern::Grown, Purpose::Keep) => RoofStyle::FlatModern,
            (_, Purpose::Keep) => RoofStyle::Gable,
            (Pattern::Grid, _) if self.roll() < 0.45 => RoofStyle::Hip,
            (Pattern::Grown, _) if self.roll() < 0.16 => RoofStyle::Hip,
            // Some still have straw on their roofs.
            (Pattern::Grown, _) if self.roll() < 0.2 => RoofStyle::SteepThatch,
            _ => RoofStyle::Gable,
        };
        if self.town.pattern != Pattern::Camp
            && matches!(kind, Purpose::Home | Purpose::Hall | Purpose::Tower)
        {
            let r = mix(seed, 5, 5, 0xC11E);
            bp.roof = match self.town.clime {
                Clime::Mild => bp.roof,
                Clime::Cold => [RoofStyle::Gable, RoofStyle::SteepThatch][usize::from(r < 0.25)],
                Clime::Dry => [RoofStyle::FlatModern, RoofStyle::Hip][usize::from(r < 0.15)],
                Clime::Wet => [RoofStyle::SteepThatch, RoofStyle::Hip][usize::from(r < 0.4)],
            };
        }
        let low = bp
            .cells
            .keys()
            .fold((i8::MAX, i8::MAX), |a, c| (a.0.min(c.0), a.1.min(c.1)));
        bp.origin = GroundPoint {
            x: (at.0 - i32::from(low.0)) * 10,
            z: (at.1 - i32::from(low.1)) * 10,
        };
        if bp.validate().is_err() {
            return;
        }
        let (dx, dz) = f.step();
        let (wide, deep) = if dx == 0 { (w, d) } else { (d, w) };
        for z in 0..i32::from(deep) {
            for x in 0..i32::from(wide) {
                self.g.set(at.0 + x, at.1 + z, Use::House);
            }
        }
        // The ground before the door belongs to the street.
        for z in -1..=i32::from(deep) {
            for x in -1..=i32::from(wide) {
                let c = (at.0 + x, at.1 + z);
                let front = match (dx, dz) {
                    (0, 1) => z == i32::from(deep),
                    (0, _) => z == -1,
                    (1, _) => x == i32::from(wide),
                    _ => x == -1,
                };
                if self.g.at(c.0, c.1) == Use::Free {
                    if front {
                        self.g.set(c.0, c.1, Use::Yard);
                    }
                    self.town.ways.entry(c).or_insert(Way::Yard);
                }
            }
        }
        self.town.houses.push(bp);
    }

    /// Most build as is the custom of the place, some as they learnt elsewhere.
    fn people(&mut self, own: CultureKey) -> CultureKey {
        let r = self.roll();
        let k = self.roll();
        let from = |list: &[CultureKey]| list[(k * list.len() as f32) as usize % list.len()];
        match self.town.pattern {
            Pattern::Camp => {}
            _ if self.town.clime == Clime::Cold && r < 0.7 => return CultureKey::NorthernMist,
            _ if self.town.clime == Clime::Dry => return CultureKey::RiverCurrent,
            _ => {}
        }
        match self.town.pattern {
            Pattern::Camp if r < 0.6 => from(&[
                CultureKey::BlueWave,
                CultureKey::JungleRoots,
                CultureKey::FirePeak,
                CultureKey::RiverCurrent,
                CultureKey::WindPlains,
                CultureKey::NorthernMist,
            ]),
            Pattern::Grown if r < 0.14 => CultureKey::NorthernMist,
            Pattern::Camp => own,
            // Nobody needs piles behind a wall.
            _ if style_for(self.town.era, own).foundation == FoundationKind::Stilts
                || style_for(self.town.era, own).default_roof == crate::RoofProfile::DomedYurt =>
            {
                from(&[CultureKey::FirePeak, CultureKey::RiverCurrent])
            }
            _ => own,
        }
    }

    fn furnish(&mut self) {
        let mut spots: Vec<((i32, i32), Facing, Way)> = Vec::new();
        for (&(x, z), &way) in &self.town.ways {
            for f in [Facing::North, Facing::East, Facing::South, Facing::West] {
                let (dx, dz) = f.step();
                let behind = self.g.at(x - i32::from(dx), z - i32::from(dz));
                let edge = matches!(behind, Use::House | Use::Yard | Use::Shut | Use::Free);
                if edge && way == Way::Yard && behind != Use::Free {
                    spots.push(((x, z), f, way));
                }
            }
        }
        let seed = self.seed;
        spots.sort_by_key(|s| (mix(seed, i64::from(s.0.0), i64::from(s.0.1), 0x5B0) * 1e6) as i32);
        // Ways in stay free.
        let mut doors: Vec<(i32, i32)> = Vec::new();
        for h in &self.town.houses {
            for e in h.exterior_entries() {
                let p = h.cell_center(e.outside.0, e.outside.1);
                let (dx, dz) = (e.outside.0 - e.inside.0, e.outside.1 - e.inside.1);
                for k in 0..4 {
                    doors.push((
                        p.x.div_euclid(10) + i32::from(dx) * k,
                        p.z.div_euclid(10) + i32::from(dz) * k,
                    ));
                }
            }
        }
        let small: &[ThingKind] = match self.town.pattern {
            Pattern::Camp => &[
                ThingKind::HideRack,
                ThingKind::Woodpile,
                ThingKind::Bones,
                ThingKind::Totem,
                ThingKind::Torch,
                ThingKind::Woodpile,
            ],
            Pattern::Grid => &[
                ThingKind::Torch,
                ThingKind::Bust,
                ThingKind::Crates,
                ThingKind::Column,
                ThingKind::Bench,
                ThingKind::Statue,
                ThingKind::Barrels,
                ThingKind::Shrine,
            ],
            Pattern::Grown => &[
                ThingKind::Barrels,
                ThingKind::Woodpile,
                ThingKind::Bench,
                ThingKind::Torch,
                ThingKind::Crates,
                ThingKind::Shrine,
                ThingKind::Woodpile,
            ],
        };
        let mut put: Vec<(i32, i32)> = Vec::new();
        let most = (60 * self.g.reach * self.g.reach / (62 * 62)) as usize;
        for (c, f, _) in spots {
            if put.len() >= most {
                break;
            }
            let near = |list: &[(i32, i32)], r: i32| {
                list.iter()
                    .any(|p| (p.0 - c.0).abs().max((p.1 - c.1).abs()) <= r)
            };
            if near(&put, 4) || near(&doors, 1) || (c.0 as f32).hypot(c.1 as f32) < 9. {
                continue;
            }
            let kind = small[put.len() % small.len()];
            self.thing(kind, [c.0 as f32 + 0.5, c.1 as f32 + 0.5], f);
            put.push(c);
        }
        // The square has what the whole town uses.
        let great: &[(ThingKind, usize)] = match self.town.pattern {
            Pattern::Camp => &[
                (ThingKind::Totem, 2),
                (ThingKind::Menhir, 6),
                (ThingKind::HideRack, 2),
            ],
            Pattern::Grid => &[
                (ThingKind::Fountain, 1),
                (ThingKind::Rider, 1),
                (ThingKind::Statue, 2),
                (ThingKind::Stall, 4),
                (ThingKind::Altar, 1),
                (ThingKind::Obelisk, 1),
                (ThingKind::Sundial, 1),
            ],
            Pattern::Grown => &[
                (ThingKind::Well, 1),
                (ThingKind::Cross, 1),
                (ThingKind::Stall, 5),
                (ThingKind::Statue, 1),
                (ThingKind::Cart, 1),
                (ThingKind::Crates, 1),
            ],
        };
        let all: usize = great.iter().map(|g| g.1).sum();
        let turn = self.between(0., TAU);
        let kinds = great.iter().flat_map(|&(k, n)| std::iter::repeat_n(k, n));
        for (i, kind) in kinds.enumerate() {
            for tries in 0..24 {
                let a = turn + (i as f32 + tries as f32 * 0.37) * TAU / all as f32;
                let r = 6.8 + (tries % 4) as f32 * 0.8;
                let at = [(a.cos() * r).round() + 0.5, (a.sin() * r).round() + 0.5];
                let c = (at[0].floor() as i32, at[1].floor() as i32);
                let (hx, hz) = kind.half();
                let m = hx.max(hz) / 10 + 1;
                let open = (-m..=m).all(|dx| {
                    (-m..=m).all(|dz| {
                        let p = (c.0 + dx, c.1 + dz);
                        self.g.at(p.0, p.1) == Use::Way && !doors.contains(&p)
                    })
                });
                let apart = self.town.things.iter().all(|t| {
                    let (tx, tz) = t.kind.half();
                    (t.at[0] - at[0]).hypot(t.at[1] - at[1])
                        > (hx.max(hz) + tx.max(tz)) as f32 * 0.1 + 0.9
                });
                if open && apart {
                    let f = if at[0].abs() > at[1].abs() {
                        if at[0] > 0. {
                            Facing::West
                        } else {
                            Facing::East
                        }
                    } else if at[1] > 0. {
                        Facing::North
                    } else {
                        Facing::South
                    };
                    self.thing(kind, at, f);
                    break;
                }
            }
        }
        for q in self.town.quarters.clone() {
            self.market(q, &doors);
        }
        self.forge(&doors);
        // Behind the houses are beds of greens.
        if self.town.pattern != Pattern::Camp {
            let n = self.g.reach / 3;
            for z in -n..n {
                for x in -n..n {
                    let c = (x * 3, z * 3);
                    let free =
                        (0..3).all(|i| (0..3).all(|j| self.g.at(c.0 + i, c.1 + j) == Use::Free));
                    if free && self.roll() < 0.7 {
                        self.thing(
                            ThingKind::Garden,
                            [c.0 as f32 + 1.5, c.1 as f32 + 1.5],
                            Facing::South,
                        );
                        for i in 0..3 {
                            for j in 0..3 {
                                self.town
                                    .ways
                                    .entry((c.0 + i, c.1 + j))
                                    .or_insert(Way::Yard);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Water in the middle of a small square, and stalls round it.
    fn market(&mut self, q: [f32; 2], doors: &[(i32, i32)]) {
        let (middle, round) = match self.town.pattern {
            Pattern::Camp => return,
            Pattern::Grid => (
                ThingKind::Fountain,
                [ThingKind::Stall, ThingKind::Statue, ThingKind::Stall],
            ),
            Pattern::Grown => (
                ThingKind::Well,
                [ThingKind::Stall, ThingKind::Cross, ThingKind::Stall],
            ),
        };
        let q = q.map(|v| v.round() + 0.5);
        let turn = self.between(0., TAU);
        for (i, kind) in std::iter::once(middle).chain(round).enumerate() {
            for tries in 0..12 {
                let a = turn + (i as f32 + tries as f32 * 0.27) * TAU / 3.;
                let r = if i == 0 { 0. } else { 4.4 };
                let at = [
                    (q[0] + a.cos() * r).floor() + 0.5,
                    (q[1] + a.sin() * r).floor() + 0.5,
                ];
                let c = (at[0].floor() as i32, at[1].floor() as i32);
                let (hx, hz) = kind.half();
                let m = hx.max(hz) / 10 + 1;
                let open = (-m..=m).all(|dx| {
                    (-m..=m).all(|dz| {
                        let p = (c.0 + dx, c.1 + dz);
                        self.g.at(p.0, p.1) == Use::Way && !doors.contains(&p)
                    })
                });
                let apart = self.town.things.iter().all(|t| {
                    let (tx, tz) = t.kind.half();
                    (t.at[0] - at[0]).hypot(t.at[1] - at[1])
                        > (hx.max(hz) + tx.max(tz)) as f32 * 0.1 + 0.9
                });
                if open && apart {
                    let d = [at[0] - q[0], at[1] - q[1]];
                    let f = match (d[0].abs() > d[1].abs(), d[0] > 0., d[1] > 0.) {
                        (true, true, _) => Facing::West,
                        (true, false, _) => Facing::East,
                        (false, _, true) => Facing::North,
                        _ => Facing::South,
                    };
                    self.thing(kind, at, f);
                    break;
                }
            }
        }
    }

    /// The smith takes what room is left beside a street, the nearest to the
    /// middle of town.
    fn forge(&mut self, doors: &[(i32, i32)]) {
        const FAR: i32 = 34;
        let mut spots: Vec<(i32, i32)> = (-FAR..=FAR)
            .flat_map(|z| (-FAR..=FAR).map(move |x| (x, z)))
            .filter(|c| c.0 * c.0 + c.1 * c.1 >= 49)
            .collect();
        spots.sort_by_key(|c| c.0 * c.0 + c.1 * c.1);
        let (hx, hz) = ThingKind::Forge.half();
        let wide = hx.max(hz);
        for c in spots {
            let room = (-1..=1).all(|dx| {
                (-1..=1).all(|dz| {
                    let p = (c.0 + dx, c.1 + dz);
                    matches!(self.g.at(p.0, p.1), Use::Free | Use::Way) && !doors.contains(&p)
                })
            });
            if !room {
                continue;
            }
            // Before it runs a street.
            let street = [Facing::South, Facing::East, Facing::West, Facing::North]
                .into_iter()
                .find(|f| {
                    let (dx, dz) = f.step();
                    let (dx, dz) = (i32::from(dx), i32::from(dz));
                    self.g.at(c.0 + dx * 2, c.1 + dz * 2) == Use::Way
                        && self.g.at(c.0 + dx, c.1 + dz) == Use::Way
                });
            let Some(facing) = street else { continue };
            let at = [c.0 as f32 + 0.5, c.1 as f32 + 0.5];
            let (dx, dz) = facing.step();
            let front = [at[0] + f32::from(dx) * 1.4, at[1] + f32::from(dz) * 1.4];
            let apart = self.town.things.iter().all(|t| {
                let (tx, tz) = t.kind.half();
                let r = tx.max(tz) as f32 * 0.1;
                (t.at[0] - at[0]).hypot(t.at[1] - at[1]) > r + wide as f32 * 0.1 + 0.6
                    && (t.at[0] - front[0]).hypot(t.at[1] - front[1]) > r + 0.6
            });
            if apart {
                self.thing(ThingKind::Forge, at, facing);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        let p = (c.0 + dx, c.1 + dz);
                        if self.g.at(p.0, p.1) == Use::Free {
                            self.g.set(p.0, p.1, Use::Yard);
                            self.town.ways.entry(p).or_insert(Way::Yard);
                        }
                    }
                }
                return;
            }
        }
    }
}

/// The drawing of one house, with its front to the south.
fn design(
    seed: u64,
    era: Era,
    culture: CultureKey,
    kind: Purpose,
    w: i8,
    d: i8,
    shape: f32,
) -> Blueprint {
    let mut bp = Blueprint::blank(GroundPoint { x: 0, z: 0 }, era, culture, seed);
    let camp = era == Era::Paleolithic;
    // Seeded town lots rotate around their historical ten-metre centre.
    bp.width = crate::blueprint::PRESET_GRID;
    bp.depth = crate::blueprint::PRESET_GRID;
    let (x0, z0) = ((bp.width - w) / 2, (bp.depth - d) / 2);
    let ring = kind == Purpose::Temple;
    let porch = match kind {
        Purpose::Tower | Purpose::Church | Purpose::Temple => false,
        // A row of columns before a palace, a plain wall before a keep.
        Purpose::Keep => era == Era::Classical,
        Purpose::Hall => !camp,
        Purpose::Home => !camp && d >= 6 && shape < if era == Era::Classical { 0.62 } else { 0.34 },
    };
    // A corner at the back is left out for a yard.
    let notch = kind == Purpose::Home && w >= 6 && d >= 6 && shape > 0.70;
    let deep = d - i8::from(porch);
    let back = if deep >= 7 { 3 } else { 2 };
    for z in 0..d {
        for x in 0..w {
            if notch && z < 3 && (x < 3) == (shape > 0.85) && (x < 3 || x >= w - 3) {
                continue;
            }
            // Huts are round, each in its own way.
            let corner = (x == 0 || x == w - 1) && (z == 0 || z == d - 1);
            if camp && corner && z < d - 1 && mix(seed, i64::from(x), i64::from(z), 0xC0) < 0.62 {
                continue;
            }
            let room =
                if ring && (x == 0 || z == 0 || x == w - 1 || z == d - 1) || porch && z == d - 1 {
                    RoomKind::Porch
                } else if kind.sacred() {
                    RoomKind::Hall
                } else if deep < 5 {
                    if w >= 5 && x >= w - 2 {
                        if camp {
                            RoomKind::Storage
                        } else {
                            RoomKind::Kitchen
                        }
                    } else {
                        RoomKind::Hall
                    }
                } else if z < back {
                    if x < w / 2 {
                        RoomKind::Bedroom
                    } else if w >= 7 && x >= w - 2 {
                        if era >= Era::Classical {
                            RoomKind::Study
                        } else {
                            RoomKind::Storage
                        }
                    } else {
                        RoomKind::Kitchen
                    }
                } else {
                    RoomKind::Hall
                };
            bp.paint_cell(x0 + x, z0 + z, room);
        }
    }
    let label = match kind {
        Purpose::Home if camp => "Tenda",
        Purpose::Home => "Rumah",
        Purpose::Hall if camp => "Balai Api",
        Purpose::Hall => "Balai Kota",
        Purpose::Temple => "Kuil",
        Purpose::Church => "Gereja",
        Purpose::Tower => "Menara",
        Purpose::Keep if era == Era::Classical => "Istana",
        Purpose::Keep => "Kastel",
    };
    bp.purpose = kind;
    adapt_to_era_culture(&mut bp);
    if kind.sacred() {
        bp.fixtures
            .retain(|f| f.kind.is_exterior() && f.kind != FixtureKind::Chimney);
    }
    if !bp.turrets().is_empty()
        && let Some((x0, z0, x1, z1)) = bp.indoor_cell_bounds()
    {
        // The towers take the corners of the rooms.
        let corner = |c: (i8, i8)| (c.0 == x0 || c.0 == x1) && (c.1 == z0 || c.1 == z1);
        bp.fixtures.retain(|f| !corner(f.cell));
    }
    bp.name = format!("{label} {}", 1 + seed % 97);
    bp
}

impl Blueprint {
    /// The same house a quarter further round: what looked south looks west.
    #[must_use]
    pub fn turned(&self) -> Self {
        let n = self.depth;
        let cell = |(x, z): (i8, i8)| (n - 1 - z, x);
        Self {
            width: self.depth,
            depth: self.width,
            cells: self.cells.iter().map(|(&c, &k)| (cell(c), k)).collect(),
            walls: self
                .walls
                .iter()
                .map(|(e, &k)| {
                    let to = match e.axis {
                        WallAxis::Horizontal => WallEdge {
                            axis: WallAxis::Vertical,
                            x: n - e.z,
                            z: e.x,
                        },
                        WallAxis::Vertical => WallEdge {
                            axis: WallAxis::Horizontal,
                            x: n - 1 - e.z,
                            z: e.x,
                        },
                    };
                    (to, k)
                })
                .collect(),
            fixtures: self
                .fixtures
                .iter()
                .map(|f| Fixture {
                    cell: cell(f.cell),
                    facing: f.facing.turn(),
                    ..*f
                })
                .collect(),
            ..self.clone()
        }
    }
}

impl Town {
    /// What one cannot walk through besides the houses, in decimetres.
    pub fn obstacles(&self) -> Vec<WalkRect> {
        let rect = |x: i32, z: i32, w: i32, d: i32| WalkRect {
            min: GroundPoint { x: x - w, z: z - d },
            max: GroundPoint { x: x + w, z: z + d },
        };
        let dm = |v: f32| (v * 10.).round() as i32;
        let mut out = Vec::new();
        for t in &self.things {
            if t.kind == ThingKind::Garden {
                continue;
            }
            let (a, b) = t.kind.half();
            let (a, b) = match t.facing {
                Facing::North | Facing::South => (a, b),
                _ => (b, a),
            };
            out.push(rect(dm(t.at[0]), dm(t.at[1]), a + 2, b + 2));
        }
        for s in self.wall.iter().filter(|s| !s.gate) {
            let long = (s.b[0] - s.a[0]).hypot(s.b[1] - s.a[1]);
            let n = (long * 2.).ceil().max(1.) as i32;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let p = [
                    s.a[0] + (s.b[0] - s.a[0]) * t,
                    s.a[1] + (s.b[1] - s.a[1]) * t,
                ];
                out.push(rect(dm(p[0]), dm(p[1]), 9, 9));
            }
        }
        for t in &self.towers {
            out.push(rect(dm(t[0]), dm(t[1]), 22, 22));
        }
        out
    }

    /// Whether something other than a house stands in a square of streets.
    pub fn within(&self, i: i32, j: i32, wide: i32) -> bool {
        let here = |p: [f32; 2]| {
            (p[0].floor() as i32).div_euclid(wide) == i
                && (p[1].floor() as i32).div_euclid(wide) == j
        };
        // A long piece crosses squares that neither of its ends is in.
        let along = |s: &Stretch| {
            let d = [s.b[0] - s.a[0], s.b[1] - s.a[1]];
            let n = d[0].hypot(d[1]).ceil().max(1.);
            (0..=n as i32).any(|k| {
                let t = k as f32 / n;
                here([s.a[0] + d[0] * t, s.a[1] + d[1] * t])
            })
        };
        self.things.iter().any(|t| here(t.at))
            || self.towers.iter().any(|t| here(*t))
            || self.wall.iter().any(along)
    }

    pub fn way_at(&self, x: i32, z: i32) -> Option<Way> {
        self.ways.get(&(x, z)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGES: [Era; 3] = [Era::Paleolithic, Era::Classical, Era::Medieval];

    fn flat(_: i32, _: i32) -> Option<f32> {
        Some(1.)
    }

    fn town(seed: u64, era: Era) -> Town {
        lay_out(seed, era, CultureKey::RiverCurrent, &flat)
    }

    #[test]
    fn every_age_has_a_dense_town_of_its_own() {
        for era in AGES {
            for seed in [3, 77, 4242] {
                let t = town(seed, era);
                println!(
                    "{era:?} {seed}: {} houses, {} things",
                    t.houses.len(),
                    t.things.len()
                );
                assert!(t.houses.len() >= 40, "{era:?}: {}", t.houses.len());
                let shapes: BTreeSet<_> = t
                    .houses
                    .iter()
                    .map(|h| (h.cells.keys().copied().collect::<Vec<_>>(), h.floors))
                    .collect();
                assert!(
                    shapes.len() * 3 > t.houses.len(),
                    "{era:?}: {} shapes",
                    shapes.len()
                );
            }
            assert_eq!(town(5, era), town(5, era));
            assert_ne!(town(5, era).ways, town(6, era).ways);
        }
    }

    #[test]
    fn a_temple_or_a_church_stands_on_the_square_with_room_to_walk() {
        for (era, purpose) in [
            (Era::Classical, Purpose::Temple),
            (Era::Medieval, Purpose::Church),
        ] {
            for seed in [3, 11, 77, 4242] {
                let t = town(seed, era);
                let mut some = t.houses.iter().filter(|h| h.purpose == purpose);
                let h = some
                    .next()
                    .unwrap_or_else(|| panic!("{era:?} {seed} has none"));
                assert!(h.holy().len() >= 4, "{} is bare", h.name);
                assert!(h.holy_boxes().iter().all(|b| {
                    let all = h.footprint_rect(0).unwrap();
                    all.contains(b.min) && all.contains(b.max)
                }));
                // From the door up to the altar.
                let n = h.nave().unwrap();
                let at = |s: f32| {
                    let p = n.at(s, 0.);
                    GroundPoint {
                        x: h.origin.x + (p[0] * 10.).round() as i32,
                        z: h.origin.z + (p[1] * 10.).round() as i32,
                    }
                };
                let area = chronicles_core::WalkArea {
                    bounds: h.footprint_rect(30).unwrap(),
                    obstacles: h.walk_obstacles(),
                };
                let near = if purpose == Purpose::Church { 1.8 } else { 3.1 };
                assert!(
                    area.route(at(n.long + 1.5), at(near), 40).is_some(),
                    "{} is shut",
                    h.name
                );
            }
        }
    }

    #[test]
    fn whoever_rules_has_a_palace_or_a_castle_with_a_throne_one_can_walk_to() {
        for era in [Era::Classical, Era::Medieval] {
            for seed in [3, 5, 11, 42, 77, 4242] {
                let t = town(seed, era);
                let h = t.houses.iter().find(|h| h.purpose == Purpose::Keep);
                let h = h.unwrap_or_else(|| panic!("{era:?} {seed} has none"));
                h.validate().unwrap();
                assert_eq!(h.turrets().len(), if era == Era::Medieval { 4 } else { 0 });
                let throne = *h
                    .holy()
                    .first()
                    .unwrap_or_else(|| panic!("{era:?} {seed} has no throne"));
                let (dx, dz) = throne.facing.step();
                let dm = |v: f32, d: i32| (v * 10.).round() as i32 + d * 11;
                let before = GroundPoint {
                    x: h.origin.x + dm(throne.at[0], dx as i32),
                    z: h.origin.z + dm(throne.at[1], dz as i32),
                };
                let e = h.exterior_entries()[0];
                let area = chronicles_core::WalkArea {
                    bounds: h.footprint_rect(40).unwrap(),
                    obstacles: h.walk_obstacles(),
                };
                let street = h.cell_center(e.outside.0, e.outside.1);
                assert!(
                    area.route(street, before, 40).is_some(),
                    "{era:?} {seed}: no way to the throne"
                );
            }
        }
    }

    #[test]
    fn houses_stand_apart_and_open_on_a_street() {
        let every = AGES
            .into_iter()
            .flat_map(|era| Standing::ALL.map(|s| (era, s)));
        for (era, standing) in every {
            let of = (standing, Clime::Mild);
            let t = plan(11, era, CultureKey::RiverCurrent, of, &|_, _| Some(0.5));
            let mut taken = BTreeSet::new();
            for h in &t.houses {
                h.validate().unwrap();
                for &(x, z) in h.cells.keys() {
                    let c = (
                        h.origin.x / 10 + i32::from(x),
                        h.origin.z / 10 + i32::from(z),
                    );
                    assert!(taken.insert(c), "two houses at {c:?}");
                    assert!(!matches!(
                        t.way_at(c.0, c.1),
                        Some(Way::Square | Way::Main | Way::Lane)
                    ));
                }
            }
            // Between tents all ground is a way. Elsewhere it is a few steps
            // from the door, and nobody else's wall stands before it.
            for h in t.houses.iter().filter(|_| t.pattern != Pattern::Camp) {
                let mut seen: BTreeSet<_> = h
                    .exterior_entries()
                    .iter()
                    .map(|e| h.cell_center(e.outside.0, e.outside.1))
                    .map(|p| (p.x.div_euclid(10), p.z.div_euclid(10)))
                    .collect();
                for _ in 0..7 {
                    let next = seen.iter().flat_map(|&(x, z)| {
                        [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, b)| (x + a, z + b))
                    });
                    let next: Vec<_> = next.filter(|c| !taken.contains(c)).collect();
                    seen.extend(next);
                }
                let near = seen.iter().any(|c| {
                    let way = t.way_at(c.0, c.1);
                    matches!(way, Some(Way::Square | Way::Main | Way::Lane))
                });
                assert!(near, "{era:?}: {} opens on no street", h.name);
            }
        }
    }

    #[test]
    fn every_rank_is_larger_than_the_one_below_and_its_lord_lives_in_the_middle() {
        for era in AGES {
            for seed in [3, 11, 77] {
                let all = Standing::ALL.map(|s| {
                    let clime = [Clime::Cold, Clime::Dry, Clime::Wet][seed as usize % 3];
                    plan(seed, era, CultureKey::FirePeak, (s, clime), &|_, _| {
                        Some(0.5)
                    })
                });
                // A capital is some other thing than a village.
                assert!(
                    all[5].houses.len() > 3 * all[1].houses.len(),
                    "{era:?} {seed}"
                );
                for t in &all {
                    assert!(!t.gates.is_empty(), "{era:?} {:?}", t.standing);
                    assert_eq!(gates(seed, era, t.standing), t.gates);
                    assert!(t.houses.len() >= 8, "{era:?} {:?}", t.standing);
                }
                for pair in all.windows(2).skip(2) {
                    assert!(
                        pair[1].houses.len() > pair[0].houses.len(),
                        "{era:?} {seed} {:?}",
                        pair[1].standing
                    );
                }
                for t in all.iter().filter(|_| era != Era::Paleolithic) {
                    let h = t.houses.iter().find(|h| h.purpose == Purpose::Keep);
                    let h = h.unwrap_or_else(|| panic!("{era:?} {:?} {seed}", t.standing));
                    let far = (h.origin.x as f32).hypot(h.origin.z as f32) / 10.;
                    assert!(far < 53., "{era:?} {:?} {seed}: {far} m", t.standing);
                }
            }
        }
    }

    #[test]
    fn water_stays_free_and_four_quarters_make_a_whole() {
        let river = |x: i32, _: i32| (x < 20).then_some(0.5);
        let t = lay_out(9, Era::Medieval, CultureKey::RiverCurrent, &river);
        assert!(t.houses.len() > 20);
        assert!(t.ways.keys().all(|c| c.0 < 20));
        let h = &t.houses[0];
        assert_eq!(*h, h.turned().turned().turned().turned());
        h.turned().validate().unwrap();
    }
}
