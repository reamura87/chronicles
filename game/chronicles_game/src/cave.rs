//! Continuous underground galleries joined by descending bends.
//! Integer metre corners and the same diagonal as the landscape keep feet,
//! ore, the rock arch and the camera together across chunk and origin changes.
use super::*;
use chronicles_core::harvest::{NodeId, Source, minerals::Mineral};
use terrain::{land, smooth};

mod deposits;
pub(crate) mod guide;
mod network;
mod ore;
#[cfg(test)]
mod tests;
pub(crate) use guide::guide;
pub(crate) use network::FLOORS;
pub(crate) use ore::{display, tint};
pub fn name(m: Mineral) -> &'static str {
    use Mineral::*;
    match m {
        Iron => "Bijih besi",
        Copper => "Bijih tembaga",
        Gold => "Bijih emas",
        Silver => "Bijih perak",
        Coal => "Batu bara",
        Quartz => "Kuarsa",
    }
}

const CELL: i32 = 256;
pub const LIP: f32 = 16.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cave {
    pub mouth: IVec2,
    pub axis: IVec2,
    hand: i32,
    pub level: u8,
}
#[derive(Clone, Copy)]
pub struct Column {
    pub floor: f32,
    pub roof: f32,
    pub width: f32,
}
impl Column {
    /// Follow the gallery diagonal between +Z and +X, just as the walking surface does.
    pub(crate) fn sample([a, b, c, d]: [Column; 4], p: Vec2) -> Column {
        let at = |s: Column| Vec3::new(s.floor, s.roof, s.width);
        let [a, b, c, d] = [a, b, c, d].map(at);
        let q = if p.x + p.y <= 1. {
            a * (1. - p.x - p.y) + b * p.y + c * p.x
        } else {
            d * (p.x + p.y - 1.) + b * (1. - p.x) + c * (1. - p.y)
        };
        Column {
            floor: q.x,
            roof: q.y,
            width: q.z,
        }
    }
}
type Lookup = (u64, IVec2, Option<Cave>);
thread_local! {
    static CELLS:std::cell::RefCell<[Option<Lookup>;32]>=const {std::cell::RefCell::new([None;32])};
}

pub fn at(g: IVec2) -> Option<Cave> {
    let key = IVec2::new(g.x.div_euclid(CELL), g.y.div_euclid(CELL));
    let seed = land().0;
    CELLS.with_borrow_mut(|cells| {
        let slot = &mut cells[(key.x + key.y * 7).rem_euclid(32) as usize];
        if let Some((s, k, c)) = *slot
            && (s, k) == (seed, key)
        {
            return c;
        }
        let value = Cave::generate(key);
        *slot = Some((seed, key, value));
        value
    })
}

fn metres(p: GroundPoint) -> IVec2 {
    IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10))
}
impl Cave {
    fn generate(key: IVec2) -> Option<Self> {
        let roll = |salt| land().hash(key.x, key.y, salt);
        let spot = |k| {
            key * CELL + IVec2::new(90 + (76. * roll(k)) as i32, 90 + (76. * roll(k + 1)) as i32)
        };
        let hand = if roll(5703) < 0.5 { -1 } else { 1 };
        let first = spot(5701);
        // Existing mouths determine all three sheets and their mining IDs.
        // Look for a dry shoulder only in otherwise empty upland cells.
        if let Some(cave) = planet::baseline(|| Self::candidate(first, hand)) {
            return Some(cave);
        }
        if planet::site(first.x, first.y).bed < highlands::FOOT {
            return None;
        }
        [9840, 9842, 9844, 9846].into_iter().find_map(|salt| {
            let c = Self::candidate(spot(salt), hand)?;
            c.highland_approach().then_some(c)
        })
    }

