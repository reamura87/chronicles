//! One local metre grid for architecture, one orientation for all world queries.
//! Angles come from the street survey in whole degrees. Keep a fixed sine
//! table so decisions at the edges of plots never depend on platform libm.
use crate::{Blueprint, GroundPoint, WalkRect};
use serde::{Deserialize, Serialize};
#[cfg(test)]
mod tests;

const UNIT: i64 = 1_000_000;
const SIN: [i64; 91] = [
    0, 17452, 34899, 52336, 69756, 87156, 104528, 121869, 139173, 156434, 173648, 190809, 207912,
    224951, 241922, 258819, 275637, 292372, 309017, 325568, 342020, 358368, 374607, 390731, 406737,
    422618, 438371, 453990, 469472, 484810, 500000, 515038, 529919, 544639, 559193, 573576, 587785,
    601815, 615661, 629320, 642788, 656059, 669131, 681998, 694658, 707107, 719340, 731354, 743145,
    754710, 766044, 777146, 788011, 798636, 809017, 819152, 829038, 838671, 848048, 857167, 866025,
    874620, 882948, 891007, 898794, 906308, 913545, 920505, 927184, 933580, 939693, 945519, 951057,
    956305, 961262, 965926, 970296, 974370, 978148, 981627, 984808, 987688, 990268, 992546, 994522,
    996195, 997564, 998630, 999391, 999848, 1000000,
];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bearing(u16);

impl Bearing {
    pub fn new(degrees: i32) -> Self {
        Self(degrees.rem_euclid(360) as u16)
    }
    pub fn degrees(self) -> i32 {
        i32::from(self.0) % 360
    }
    pub fn straight(&self) -> bool {
        self.0 == 0
    }
    pub(crate) fn valid(self) -> bool {
        self.0 < 360
    }
    fn axis(self) -> (i64, i64) {
        let d = self.degrees() as usize;
        let (s, c) = (SIN[d % 90], SIN[90 - d % 90]);
        match d / 90 {
            0 => (c, s),
            1 => (-s, c),
            2 => (-c, -s),
            _ => (s, -c),
        }
    }
    pub fn unit(self) -> [f32; 2] {
        let (c, s) = self.axis();
        [c as f32 / UNIT as f32, s as f32 / UNIT as f32]
    }
    pub fn offset(self, x: i32, z: i32) -> (i32, i32) {
        if self.straight() {
            return (x, z);
        }
        let (c, s) = self.axis();
        let (x, z) = (i64::from(x), i64::from(z));
        let nearest = |v: i64| ((v + v.signum() * (UNIT / 2)) / UNIT) as i32;
        (nearest(x * c - z * s), nearest(x * s + z * c))
    }
    pub fn world(self, origin: GroundPoint, x: i32, z: i32) -> GroundPoint {
        let (dx, dz) = self.offset(x, z);
        GroundPoint {
            x: origin.x.saturating_add(dx),
            z: origin.z.saturating_add(dz),
        }
    }
    /// Floor before rounding, also for the negative cells outside a door.
    pub fn cell(self, origin: GroundPoint, p: GroundPoint) -> (i32, i32) {
        if self.straight() {
            return (
                p.x.saturating_sub(origin.x).div_euclid(10),
                p.z.saturating_sub(origin.z).div_euclid(10),
            );
        }
        let (c, s) = self.axis();
        let x = i64::from(p.x) - i64::from(origin.x);
        let z = i64::from(p.z) - i64::from(origin.z);
        (
            (x * c + z * s).div_euclid(10 * UNIT) as i32,
            (z * c - x * s).div_euclid(10 * UNIT) as i32,
        )
    }

