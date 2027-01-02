//! What a house is to a lens: walls, lintels, open leaves and tall things as
//! boxes, and a roof overhead. The camera asks how far it may go, and never
//! finds itself in a wall.
use super::{
    frame::{Frame, Make},
    walls,
};
use bevy::prelude::*;
use chronicles_build::{
    Blueprint, Facing, FixtureKind, Flight, WallKind,
    storeys::{FOOT, RUN, climbed},
};

/// How far a ray goes between two looks at the roof.
const STEP: f32 = 0.11;
/// As thick as this a roof is never stepped over.
const THICK: f32 = 0.45;
/// Boxes that stand for a flight of stairs.
const FLIGHT: usize = 8;

pub(super) struct Sight {
    boxes: Vec<[Vec3; 2]>,
    frame: Frame,
    /// The middle of the house, and how far it reaches from there.
    middle: Vec3,
    reach: f32,
    /// Over the stairs one sees into the next storey.
    well: Option<Flight>,
    /// How much higher a nave is than its lowest walls.
    nave: f32,
}

impl Sight {
    pub fn new(bp: &Blueprint) -> Self {
        Self::with(bp, bp.flight())
    }

    /// `well` is the flight that goes up from here.
    fn with(bp: &Blueprint, well: Option<Flight>) -> Self {
        let frame = Frame::new(bp);
        let mut boxes = Vec::new();
        let (low, plate) = (frame.floor - 0.6, frame.plate);
        let mut put = |a: Vec3, b: Vec3| boxes.push([a.min(b), a.max(b)]);
        for b in &frame.bays {
            let half = b.out * (frame.half + 0.02);
            let mut piece = |u: [f32; 2], y: [f32; 2]| {
                put(
                    (b.o + b.u * u[0] - half).with_y(y[0]),
                    (b.o + b.u * u[1] + half).with_y(y[1]),
                );
            };
            match walls::hole(frame.make, b.kind) {
                Some([a, c, _, high]) if b.kind.is_passable() => {
                    piece([0., a], [low, plate]);
                    piece([c, 1.], [low, plate]);
                    piece([a, c], [frame.floor + high, plate]);
                }
                _ => piece([0., 1.], [low, plate]),
            }
            // The leaf that stands open inside.
            if b.kind == WallKind::Doorway && frame.make != Make::Hut {
                let (hinge, way) = if !b.corner[0] || b.corner[1] {
                    (0.10, -1.)
                } else {
                    (0.90, 1.)
                };
                let a = b.o + b.u * hinge - b.out * frame.half;
                let c = a + b.u * (way * 0.12) - b.out * 0.74;
                put(a.with_y(low), c.with_y(frame.floor + 2.0));
            }
        }
        for f in &bp.fixtures {
            let tall = match f.kind {
                FixtureKind::Shelf => 1.75,
                FixtureKind::Hearth if frame.make == Make::Framed => plate - frame.floor,
                FixtureKind::Hearth => 0.9,
                FixtureKind::Bed | FixtureKind::Table | FixtureKind::Desk => 0.75,
                _ => continue,
            };
            let at = Vec3::new(f32::from(f.cell.0) + 0.5, 0., f32::from(f.cell.1) + 0.5);
            let (dx, dz) = f.facing.step();
            let front = Vec3::new(f32::from(dx), 0., f32::from(dz));
            let side = Vec3::Y.cross(front) * 0.47;
            let far = if f.kind == FixtureKind::Shelf {
                -0.02
            } else {
                0.40
            };
            put(
                (at - side - front * 0.5).with_y(low),
                (at + side + front * far).with_y(frame.floor + tall),
            );
        }
        // The steps, from below as well.
        if let Some(f) = well.filter(|f| f.shape != chronicles_build::storeys::StairShape::Wall) {
            let cells = f.cells();
            for (i, ((x, z), dir)) in f.runs().into_iter().enumerate() {
                let (dx, dz) = dir.step();
                let d = Vec3::new(f32::from(dx), 0., f32::from(dz));
                let side = d.cross(Vec3::Y) * 0.5;
                let origin = Vec3::new(
                    f32::from(x) + 0.5,
                    frame.floor + bp.rise() * i as f32 * 0.5,
                    f32::from(z) + 0.5,
                ) - d * 0.5;
                for j in 0..FLIGHT / 2 {
                    let t = j as f32 / (FLIGHT / 2) as f32;
                    let at = origin + (d * 2. + Vec3::Y * bp.rise() * 0.5) * t;
                    put(
                        at - side - Vec3::Y * 0.18,
                        at + side + (d * 2. + Vec3::Y * bp.rise() * 0.5) / (FLIGHT / 2) as f32,
                    );
                }
            }
            for &(x, z) in &cells[2..cells.len() - 2] {
                let p = Vec3::new(
                    f32::from(x),
                    frame.floor + bp.rise() * 0.5 - 0.16,
                    f32::from(z),
                );
                put(p, p + Vec3::new(1., 0.16, 1.));
            }
        } else if let Some(f) = well {
            let way = |f: Facing| Vec3::new(f32::from(f.step().0), 0., f32::from(f.step().1));
            let (up, aside) = (way(f.up), way(f.aside));
            let foot = Vec3::new(f32::from(f.cell.0) + 0.5, 0., f32::from(f.cell.1) + 0.5)
                - (up + aside) * 0.5;
            for i in 0..FLIGHT {
                let s = [i, i + 1].map(|i| FOOT + RUN * i as f32 / FLIGHT as f32);
                let y = s.map(|s| frame.floor + climbed(s) * bp.rise());
                put(
                    (foot + up * s[0]).with_y((y[0] - 0.4).max(low)),
                    (foot + up * s[1] + aside).with_y(y[1]),
                );
            }
        }
        for p in frame.posts.iter().filter(|p| p.porch) {
            let half = Vec3::new(0.14, 0., 0.14);
            put((p.at - half).with_y(low), (p.at + half).with_y(plate));
        }
        let (mut a, mut b) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for &(x, z) in frame.cells.keys() {
            let c = Vec3::new(f32::from(x), 0., f32::from(z));
            a = a.min(c);
            b = b.max(c + Vec3::new(1., plate + 4., 1.));
        }
        Self {
            boxes,
            frame,
            middle: (a + b) * 0.5,
            reach: (b - a).length() * 0.5,
            well,
            nave: if bp.purpose.sacred() {
                bp.rise() * f32::from(bp.floors - 1)
            } else {
                0.
            },
        }
    }

