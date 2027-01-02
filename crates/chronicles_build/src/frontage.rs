//! Cross sections of a frontage. The editable plan is always in local bays.
//! Keep the two street edges at each cross section in decimetres. Interpolating
//! the same knots in both directions gives a reversible trapezoid or bend.
use crate::{Blueprint, GroundPoint, MAX_GRID};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frontage {
    across_z: bool,
    start: u8,
    length: u8,
    width: u8,
    #[serde(deserialize_with = "read_edges")]
    edges: [[u8; 2]; MAX_GRID as usize + 1],
}

// Original saves carried eleven knots. Pad their unused tail on read.
fn read_edges<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<[[u8; 2]; MAX_GRID as usize + 1], D::Error> {
    let data = Vec::<[u8; 2]>::deserialize(d)?;
    let mut out = [[0; 2]; MAX_GRID as usize + 1];
    if data.len() != out.len() && data.len() != crate::blueprint::PRESET_GRID as usize + 1 {
        return Err(serde::de::Error::custom("Invalid frontage length"));
    }
    out[..data.len()].copy_from_slice(&data);
    Ok(out)
}

impl Frontage {
    fn xy<T>(&self, a: T, b: T) -> (T, T) {
        if self.across_z { (b, a) } else { (a, b) }
    }
    pub fn along_z(&self) -> bool {
        !self.across_z
    }
    pub fn valid(&self) -> bool {
        let end = usize::from(self.start) + usize::from(self.length);
        (2..=MAX_GRID as u8).contains(&self.width)
            && self.length >= 2
            && end <= MAX_GRID as usize
            && self.edges[..=self.length as usize]
                .iter()
                .all(|&[a, b]| b <= MAX_GRID as u8 * 10 && b.saturating_sub(a) >= 20)
    }
    /// Fit only gradual changes of width. A large jump or a gap is a wing
    /// or a courtyard and must keep its actual floor topology.
    pub(crate) fn fit(cells: &[(i32, i32)]) -> Option<Self> {
        let fit = |across_z| {
            let mut out = Self {
                across_z,
                start: MAX_GRID as u8,
                length: 0,
                width: 0,
                edges: [[0; 2]; MAX_GRID as usize + 1],
            };
            let mut rows = [[MAX_GRID as u8, 0]; MAX_GRID as usize];
            let mut end = 0;
            for &(x, z) in cells {
                let (i, j) = out.xy(x as u8, z as u8);
                out.start = out.start.min(j);
                end = end.max(j + 1);
                let r = &mut rows[j as usize];
                r[0] = r[0].min(i);
                r[1] = r[1].max(i + 1);
            }
            out.length = end - out.start;
            let rows = &rows[out.start as usize..end as usize];
            if rows.iter().any(|&[l, r]| r.saturating_sub(l) < 2)
                || rows.iter().map(|&[l, r]| usize::from(r - l)).sum::<usize>() != cells.len()
            {
                return None;
            }
            let mut changes = [0, 0];
            for pair in rows.windows(2) {
                for (i, count) in changes.iter_mut().enumerate() {
                    match pair[0][i].abs_diff(pair[1][i]) {
                        0 => {}
                        1 => *count += 1,
                        _ => return None,
                    }
                }
            }
            if changes[0].max(changes[1]) < 2 {
                return None;
            }
            let mut narrow = MAX_GRID as u8;
            for k in 0..=rows.len() {
                let [l, r] = rows[k.saturating_sub(1)];
                let [a, b] = rows[k.min(rows.len() - 1)];
                let (l, r) = (l.max(a), r.min(b));
                if r.saturating_sub(l) < 2 {
                    return None;
                }
                narrow = narrow.min(r - l);
                out.edges[k] = [10 * l, 10 * r];
            }
            // Replace sequences of stair steps by chords that stay inside
            // the reservation, then size the editable bays from that profile.
            out.smooth();
            for &[l, r] in &out.edges[..=rows.len()] {
                narrow = narrow.min((r - l) / 10);
            }
            // Span bays near one metre, without reducing the width of the
            // narrowest passage below the space needed for a doorway.
            out.width = ((cells.len() + rows.len() / 2) / rows.len())
                .min(usize::from(narrow) * 5 / 4) as u8;
            Some((changes[0] + changes[1], out))
        };
        [fit(false), fit(true)]
            .into_iter()
            .flatten()
            .max_by_key(|e| e.0)
            .map(|v| v.1)
    }
    /// Join as many intermediate knots as possible without cutting
    /// through a street or discarding an entire metre of usable floor.
    fn smooth(&mut self) {
        let last = usize::from(self.length);
        for side in 0..2 {
            let mut i = 0;
            while i + 1 < last {
                let start = i32::from(self.edges[i][side]);
                let mut end = i + 1;
                for j in (i + 2..=last).rev() {
                    let delta = i32::from(self.edges[j][side]) - start;
                    let chord =
                        |k: usize| (start + (delta * (k - i) as i32) / (j - i) as i32) as u8;
                    if (i + 1..j).all(|k| {
                        let [l, r] = self.edges[k];
                        let q = chord(k);
                        if side == 0 {
                            q >= l && q - l < 10 && r.saturating_sub(q) >= 20
                        } else {
                            q <= r && r - q < 10 && q.saturating_sub(l) >= 20
                        }
                    }) {
                        for k in i + 1..j {
                            self.edges[k][side] = chord(k);
                        }
                        end = j;
                        break;
                    }
                }
                i = end;
            }
        }
    }

