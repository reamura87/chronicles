//! The drawing frame rotates around its centre. World metres, including
//! earlier brush strokes, never move. All transforms use *local* offsets so
//! even near the antimeridian we can still pick a one-metre cell.
use super::*;

const HALF: f32 = SIDE as f32 / 2.;
// A 40 m square rotated 45 degrees spans 56.57 m.
pub(super) const PAD: i32 = 9;
pub(super) const WIDTH: i32 = SIDE + 2 * PAD;
pub(in crate::build) const TURN: i32 = 15;

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub degrees: i32,
    axis: Vec2,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            degrees: 0,
            axis: Vec2::X,
        }
    }
}

impl Frame {
    fn new(degrees: i32) -> Self {
        let degrees = degrees.rem_euclid(360);
        let axis = match degrees {
            0 => Vec2::X,
            90 => Vec2::Y,
            180 => Vec2::NEG_X,
            270 => Vec2::NEG_Y,
            _ => Vec2::from_angle((degrees as f32).to_radians()),
        };
        Self { degrees, axis }
    }
    pub(super) fn world(self, local: Vec2) -> Vec2 {
        let p = local - Vec2::splat(HALF);
        self.axis * p.x + self.axis.perp() * p.y + Vec2::splat(HALF)
    }
    fn local(self, world: Vec2) -> Vec2 {
        let p = world - Vec2::splat(HALF);
        Vec2::new(p.dot(self.axis), p.dot(self.axis.perp())) + Vec2::splat(HALF)
    }
}

impl Board {
    pub(in crate::build) fn degrees(&self) -> i32 {
        self.frame.degrees
    }
    pub(in crate::build) fn turn(&mut self, angle: i32) {
        self.frame = Frame::new(angle);
        self.cancel_stroke();
        self.revision += 1;
    }
    pub(in crate::build) fn cancel_stroke(&mut self) {
        self.from = None;
        self.hover = None;
        self.via = None;
        self.route.reset();
    }
    pub(in crate::build) fn at(&self, uv: Vec2) -> Option<Cell> {
        let p = self.frame.local(uv);
        let inside = |x: f32| (0.0..SIDE as f32).contains(&x);
        if !inside(p.x) || !inside(p.y) {
            return None;
        }
        Some((
            self.anchor.0 + uv.x.floor() as i32,
            self.anchor.1 + uv.y.floor() as i32,
        ))
    }
    fn projected(&self, (x, z): Cell) -> Vec2 {
        self.frame.local(Vec2::new(
            (x - self.anchor.0) as f32 + 0.5,
            (z - self.anchor.1) as f32 + 0.5,
        ))
    }
    pub(super) fn inside(&self, cell: Cell) -> bool {
        let p = self.projected(cell);
        p.cmpge(Vec2::ZERO).all() && p.cmplt(Vec2::splat(SIDE as f32)).all()
    }
    pub(in crate::build) fn bucket(&self, cell: Cell) -> Cell {
        let n = self.snap();
        let p = (self.projected(cell) / n as f32)
            .floor()
            .as_ivec2()
            .clamp(IVec2::ZERO, IVec2::splat(SIDE / n - 1));
        (p.x, p.y)
    }
    pub(super) fn road_origin(&self, cell: Cell) -> Cell {
        if self.snap() == 1 {
            return cell;
        }
        let (i, j) = self.bucket(cell);
        let n = self.snap() as f32;
        let uv = self
            .frame
            .world((Vec2::new(i as f32, j as f32) + Vec2::splat(0.5)) * n)
            - Vec2::splat(n / 2.);
        (
            self.anchor.0 + uv.x.round() as i32,
            self.anchor.1 + uv.y.round() as i32,
        )
    }
    pub(in crate::build) fn stroke(
        &self,
        brush: Brush,
        from: Cell,
        to: Cell,
        mut emit: impl FnMut(Cell),
    ) {
        if brush == Brush::Pen {
            chronicles_build::district::yard(to).for_each(emit);
            return;
        }
        if brush == Brush::Gate {
            emit(to);
            return;
        }
        if brush == Brush::Contour {
            self.route.tiles(self.snap(), &mut emit);
            return;
        }
        let n = self.snap();
        let ((x, z), (u, v)) = (self.bucket(from), self.bucket(to));
        // Use a four-connected line in the *world* grid for thin barriers.
        // Rotating a staircase would leave diagonal holes in a wall or ditch.
        if matches!(brush, Brush::Road | Brush::Wall | Brush::Dig) {
            let ((i, j), (l, m), step) = if self.degrees() % 90 == 0 {
                (self.road_origin(from), self.road_origin(to), n)
            } else {
                (self.road_origin(from), self.road_origin(to), 1)
            };
            let (dx, dz) = ((l - i).abs() / step, (m - j).abs() / step);
            let (mut a, mut b) = (0, 0);
            let mut previous = None;
            loop {
                let (xx, zz) = (
                    i + step * a * (l - i).signum(),
                    j + step * b * (m - j).signum(),
                );
                for h in xx..xx + n {
                    for k in zz..zz + n {
                        if previous.is_some_and(|(px, pz)| {
                            (px..px + n).contains(&h) && (pz..pz + n).contains(&k)
                        }) {
                            continue;
                        }
                        if self.inside((h, k)) {
                            emit((h, k));
                        }
                    }
                }
                previous = Some((xx, zz));
                if (a, b) == (dx, dz) {
                    break;
                }
                if (2 * a + 1) * dz <= (2 * b + 1) * dx {
                    a += 1;
                } else {
                    b += 1;
                }
            }
            return;
        }
        // Inverse rasterization guarantees no double fills or unpainted
        // seams when adjacent parcels are drawn separately.
        let lo = Vec2::new((x.min(u) * n) as f32, (z.min(v) * n) as f32);
        let hi = Vec2::new(((x.max(u) + 1) * n) as f32, ((z.max(v) + 1) * n) as f32);
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for i in [lo.x, hi.x] {
            for j in [lo.y, hi.y] {
                let p = self.frame.world(Vec2::new(i, j));
                min = min.min(p);
                max = max.max(p);
            }
        }
        let mut any = false;
        for i in min.x.floor() as i32..max.x.ceil() as i32 {
            for j in min.y.floor() as i32..max.y.ceil() as i32 {
                let cell = (self.anchor.0 + i, self.anchor.1 + j);
                let p = self.projected(cell);
                if p.cmpge(lo).all() && p.cmplt(hi).all() {
                    emit(cell);
                    any = true;
                }
            }
        }
        if !any && from == to {
            emit(to);
        }
    }
}

