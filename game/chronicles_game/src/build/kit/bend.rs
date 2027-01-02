//! Split long beams and roof faces exactly at the changes of slope. Keep
//! indices of all untouched triangles, including small architectural details.
use super::*;
use chronicles_build::{Blueprint, MAX_GRID};

impl Kit {
    fn between(&mut self, a: u32, b: u32, axis: usize, cut: f32) -> u32 {
        let (a, b) = (a as usize, b as usize);
        let t = (cut - self.pos[a][axis]) / (self.pos[b][axis] - self.pos[a][axis]);
        let mut p = Vec3::from(self.pos[a]).lerp(self.pos[b].into(), t);
        p[axis] = cut;
        let i = self.pos.len() as u32;
        self.pos.push(p.into());
        self.nor
            .push(Vec3::from(self.nor[a]).lerp(self.nor[b].into(), t).into());
        self.uv
            .push(Vec2::from(self.uv[a]).lerp(self.uv[b].into(), t).into());
        self.skin.push(self.skin[a]);
        self.col
            .push(Vec4::from(self.col[a]).lerp(self.col[b].into(), t).into());
        i
    }

    pub(in crate::build) fn fit(&mut self, bp: &Blueprint) {
        let Some(f) = bp.frontage.as_deref() else {
            return;
        };
        let (u, v) = if f.along_z() { (0, 2) } else { (2, 0) };
        let mut cuts = [false; MAX_GRID as usize + 1];
        for (i, cut) in cuts.iter_mut().enumerate() {
            *cut = f.bends_at(i as i32);
        }
        for i in (0..self.idx.len()).step_by(3) {
            let mut poly = [0u32; 6];
            poly[..3].copy_from_slice(&self.idx[i..i + 3]);
            let [a, b, c] = [0, 1, 2].map(|k| self.pos[poly[k] as usize][v]);
            let start = (a.min(b).min(c).floor() as i32 + 1).max(0) as usize;
            let end = (a.max(b).max(c).ceil() as usize).min(cuts.len());
            let mut n = 3;
            let mut split = false;
            for (line, &bend) in cuts.iter().enumerate().take(end).skip(start) {
                if !bend {
                    continue;
                }
                let cut = line as f32;
                let (mut below, mut above) = ([0u32; 6], [0u32; 6]);
                let (mut l, mut r) = (0, 0);
                let mut prev = poly[n - 1];
                for &next in &poly[..n] {
                    let a = self.pos[prev as usize][v] - cut;
                    let b = self.pos[next as usize][v] - cut;
                    if a * b < 0. {
                        let cross = self.between(prev, next, v, cut);
                        below[l] = cross;
                        l += 1;
                        above[r] = cross;
                        r += 1;
                    }
                    if b <= 0. {
                        below[l] = next;
                        l += 1;
                    }
                    if b >= 0. {
                        above[r] = next;
                        r += 1;
                    }
                    prev = next;
                }
                if l < 3 || r < 3 {
                    continue;
                }
                for j in 2..l {
                    let face = [below[0], below[j - 1], below[j]];
                    if split {
                        self.idx.extend(face);
                    } else {
                        self.idx[i..i + 3].copy_from_slice(&face);
                        split = true;
                    }
                }
                poly = above;
                n = r;
            }
            if split {
                for j in 2..n {
                    self.idx.extend([poly[0], poly[j - 1], poly[j]]);
                }
            }
        }
        // For a stripe (u,v) -> (a(v)+s(v)*u,v), inverse-transpose
        // lighting needs only scale and shear. No matrix inversion per vertex.
        for (p, n) in self.pos.iter_mut().zip(&mut self.nor) {
            let (at, scale, shear) = f.section(p[u], p[v]);
            p[u] = at;
            n[u] /= scale;
            n[v] -= n[u] * shear;
            *n = Vec3::from(*n).normalize_or(Vec3::Y).into();
        }
    }
}