    pub fn map_position(&self, p: glam::Vec3, reverse: bool) -> glam::Vec3 {
        let [x, z] = self.map(p.x, p.z, reverse);
        glam::Vec3::new(x, p.y, z)
    }

    pub fn cell(&self, bearing: crate::Bearing, origin: GroundPoint, p: GroundPoint) -> (i32, i32) {
        let [c, s] = bearing.unit();
        let x = (p.x - origin.x) as f32 * 0.1;
        let z = (p.z - origin.z) as f32 * 0.1;
        let [u, v] = self.map(x * c + z * s, z * c - x * s, true);
        (u.floor() as i32, v.floor() as i32)
    }
    pub(crate) fn bays(self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.width).flat_map(move |i| {
            (self.start..self.start + self.length).map(move |j| self.xy(i32::from(i), i32::from(j)))
        })
    }
    fn knots(&self, j: i32) -> [i32; 2] {
        let end = i32::from(self.length.min(MAX_GRID as u8));
        self.edges[(j - i32::from(self.start)).clamp(0, end) as usize].map(i32::from)
    }

    pub fn bends_at(&self, j: i32) -> bool {
        let (a, b, c) = (self.knots(j - 1), self.knots(j), self.knots(j + 1));
        (0..2).any(|i| a[i] + c[i] != 2 * b[i])
    }

    fn limits(&self, v: f32) -> (f32, f32, f32, f32) {
        let j = v.floor() as i32;
        let [l, r] = self.knots(j);
        let [a, b] = self.knots(j.saturating_add(1));
        let t = v - j as f32;
        let (dl, dr) = ((a - l) as f32 * 0.1, (b - r) as f32 * 0.1);
        (l as f32 * 0.1 + t * dl, r as f32 * 0.1 + t * dr, dl, dr)
    }

    /// Project an across/along pair and return the scale and shear needed
    /// for normals. Outside the walls, eaves and steps keep their real size.
    pub fn section(&self, u: f32, v: f32) -> (f32, f32, f32) {
        let (l, r, dl, dr) = self.limits(v);
        let w = f32::from(self.width.max(1));
        if u < 0. {
            (l + u, 1., dl)
        } else if u > w {
            (r + u - w, 1., dr)
        } else {
            let scale = (r - l) / w;
            (l + u * scale, scale, dl + (dr - dl) * u / w)
        }
    }

    /// Local coordinates in metres. Reverse the projection for picking,
    /// room occupancy and movement on the same cross sections.
    pub fn map(&self, x: f32, z: f32, reverse: bool) -> [f32; 2] {
        let (across, along) = self.xy(x, z);
        let u = if reverse {
            let (l, r, _, _) = self.limits(along);
            let w = f32::from(self.width);
            if across < l {
                across - l
            } else if across > r {
                w + across - r
            } else {
                (across - l) * w / (r - l)
            }
        } else {
            self.section(across, along).0
        };
        let (x, z) = self.xy(u, along);
        [x, z]
    }

    // Local metre tiles reserved by a bay. Evaluate both ends of the strip
    // using integer fractions. No footprint extends beyond the painted plot.
    pub(crate) fn span(&self, x: i32, z: i32) -> (i32, i32, i32, i32) {
        if self.width == 0 || self.length > MAX_GRID as u8 {
            return (x, z, x + 1, z + 1);
        }
        let (u, v) = self.xy(x, z);
        let edge = |j: i32, i: i32| {
            let [a, b] = self.edges
                [(j - i32::from(self.start)).clamp(0, i32::from(self.length)) as usize]
                .map(i32::from);
            let w = i32::from(self.width);
            if i >= w {
                (b + 10 * (i - w)) * w
            } else {
                a * w + (b - a) * i
            }
        };
        let unit = 10 * i32::from(self.width);
        let a = edge(v, u).min(edge(v + 1, u)) / unit;
        let b = (edge(v, u + 1).max(edge(v + 1, u + 1)) + unit - 1) / unit;
        let (x, z) = self.xy(a, v);
        let (right, end) = self.xy(b, v + 1);
        (x, z, right, end)
    }
}