    /// Every metre tile with positive area under this oriented unit square.
    /// Test both sets of separating axes. Centres alone miss slim corners.
    pub(crate) fn tiles(
        self,
        origin: GroundPoint,
        i: i32,
        j: i32,
    ) -> impl Iterator<Item = (i32, i32)> {
        let (c, s) = self.axis();
        let (x, z) = (i64::from(i) * 10 + 5, i64::from(j) * 10 + 5);
        let px = i64::from(origin.x) * UNIT + x * c - z * s;
        let pz = i64::from(origin.z) * UNIT + x * s + z * c;
        let reach = 5 * (c.abs() + s.abs());
        let range = move |v: i64| {
            ((v - reach).div_euclid(10 * UNIT) as i32)
                ..=((v + reach - 1).div_euclid(10 * UNIT) as i32)
        };
        range(px).flat_map(move |a| {
            range(pz).filter_map(move |b| {
                let dx = (i64::from(a) * 10 + 5) * UNIT - px;
                let dz = (i64::from(b) * 10 + 5) * UNIT - pz;
                ((dx * c + dz * s).abs().max((dz * c - dx * s).abs()) < (5 * UNIT + reach) * UNIT)
                    .then_some((a, b))
            })
        })
    }
}

impl Blueprint {
    pub fn world_point(&self, x: i32, z: i32) -> GroundPoint {
        let (x, z) = self.offset_plan(x, z);
        self.bearing.world(self.origin, x, z)
    }

    fn offset_plan(&self, x: i32, z: i32) -> (i32, i32) {
        let Some(f) = self.frontage.as_ref() else {
            return (x, z);
        };
        let [u, v] = f.map(x as f32 * 0.1, z as f32 * 0.1, false);
        ((u * 10.).round() as i32, (v * 10.).round() as i32)
    }

    pub fn pivot(&self) -> (i32, i32) {
        self.layout_rect(0).map_or(
            (i32::from(self.width) * 5, i32::from(self.depth) * 5),
            |r| {
                (
                    r.min.x - self.origin.x + (r.max.x - r.min.x) / 2,
                    r.min.z - self.origin.z + (r.max.z - r.min.z) / 2,
                )
            },
        )
    }
    /// Subtract the same rounded offset that will be added on the next
    /// turn. Even a full series of small turns cannot move the pivot.
    pub fn turn_to(&mut self, degrees: i32) {
        let (x, z) = self.pivot();
        let p = self.world_point(x, z);
        self.bearing = Bearing::new(degrees);
        let (x, z) = self.offset_plan(x, z);
        let (dx, dz) = self.bearing.offset(x, z);
        self.origin = GroundPoint {
            x: p.x - dx,
            z: p.z - dz,
        };
    }
    pub fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        // A 20 m canvas spans fewer than 32 world tiles after a turn.
        // One bit per tile avoids measuring the same piece of land again.
        let mut mask = [0_u32; 32];
        self.occupied_cells()
            .flat_map(|(x, z)| self.bearing.tiles(self.origin, x, z))
            .filter(move |&(x, z)| {
                let row = &mut mask[x.rem_euclid(32) as usize];
                let bit = 1u32 << z.rem_euclid(32);
                let fresh = *row & bit == 0;
                *row |= bit;
                fresh
            })
    }
    /// Working distance to the occupied local cells, not to the empty
    /// wedges in the world bounding box of a diagonal house.
    pub fn distance_to_floor(&self, p: GroundPoint) -> Option<i32> {
        let reverse = Bearing::new(-self.bearing.degrees());
        let (x, z) = reverse.offset(p.x - self.origin.x, p.z - self.origin.z);
        self.occupied_cells()
            .map(|(i, j)| {
                let dx = (x - 10 * i - 5).abs();
                let dz = (z - 10 * j - 5).abs();
                (dx.max(dz) - 5).max(0)
            })
            .min()
    }
    pub fn local_plan(&self) -> Self {
        let mut plan = self.clone();
        plan.bearing = Bearing::default();
        plan.frontage = None;
        plan
    }
    pub fn footprint_rect(&self, pad: i32) -> Option<WalkRect> {
        if !self.shaped() {
            return self.layout_rect(pad);
        }
        let mut r = self.layout_rect(0)?;
        if self.frontage.is_some() {
            r.min = GroundPoint {
                x: i32::MAX,
                z: i32::MAX,
            };
            r.max = GroundPoint {
                x: i32::MIN,
                z: i32::MIN,
            };
            for (i, j) in self.occupied_cells() {
                let (x, z) = (self.origin.x + 10 * i, self.origin.z + 10 * j);
                r.min.x = r.min.x.min(x);
                r.min.z = r.min.z.min(z);
                r.max.x = r.max.x.max(x + 10);
                r.max.z = r.max.z.max(z + 10);
            }
        }
        let mut min = GroundPoint {
            x: i32::MAX,
            z: i32::MAX,
        };
        let mut max = GroundPoint {
            x: i32::MIN,
            z: i32::MIN,
        };
        let (c, s) = self.bearing.axis();
        for x in [r.min.x - self.origin.x, r.max.x - self.origin.x] {
            for z in [r.min.z - self.origin.z, r.max.z - self.origin.z] {
                let (x, z) = (i64::from(x), i64::from(z));
                let (a, b) = (x * c - z * s, x * s + z * c);
                let lo = |v: i64| v.div_euclid(UNIT) as i32 - pad;
                let hi = |v: i64| -(-v).div_euclid(UNIT) as i32 + pad;
                min.x = min.x.min(self.origin.x + lo(a));
                min.z = min.z.min(self.origin.z + lo(b));
                max.x = max.x.max(self.origin.x + hi(a));
                max.z = max.z.max(self.origin.z + hi(b));
            }
        }
        Some(WalkRect { min, max })
    }
}