    fn candidate(mouth: IVec2, hand: i32) -> Option<Self> {
        if mouth.abs().max_element() < 212
            || mouth.x.abs() > planet::WIDTH / 2 - 96
            || mouth.y.abs() > planet::POLE / 10 - 96
        {
            return None;
        }
        let h = |p: IVec2| planet::site(p.x, p.y).bed;
        let start = h(mouth);
        if start < 17. {
            return None;
        }
        let axis = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
            .into_iter()
            .max_by(|a, b| h(mouth + *a * 32).total_cmp(&h(mouth + *b * 32)))?;
        let c = Self {
            mouth,
            axis,
            level: 0,
            hand,
        };
        // Use the long-term watershed. Rain and drying must never move an entrance.
        for s in [0, 8, 16, 24, 32, 40, 48, 56, 64] {
            for t in [-1, 0, 1] {
                let p = mouth + axis * s + c.right() * t * if s < 32 { 5 } else { 16 };
                let sample = hydro::world::Epoch::default().at(p.x, p.y);
                if sample.channel || sample.site.bed < 15. || sample.site.water > 0. {
                    return None;
                }
            }
        }
        Some(c)
    }

    fn highland_approach(self) -> bool {
        let time = hydro::world::Epoch::default();
        let at = |s: i32| {
            let p = self.mouth + self.axis * s;
            time.at(p.x, p.y)
        };
        let base = at(0).site.bed;
        if base <= highlands::FOOT || at(24).site.bed < base + 3. {
            return false;
        }
        let mut last = at(-8).site.bed;
        for i in -8..=16 {
            let sample = at(i);
            if sample.channel || sample.site.water > 0. || (sample.site.bed - last).abs() > 1.05 {
                return false;
            }
            last = sample.site.bed;
        }
        true
    }

    /// Find an actual cave in the mountain belt inland of the starting river.
    /// This search runs only when starting the highlands preview.
    pub(crate) fn highland() -> Option<Self> {
        let inland = -Vec2::from(planet::continents::current(land()).coast);
        let mut best = None;
        let mut score = f32::NEG_INFINITY;
        for distance in [
            1950., 2350., 1620., 3100., 3800., 5600., 6400., 7250., 8100.,
        ] {
            for side in [0., 340., -340., 690., -690.] {
                let p = (inland * distance + inland.perp() * side)
                    .round()
                    .as_ivec2();
                let Some(c) = at(p) else { continue };
                if !c.highland_approach() {
                    continue;
                }
                let s = planet::site(c.mouth.x, c.mouth.y);
                let quality = s.bed.min(420.) + 120. * s.climate.moisture;
                if quality > score {
                    best = Some(c);
                    score = quality;
                }
                if quality > 455. {
                    return best;
                }
            }
        }
        best
    }

    fn right(self) -> IVec2 {
        IVec2::new(-self.axis.y, self.axis.x)
    }
    pub fn uv(self, g: IVec2) -> Vec2 {
        let d = g - self.mouth;
        Vec2::new(d.dot(self.axis) as f32, d.dot(self.right()) as f32)
    }
    pub fn position(self, p: GroundPoint) -> Vec2 {
        let d = IVec2::new(p.x, p.z) - self.mouth * 10;
        Vec2::new(d.dot(self.axis) as f32, d.dot(self.right()) as f32) * 0.1
    }
    pub fn point(self, u: f32, v: f32) -> GroundPoint {
        let q = self.mouth * 10
            + self.axis * (10. * u).round() as i32
            + self.right() * (10. * v).round() as i32;
        GroundPoint { x: q.x, z: q.y }
    }
    pub fn mouth_clear(self, p: GroundPoint) -> bool {
        let uv = self.position(p);
        (-10.0..=19.).contains(&uv.x) && uv.y.abs() < 7.
    }