impl Blueprint {
    pub(crate) fn area_of(&self, (x, z): (i8, i8)) -> f32 {
        if self.frontage.is_none() {
            return 1.;
        }
        let (x, z) = (f32::from(x), f32::from(z));
        let [a, b] = self.plan_point(x, z);
        let [c, d] = self.plan_point(x + 1., z);
        let [e, f] = self.plan_point(x + 1., z + 1.);
        let [g, h] = self.plan_point(x, z + 1.);
        // Half the cross product of the diagonals.
        ((e - a) * (h - d) - (f - b) * (g - c)) * 0.5
    }

    pub(crate) fn wall_length(&self, e: crate::WallEdge) -> f32 {
        if self.frontage.is_none() {
            return 1.;
        }
        let (x, z) = (f32::from(e.x), f32::from(e.z));
        let [a, b] = self.plan_point(x, z);
        let [c, d] = match e.axis {
            crate::WallAxis::Horizontal => self.plan_point(x + 1., z),
            crate::WallAxis::Vertical => self.plan_point(x, z + 1.),
        };
        ((c - a) * (c - a) + (d - b) * (d - b)).sqrt()
    }

    pub fn shaped(&self) -> bool {
        self.frontage.is_some() || !self.bearing.straight()
    }
    pub fn plan_point(&self, x: f32, z: f32) -> [f32; 2] {
        self.frontage
            .as_ref()
            .map_or([x, z], |f| f.map(x, z, false))
    }
    pub fn unproject(&self, x: f32, z: f32) -> [f32; 2] {
        self.frontage.as_ref().map_or([x, z], |f| f.map(x, z, true))
    }
    pub fn cell_at(&self, p: GroundPoint) -> (i32, i32) {
        if let Some(f) = self.frontage.as_ref() {
            return f.cell(self.bearing, self.origin, p);
        }
        self.bearing.cell(self.origin, p)
    }
    pub(crate) fn occupied_cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let mut visited = [0u32; MAX_GRID as usize];
        self.projected_cells()
            .flat_map(|&(x, z)| {
                let (x, z) = (i32::from(x), i32::from(z));
                let (a, b, c, d) = self
                    .frontage
                    .as_ref()
                    .map_or((x, z, x + 1, z + 1), |f| f.span(x, z));
                (a..c).flat_map(move |i| (b..d).map(move |j| (i, j)))
            })
            .filter(move |&(x, z)| {
                if self.frontage.is_none() {
                    return true;
                }
                let Some(row) = visited.get_mut(z as usize) else {
                    return false;
                };
                if !(0..i32::from(MAX_GRID)).contains(&x) {
                    return false;
                }
                let bit = 1u32 << x;
                let new = *row & bit == 0;
                *row |= bit;
                new
            })
    }
}