    /// The same for storey `k`, as if it stood on the ground.
    pub fn over(bp: &Blueprint, k: u8) -> Self {
        Self::with(&bp.storey(k), bp.flight_from(k))
    }

    fn head(&self, x: f32, z: f32) -> f32 {
        let open = self.well.is_some_and(|f| f.height(x, z).is_some());
        self.frame.head(x, z) + self.nave + if open { 2.2 } else { 0. }
    }

    fn covered(&self, x: f32, z: f32) -> bool {
        let c = (x.floor() as i32, z.floor() as i32);
        i8::try_from(c.0)
            .ok()
            .zip(i8::try_from(c.1).ok())
            .is_some_and(|c| self.frame.cells.contains_key(&c))
    }

    /// The floor and the highest place for a lens over a point in the house.
    pub fn room(&self, x: f32, z: f32) -> Option<[f32; 2]> {
        self.covered(x, z)
            .then(|| [self.frame.floor, self.head(x, z)])
    }

    /// How much of `way` a lens as thick as `r` can go before it meets
    /// something. Both are in metres from the corner of the plot.
    pub fn free(&self, from: Vec3, way: Vec3, r: f32) -> f32 {
        let long = way.length();
        if long < 1e-4 || !self.near(from, way) {
            return 1.;
        }
        let mut most = 1_f32;
        for [low, high] in &self.boxes {
            // Whoever leans on a wall has it nearer than the lens would like.
            for r in [r, r * 0.4, 0.] {
                let (low, high) = (*low - r, *high + r);
                let within = from.cmpgt(low).all() && from.cmplt(high).all();
                if within {
                    continue;
                }
                if let Some(t) = enters(from, way, low, high) {
                    most = most.min(t);
                }
                break;
            }
        }
        let n = (long * most / STEP).ceil() as usize;
        for i in 1..=n {
            let t = (i as f32 * STEP / long).min(most);
            let p = from + way * t;
            if p.y < self.frame.floor + 1.2 || !self.covered(p.x, p.z) {
                continue;
            }
            let over = p.y + r * 0.5 - self.head(p.x, p.z);
            if (0.0..THICK).contains(&over) {
                return ((i - 1) as f32 * STEP / long).min(most);
            }
        }
        most
    }

    fn near(&self, from: Vec3, way: Vec3) -> bool {
        let t = ((self.middle - from).dot(way) / way.length_squared()).clamp(0., 1.);
        (from + way * t).distance(self.middle) < self.reach + 0.5
    }
}

/// Where a way goes into a box, as a share of it.
fn enters(from: Vec3, way: Vec3, low: Vec3, high: Vec3) -> Option<f32> {
    let over = way.map(|w| if w.abs() < 1e-6 { 1e-6 } else { w }).recip();
    let (a, b) = ((low - from) * over, (high - from) * over);
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    (near <= far && (0.0..1.).contains(&near)).then_some(near)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_build::{HousePreset, generate_house};
    use chronicles_core::GroundPoint;
    use chronicles_mind::{culture::CultureKey, era::Era};

    #[test]
    fn a_lens_stays_in_the_room_whichever_way_it_goes() {
        for era in Era::ALL {
            for preset in [HousePreset::Cottage, HousePreset::FamilyHome] {
                let bp = generate_house(
                    77,
                    era,
                    CultureKey::RiverCurrent,
                    GroundPoint { x: 0, z: 0 },
                    preset,
                );
                let sight = Sight::new(&bp);
                for p in bp.interior_walk_points() {
                    let from =
                        Vec3::new(p.x as f32 * 0.1, sight.frame.floor + 1.45, p.z as f32 * 0.1);
                    for k in 0..48 {
                        let turn = k as f32 * std::f32::consts::TAU / 48.;
                        let up = (k % 4) as f32 * 0.25;
                        let way = Vec3::new(turn.sin(), up, turn.cos()) * 7.;
                        let at = from + way * sight.free(from, way, 0.14);
                        for [low, high] in &sight.boxes {
                            let within =
                                at.cmpgt(*low + 0.01).all() && at.cmplt(*high - 0.01).all();
                            assert!(!within, "{era:?}/{preset:?}: {at} in {low}..{high}");
                        }
                        if let Some([_, head]) = sight.room(at.x, at.z) {
                            assert!(
                                at.y <= head + 0.02,
                                "{era:?}/{preset:?}: {at} above the ceiling at {head}"
                            );
                        }
                    }
                }
            }
        }
    }
}