    fn bend(self, s: f32) -> f32 {
        let d = (s - LIP).max(0.);
        let phase = land().hash(self.mouth.x, self.mouth.y, 5710) * 5.;
        self.hand as f32
            * (3.5 * (d * 0.146).sin() + 1.7 * (phase + d * 0.31).sin())
            * smooth(d / 7.)
    }
    fn fork(self, s: f32) -> f32 {
        self.bend(29.) - self.hand as f32 * ((s - 29.) * 0.72 + 1.15 * ((s - 29.) * 0.31).sin())
    }
    // Signed distance to the nearest wall of either gallery. The varying
    // widths create a vestibule, two halls and an offset side passage.
    fn original_width(self, p: Vec2) -> f32 {
        let (s, t) = (p.x, p.y);
        let pocket = |center: f32, r: f32| smooth(1. - (s - center).abs() / r);
        let main = 5.6 + 2.8 * pocket(26., 7.) + 2.6 * pocket(53., 7.) - 1.3 * pocket(39., 8.);
        let mut width = (main - (t - self.bend(s)).abs()).min(61. - s);
        if (28.0..=55.).contains(&s) {
            let spur = (4.4 + 2.0 * pocket(48., 6.) - (t - self.fork(s)).abs())
                .min(54. - s)
                .min(s - 28.);
            width = width.max(spur);
        }
        width
    }
    pub fn column(self, g: IVec2, top: f32) -> Column {
        let p = self.uv(g);
        let width = self.width(p);
        let entrance = self.level == 0 && p.x <= LIP && p.y.abs() < 9.;
        let grain = land().hash(g.x, g.y, 5723) - 0.5;
        let aperture = if entrance && p.y.abs() >= 6. {
            0.
        } else {
            smooth((width + 0.27 + grain * 0.4) / 2.36)
        };
        let relief = (0.16 * grain
            + 0.24 * (p.y * 0.85 + p.x * 0.42).sin()
            + 0.28 * (0.23 * p.x - 0.31 * p.y).cos())
            * if entrance { smooth(p.x / 9.) } else { 1. };
        let bed = top - self.depth(p) + relief;
        let span = 4.4
            + 5.6 * smooth((width - 2.) / 10.)
            + 0.78 * grain
            + 0.54 * (p.x * 0.71 + p.y * 0.21).cos()
            + 0.51 * (p.y * 0.39 - p.x * 0.18).sin();
        let high = (bed + span).min(top - 0.8);
        // Join floor and roof midway up the wall. Along the open trench
        // join at the terrain surface instead, including the edge of the lip.
        let rim = if self.level == 0 && p.y.abs() < 9. {
            smooth((21. - p.x) / 5.)
        } else {
            0.
        };
        let joint = (0.5 * (bed + high)).lerp(top, rim);
        let floor = joint.lerp(bed, aperture);
        let roof = if entrance && p.x < LIP {
            top
        } else {
            joint.lerp(high, aperture)
        };
        Column { floor, roof, width }
    }
    pub fn fits(self, p: GroundPoint) -> bool {
        let uv = self.position(p);
        self.owns(uv) && self.width(uv) > 2.05
    }
    pub fn restore(p: GroundPoint, level: u8) -> Option<Self> {
        if level >= network::FLOORS {
            return None;
        }
        at(metres(p)).map(|v| v.layer(level)).filter(|v| v.fits(p))
    }
    // Legacy saves contain these exact coordinates and mineral kinds.
    fn old_outcrops(self) -> [(NodeId, Mineral); 13] {
        use Mineral::*;
        // Ore bands are tied to bedrock, independent of weather and visit order.
        let bands = [
            (18., Iron),
            (22., Copper),
            (27., Coal),
            (32., Quartz),
            (37., Iron),
            (41., Copper),
            (47., Silver),
            (52., Gold),
            (56., Iron),
            (37., Coal),
            (43., Silver),
            (48., Gold),
            (51., Quartz),
        ];
        std::array::from_fn(|i| {
            let (s, m) = bands[i];
            let side = if i % 2 == 0 { self.hand } else { -self.hand } as f32;
            let center = if i >= 9 { self.fork(s) } else { self.bend(s) };
            let salt = land().hash(self.mouth.x, self.mouth.y, 5880 + i as u64);
            let mut t = center;
            for _ in 0..20 {
                let next = t + side * 0.4;
                if self.original_width(Vec2::new(s, next)) < 1.85 {
                    break;
                }
                t = next;
            }
            let p = self.point(s, t);
            let kind = if i == 8 || i == 9 {
                [Iron, Coal, Copper, Silver][(salt * 3.999) as usize]
            } else {
                m
            };
            (
                NodeId {
                    x: p.x,
                    z: p.z,
                    seed: land().0,
                    source: Source::Boulder,
                },
                kind,
            )
        })
    }
    pub fn ore(self, id: NodeId) -> Option<Mineral> {
        self.seams().find(|(site, _)| *site == id).map(|(_, m)| m)
    }
    pub fn nearest(self, engine: &SimulationEngine, p: GroundPoint) -> Option<(NodeId, Mineral)> {
        self.seams()
            .filter(|(node, _)| node.in_reach(p) && !engine.world().harvest.exhausted(*node))
            .min_by_key(|(node, _)| p.distance_squared(node.position()))
    }
}

