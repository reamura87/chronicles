//! A half-metre hip and valley roof over a rectilinear footprint. Advancing
//! all exposed edges together at equal speed gives the Chebyshev distance
//! from the eaves. Both wings use exactly the same ridge and valley samples.
use super::*;
use chronicles_build::MAX_GRID;

const N: usize = 2 * MAX_GRID as usize + 1;
type Heights = [[u8; N]; N];

fn field(f: &Frame) -> Heights {
    let mut h = [[0; N]; N];
    // Count incident half-tiles. A point shared by fewer than four is
    // on the outside, including the inside corners of a courtyard.
    for &(x, z) in f.cells.keys() {
        let (i, j) = (2 * x as usize, 2 * z as usize);
        for (dx, a) in [1, 2, 1].into_iter().enumerate() {
            for (dz, b) in [1, 2, 1].into_iter().enumerate() {
                h[i + dx][j + dz] += a * b;
            }
        }
    }
    for row in &mut h {
        for y in row {
            *y = if *y == 4 { N as u8 } else { 0 };
        }
    }
    for i in 1..N - 1 {
        for j in 1..N - 1 {
            let prev = h[i - 1][j - 1]
                .min(h[i - 1][j])
                .min(h[i - 1][j + 1])
                .min(h[i][j - 1]);
            h[i][j] = h[i][j].min(1 + prev);
        }
    }
    for i in (1..N - 1).rev() {
        for j in (1..N - 1).rev() {
            let next = h[i + 1][j - 1]
                .min(h[i + 1][j])
                .min(h[i + 1][j + 1])
                .min(h[i][j + 1]);
            h[i][j] = h[i][j].min(1 + next);
        }
    }
    h
}

pub(super) fn raise(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = if f.flat { [[0; N]; N] } else { field(f) };
    let rise = if f.flat { 0. } else { f.pitch.tan() };
    let base = f.plate + if f.flat { 0.22 } else { f.lift };
    let surface = if f.flat {
        Stone
    } else {
        match cover_of(site) {
            Cover::Straw => Thatch,
            Cover::Tiles | Cover::Roman => Clay,
            Cover::Slates => Stone,
            Cover::Shingles => Timber,
        }
    };
    let tint = hue(f.style.roof_color, 0.35) * 0.90;
    let point = |i: usize, j: usize| {
        Vec3::new(
            i as f32 * 0.5,
            base + f32::from(h[i][j]) * rise * 0.5,
            j as f32 * 0.5,
        )
    };
    for (n, &(x, z)) in f.cells.keys().enumerate() {
        if !k.due(order(0.77, 0.87, n, f.cells.len())) {
            continue;
        }
        let wood = site.wood(n as i32);
        let (x, z) = (i32::from(x), i32::from(z));
        let (a, b) = (2 * x as usize, 2 * z as usize);
        for i in a..a + 2 {
            for j in b..b + 2 {
                let mut p = [
                    point(i, j),
                    point(i, j + 1),
                    point(i + 1, j + 1),
                    point(i + 1, j),
                ];
                // Split non-planar patches along the crease through the
                // exceptional corner, including re-entrant valleys.
                let fold = p[0].y + p[2].y != p[1].y + p[3].y;
                if !fold {
                    k.quad(p, p.map(|v| v.xz()), surface, tint);
                } else {
                    if (p[1].y - p[3].y).abs() > (p[0].y - p[2].y).abs() {
                        p.rotate_left(1);
                    }
                    for face in [[p[0], p[1], p[2]], [p[0], p[2], p[3]]] {
                        let normal = (face[1] - face[0]).cross(face[2] - face[0]);
                        k.fan(&face.map(|v| (v, normal, v.xz(), tint)), surface);
                    }
                    if k.fine && !k.bare && p[0].y + p[2].y > p[1].y + p[3].y {
                        k.beam(p[0], p[2], 0.10, 0.08, Vec3::Y, surface, tint * 1.05);
                    }
                }
                if k.fine && !k.bare && h[i][j] > 0 {
                    let y = h[i][j];
                    for (di, dj) in [(1, 0), (0, 1)] {
                        if h[i + di][j + dj] == y && h[i - dj][j - di] < y && h[i + dj][j + di] < y
                        {
                            k.beam(
                                point(i, j),
                                point(i + di, j + dj),
                                0.13,
                                0.10,
                                Vec3::Y,
                                surface,
                                tint,
                            );
                        }
                    }
                }
            }
        }
        // Offset each free edge, extending convex corners and shortening
        // the inner ones, so neighbouring soffits meet at a mitre.
        let center = Vec3::new(x as f32 + 0.5, base, z as f32 + 0.5);
        for out in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let occupied = |v: Vec3| site.cell(x + v.x as i32, z + v.z as i32).is_some();
            if occupied(out) {
                continue;
            }
            let along = Vec3::Y.cross(out);
            let edge = center + out * 0.5;
            let over = f.over.min(0.48);
            let [left, right] = [-along, along].map(|dir| {
                let m = if !occupied(dir) {
                    1.
                } else if occupied(dir + out) {
                    -1.
                } else {
                    0.
                };
                edge + dir * (0.5 + over * m) + (out - Vec3::Y * rise) * over
            });
            let (a, b) = (edge - along * 0.5, edge + along * 0.5);
            let q = [a, left, right, b];
            k.quad(q, q.map(|v| v.xz()), surface, tint);
            let depth = Vec3::Y * 0.10;
            let fascia = [left, left - depth, right - depth, right];
            k.quad(
                fascia,
                fascia.map(|v| Vec2::new(v.dot(along), v.y)),
                Timber,
                wood,
            );
            if !k.bare {
                let soffit = [b - depth, right - depth, left - depth, a - depth];
                k.quad(soffit, soffit.map(|v| v.xz()), Timber, wood * 0.7);
            }
            k.beam(
                a.with_y((base + f.plate) * 0.5),
                b.with_y((base + f.plate) * 0.5),
                2. * f.half,
                base - f.plate,
                Vec3::Y,
                Timber,
                wood,
            );
        }
    }
}