/// Principal axis of the connected street beside the cursor. A nearby
/// parallel street or a different road across a gap must not bias the fit.
fn street_axis(at: Cell, mut street: impl FnMut(Cell) -> bool) -> Option<(i32, Cell)> {
    const R: i32 = chronicles_build::MAX_GRID as i32;
    const W: usize = (2 * R + 1) as usize;
    let mut nearest = None;
    for x in -R..=R {
        for z in -R..=R {
            let key = (x * x + z * z, (at.0 + x, at.1 + z));
            if key.0 <= R * R && nearest.is_none_or(|old| key < old) && street(key.1) {
                nearest = Some(key);
            }
        }
    }
    let (_, center) = nearest?;
    let mut seen = [false; W * W];
    let mut todo = [(0i32, 0i32); W * W];
    let (mut head, mut tail) = (0, 1);
    let slot = |i: i32, j: i32| ((i + R) as usize) * W + (j + R) as usize;
    seen[slot(0, 0)] = true;
    let (mut sx, mut sz, mut xx, mut zz, mut xz) = (0, 0, 0, 0, 0);
    while head < tail {
        let (x, z) = todo[head];
        head += 1;
        sx += x;
        sz += z;
        xx += x * x;
        zz += z * z;
        xz += x * z;
        for (i, j) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
            if i * i + j * j > (R / 2).pow(2) || seen[slot(i, j)] {
                continue;
            }
            seen[slot(i, j)] = true;
            if street((center.0 + i, center.1 + j)) {
                todo[tail] = (i, j);
                tail += 1;
            }
        }
    }
    let n = tail as i32;
    let (a, b) = (n * (xx - zz) - sx * sx + sz * sz, 2 * (n * xz - sx * sz));
    if a == 0 && b == 0 {
        return None;
    }
    Some((
        ((b as f64).atan2(a as f64).to_degrees() * 0.5).round() as i32,
        center,
    ))
}

fn tangent(at: Cell, street: impl FnMut(Cell) -> bool) -> Option<i32> {
    street_axis(at, street).map(|s| s.0)
}