pub fn deposit(id: NodeId) -> Option<Mineral> {
    if id.seed != land().0
        || id.x.unsigned_abs() >= planet::EAST as u32
        || id.z.unsigned_abs() >= planet::POLE as u32
    {
        return None;
    }
    let c = at(metres(id.position()))?;
    let local = (IVec2::new(id.x, id.z) - c.mouth * 10).dot(c.axis);
    let level = match local.rem_euclid(10) {
        0 => 0,
        3 => 1,
        6 => 2,
        _ => return None,
    };
    c.layer(level).ore(id)
}

pub fn valid_deposit(id: NodeId, m: Mineral) -> bool {
    deposit(id) == Some(m)
        || (id.seed == land().0
            && id.x.unsigned_abs() < planet::EAST as u32
            && id.z.unsigned_abs() < planet::POLE as u32
            && at(metres(id.position())).is_some_and(|v| v.old_outcrops().contains(&(id, m))))
}

// A step can cross between sheets only through the open slope. Above a
// gallery the ordinary hillside remains walkable, even directly over an ore.
impl direct::Control {
    pub fn cave_step(&self, p: GroundPoint, next: GroundPoint) -> Option<Option<Cave>> {
        if let Some(c) = self.cave {
            let q = c.position(next);
            if c.level == 0 && q.x < 0. && q.y.abs() < 8. {
                return Some(None);
            }
            let layer = c.layer(c.level_at(q));
            return layer.fits(next).then_some(Some(layer));
        }
        let Some(c) = at(metres(next)) else {
            return Some(None);
        };
        let q = c.position(next);
        if (0.0..LIP).contains(&q.x) && q.y.abs() < 5.9 {
            if q.x < 0.25 && c.fits(next) {
                return Some(Some(c));
            }
            // If a debug jump or a save from before caves landed on the
            // cut, allow a step towards its open end instead of trapping it.
            let prev = c.position(p);
            if q.x >= 0.25 && (prev.x >= LIP || q.x >= prev.x || prev.y.abs() >= 5.9) {
                return None;
            }
        }
        Some(None)
    }
    pub fn cavern(&self, c: Cave, x: f32, z: f32) -> (f32, f32) {
        let (i, j) = (x.floor() as i32, z.floor() as i32);
        let (u, v) = (x - i as f32, z - j as f32);
        let point = |x, z| {
            let g = self.global(x, z);
            let val = c.column(g, self.vertex(x, z));
            Vec2::new(
                val.floor,
                if c.level == 0 && c.uv(g).x < LIP && c.uv(g).y.abs() < 8. {
                    val.roof + 40.
                } else {
                    val.roof
                },
            )
        };
        let (b, d) = (point(i + 1, j), point(i, j + 1));
        let q = if u + v <= 1. {
            point(i, j) * (1. - u - v) + b * u + d * v
        } else {
            point(i + 1, j + 1) * (u + v - 1.) + b * (1. - v) + d * (1. - u)
        };
        (q.x, q.y)
    }
    pub fn cave_camera(&self, focus: Vec3, eye: Vec3) -> Vec3 {
        let Some(c) = self.cave else {
            return eye;
        };
        let mut last = focus;
        for j in 1..=32 {
            let p = focus.lerp(eye, j as f32 / 32.);
            let (base, top) = self.cavern(c, p.x, p.z);
            if p.y < base + 0.23 || p.y > top - 0.28 {
                break;
            }
            last = p;
        }
        last
    }
}

pub fn nearby(p: GroundPoint) -> Option<Cave> {
    let g = metres(p);
    let mut closest = None;
    let mut best = i64::MAX;
    for i in -3..=3 {
        for j in -3..=3 {
            if let Some(c) = at(g + IVec2::new(i, j) * CELL) {
                let d = (c.mouth - g).as_i64vec2().length_squared();
                if d < best {
                    closest = Some(c);
                    best = d;
                }
            }
        }
    }
    closest
}