/// For parallel unturned plans, index the projected bays once. Convert
/// the clearance in decimetres to inclusive row and bit ranges, even
/// after a turn has left either origin between whole metres.
pub(crate) fn grid_overlap(a: &Blueprint, b: &Blueprint, exclusive: u32) -> bool {
    const N: usize = crate::MAX_GRID as usize;
    let span = |a: i32, b: i32| {
        let d = i64::from(a) - i64::from(b);
        let r = i64::from(exclusive) - 1;
        (-((r - d).div_euclid(10)), (d + r).div_euclid(10))
    };
    let (left, right) = span(a.origin.x, b.origin.x);
    let (near, far) = span(a.origin.z, b.origin.z);
    let mut rows = [0u32; N];
    for &(x, z) in b.projected_cells() {
        if (x as usize) < N && (z as usize) < N {
            rows[z as usize] |= 1 << x;
        }
    }
    a.projected_cells().any(|&(x, z)| {
        let (x, z) = (i64::from(x), i64::from(z));
        let x0 = (x + left).max(0);
        let x1 = (x + right).min(N as i64 - 1);
        if x0 > x1 {
            return false;
        }
        let mask = ((1u32 << (x1 - x0 + 1)) - 1) << x0;
        ((z + near).max(0)..=(z + far).min(N as i64 - 1)).any(|j| rows[j as usize] & mask != 0)
    })
}

/// Compute the separating axes once per pair. Narrow checks use unrounded
/// cell centres so two parallel houses can sit either side of a bend.
pub(crate) fn overlap(a: &Blueprint, b: &Blueprint, exclusive: u32) -> bool {
    let (ac, as_) = a.bearing.axis();
    let (bc, bs) = b.bearing.axis();
    let reach = 5 * (UNIT * UNIT + (ac * bc + as_ * bs).abs() + (ac * bs - as_ * bc).abs())
        + (i64::from(exclusive) - 10) * UNIT * UNIT;
    let centre = |bp: &Blueprint, c: i64, s: i64, (x, z): (i32, i32)| {
        let (x, z) = (i64::from(x) * 10 + 5, i64::from(z) * 10 + 5);
        (
            i64::from(bp.origin.x) * UNIT + x * c - z * s,
            i64::from(bp.origin.z) * UNIT + x * s + z * c,
        )
    };
    a.occupied_cells().any(|i| {
        let (x, z) = centre(a, ac, as_, i);
        b.occupied_cells().any(|j| {
            let (u, v) = centre(b, bc, bs, j);
            let (dx, dz) = (x - u, z - v);
            let hits =
                |c: i64, s: i64| (dx * c + dz * s).abs().max((dz * c - dx * s).abs()) < reach;
            hits(ac, as_) && hits(bc, bs)
        })
    })
}