impl Planner {
    pub(in crate::build) fn face_street(&mut self, v: &Village, c: &direct::Control) -> bool {
        let bp = &self.draft;
        let (x, z) = bp.pivot();
        let mid = bp.world_point(x, z);
        let at = (mid.x.div_euclid(10), mid.z.div_euclid(10));
        let Some((angle, p)) = street_axis(at, |p| {
            if let Some(land) = v.ledger.district.at(p) {
                return land.street();
            }
            c.lanes.at(spot(p)) == chronicles_core::Tread::Laid
                || (c.paving.0.contains(&p) && c.water.field(p.0, p.1).is_none())
        }) else {
            self.status = "Geser denah ke dekat ruas jalan yang jelas".into();
            self.good = false;
            self.touch();
            return false;
        };
        // A street axis has two normals. Keep the entrance on the street side.
        let front = bp.exterior_entries().first().map_or(90, |e| {
            match (e.outside.0 - e.inside.0, e.outside.1 - e.inside.1) {
                (1, 0) => 0,
                (-1, 0) => 180,
                (0, -1) => 270,
                _ => 90,
            }
        });
        let [u, v] = chronicles_build::Bearing::new(angle).unit();
        let q = spot(p);
        let side = (q.z - mid.z) as f32 * u - (q.x - mid.x) as f32 * v;
        self.remember();
        self.draft
            .turn_to(angle + if side >= 0. { 90 } else { -90 } - front);
        self.from = None;
        self.hover = None;
        true
    }
    pub(in crate::build) fn rotate_grid(&mut self, angle: i32) {
        self.board.turn(angle);
        self.gaze.fit_grid(angle);
        self.touch();
    }
    pub(in crate::build) fn align(&mut self, v: &Village, c: &direct::Control) {
        let b = &self.board;
        let at = b
            .hover
            .or(b.last)
            .unwrap_or((b.anchor.0 + SIDE / 2, b.anchor.1 + SIDE / 2));
        let district = b.preview.as_ref().map_or(&v.ledger.district, |p| &p.ground);
        let direction = tangent(at, |p| {
            if let Some(&use_) = b.sketch.paint.get(&p)
                && !matches!(use_, Land::House | Land::Store)
            {
                return use_.street();
            }
            if let Some(land) = district.at(p) {
                return land.street();
            }
            c.lanes.at(spot(p)) == chronicles_core::Tread::Laid
                || (c.paving.0.contains(&p) && c.water.field(p.0, p.1).is_none())
        });
        if let Some(angle) = direction {
            self.rotate_grid(angle);
            if !self.good {
                self.survey(v, c);
            }
        } else {
            self.status = "Arahkan kursor ke ruas jalan yang jelas, lalu tekan T".into();
            self.good = false;
            self.touch();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn align_to_the_local_street_not_its_neighbours() {
        assert_eq!(tangent((0, 0), |(x, z)| z == 0 || x == 3 && z > 2), Some(0));
        assert_eq!(tangent((4, 3), |(x, _)| x == 5), Some(90));
        assert_eq!(tangent((0, 0), |(x, z)| x == z || x == z + 1), Some(45));
        assert_eq!(tangent((0, 0), |_| false), None);
    }
    #[test]
    fn adjacent_rotated_plots_tile_exactly_and_ditches_are_connected() {
        let mut b = Board {
            anchor: (-145, 222),
            ..default()
        };
        for angle in (0..360).step_by(15) {
            b.turn(angle);
            let mut count = std::collections::BTreeSet::new();
            for (a, z) in [(0., 20.), (20., 40.)] {
                let from = b.at(b.frame.world(Vec2::new(a + 0.5, 0.5))).unwrap();
                let to = b.at(b.frame.world(Vec2::new(z - 0.5, 39.5))).unwrap();
                b.stroke(Brush::Field, from, to, |p| {
                    assert!(count.insert(p));
                });
            }
            assert!(count.len() >= SIDE.pow(2) as usize - SIDE as usize);
            let mut last: Option<Cell> = None;
            b.stroke(Brush::Dig, (-136, 236), (-115, 247), |p| {
                if let Some(q) = last {
                    assert_eq!((q.0 - p.0).abs() + (q.1 - p.1).abs(), 1);
                }
                last = Some(p);
            });
        }
    }
}