impl Blueprint {
    /// Compile local barriers into the existing decimetre walk map only
    /// when construction changes. Merge adjacent spans, leaving the actual
    /// gap through each jamb. A diagonal AABB alone would seal the door.
    pub fn turn_obstacles(&self, rects: Vec<WalkRect>) -> Vec<WalkRect> {
        if !self.shaped() || rects.is_empty() {
            return rects;
        }
        let (c, s) = self.bearing.axis();
        let mut rows = Vec::new();
        for r in rects {
            let [x0, x1] = [r.min.x, r.max.x].map(|x| x - self.origin.x);
            let [z0, z1] = [r.min.z, r.max.z].map(|z| z - self.origin.z);
            // Bound each span by its endpoints and intervening knots.
            // A long curved barrier can extend beyond either end.
            let (mut left, mut right, mut bottom, mut top) =
                (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
            let pad = if self.frontage.is_some() { 2 } else { 1 };
            let mut include = |x, z| {
                let (u, v) = self.offset_plan(x, z);
                let (i, j) = self.bearing.offset(u, v);
                left = left.min(i - pad);
                right = right.max(i + pad);
                bottom = bottom.min(j - pad);
                top = top.max(j + pad);
            };
            for (x, z) in [(x0, z0), (x0, z1), (x1, z0), (x1, z1)] {
                include(x, z);
            }
            if let Some(f) = &self.frontage {
                if f.along_z() {
                    for v in z0.div_euclid(10) + 1..=(z1 - 1).div_euclid(10) {
                        include(x0, v * 10);
                        include(x1, v * 10);
                    }
                } else {
                    for u in x0.div_euclid(10) + 1..=(x1 - 1).div_euclid(10) {
                        include(u * 10, z0);
                        include(u * 10, z1);
                    }
                }
            }
            let within = |v: i64, lo: i32, hi: i32| {
                (i64::from(lo) * UNIT..=i64::from(hi) * UNIT).contains(&v)
            };
            for y in bottom..=top {
                let mut first = i32::MAX;
                let mut last = i32::MIN;
                let z = i64::from(y);
                for i in left..=right {
                    let x = i64::from(i);
                    let (a, b) = (x * c + z * s, z * c - x * s);
                    let hit = if let Some(f) = &self.frontage {
                        let [u, v] = f.map(
                            a as f32 / (10 * UNIT) as f32,
                            b as f32 / (10 * UNIT) as f32,
                            true,
                        );
                        let inside = |p: f32, l: i32, h: i32| {
                            p * 10. >= l as f32 - 0.0001 && p * 10. <= h as f32 + 0.0001
                        };
                        inside(u, x0, x1) && inside(v, z0, z1)
                    } else {
                        within(a, x0, x1) && within(b, z0, z1)
                    };
                    if hit {
                        first = first.min(i);
                        last = i;
                    } else if first <= last {
                        rows.push((y, first, last));
                        first = i32::MAX;
                    }
                }
                if first <= last {
                    rows.push((y, first, last));
                }
            }
        }
        rows.sort_unstable();
        let mut out: Vec<WalkRect> = Vec::new();
        let mut rows = rows.into_iter().peekable();
        while let Some((y, x, mut end)) = rows.next() {
            while let Some(&(_, _, b)) = rows.peek().filter(|(j, a, _)| *j == y && *a <= end + 1) {
                end = end.max(b);
                rows.next();
            }
            let z = self.origin.z + y;
            let (a, b) = (self.origin.x + x, self.origin.x + end);
            if let Some(prev) = out
                .iter_mut()
                .rev()
                .take_while(|r| r.max.z >= z - 1)
                .find(|r| r.min.x == a && r.max.x == b && r.max.z == z - 1)
            {
                prev.max.z = z;
            } else {
                out.push(WalkRect {
                    min: GroundPoint { x: a, z },
                    max: GroundPoint { x: b, z },
                });
            }
        }
        out
    }
}
