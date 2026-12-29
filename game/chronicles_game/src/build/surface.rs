//! What buildings are made of. Every surface is one layer of two texture
//! arrays that are worked out once, on worker threads: colour with cavities,
//! and relief with roughness and height. All buildings therefore share one
//! material, and one part of a house is one draw whatever it is made of.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::{
        AsBindGroup, Extent3d, ShaderRef, TextureDimension, TextureFormat, TextureViewDescriptor,
        TextureViewDimension,
    },
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use ground_art::field;
use terrain::smooth;

pub(super) const SIZE: usize = 512;
const MIPS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    /// Hewn wood; the grain runs with `u`.
    Timber,
    /// Round wood with some of its bark left.
    Pole,
    /// Clay and straw, smeared on by hand.
    Daub,
    /// Lime plaster.
    Plaster,
    /// Straw or reed; the stalks run with `u`.
    Thatch,
    Hide,
    /// Stones as they were found, in mortar.
    Rubble,
    /// Dressed blocks in courses.
    Ashlar,
    Marble,
    /// Fired clay.
    Clay,
    Brick,
    /// Trodden earth.
    Earth,
    Flags,
    Mosaic,
    Cloth,
    /// Rods woven round stakes.
    Wattle,
    Metal,
    /// Small panes in lead.
    Glass,
    /// One stone, all over.
    Stone,
}
use Surface::*;

impl Surface {
    pub const ALL: [Self; 19] = [
        Timber, Pole, Daub, Plaster, Thatch, Hide, Rubble, Ashlar, Marble, Clay, Brick, Earth,
        Flags, Mosaic, Cloth, Wattle, Metal, Glass, Stone,
    ];
    /// Metres one picture covers.
    pub fn span(self) -> f32 {
        match self {
            Timber => 1.3,
            Pole => 0.9,
            Daub | Plaster => 2.2,
            Thatch => 1.1,
            Hide => 1.7,
            Rubble | Ashlar => 1.8,
            Marble => 1.6,
            Clay => 0.9,
            Brick => 1.0,
            Earth | Flags => 2.0,
            Mosaic => 1.0,
            Cloth => 0.5,
            Wattle => 0.8,
            Metal => 0.5,
            Glass => 0.6,
            Stone => 0.8,
        }
    }
}

/// One point of a surface: colour, roughness, height in metres, cavity.
#[derive(Clone, Copy)]
struct Point {
    color: Vec3,
    rough: f32,
    high: f32,
    open: f32,
}

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0., 1.))
}

fn step(low: f32, high: f32, x: f32) -> f32 {
    smooth(((x - low) / (high - low)).clamp(0., 1.))
}

/// Stones without order: how far to the nearest joint, and which stone.
fn cells(x: f32, y: f32, n: i32, m: i32, salt: u64, loose: f32) -> (f32, f32) {
    let region = terrain::land();
    let p = Vec2::new(x * n as f32, y * m as f32);
    let (i, j) = (p.x.floor() as i32, p.y.floor() as i32);
    let (mut a, mut b, mut who) = (9_f32, 9_f32, 0.);
    for dj in -1..=1 {
        for di in -1..=1 {
            let (u, v) = (i + di, j + dj);
            let h = |s: u64| region.hash(u.rem_euclid(n), v.rem_euclid(m), salt + s);
            let q = Vec2::new(
                u as f32 + 0.5 + loose * (h(0) - 0.5),
                v as f32 + 0.5 + loose * (h(1) - 0.5),
            );
            let d = p.distance(q);
            if d < a {
                (a, b, who) = (d, a, h(2));
            } else if d < b {
                b = d;
            }
        }
    }
    (b - a, who)
}

/// Blocks in courses that break joint: how far to the joint, and which.
fn courses(x: f32, y: f32, across: i32, rows: i32, wide: f32, high: f32, salt: u64) -> (f32, f32) {
    let v = y * rows as f32;
    let row = v.floor() as i32;
    let u = x * across as f32 + if row % 2 == 0 { 0. } else { 0.5 };
    let col = (u.floor() as i32).rem_euclid(across);
    let (fu, fv) = (u - u.floor(), v - v.floor());
    let d = (fu.min(1. - fu) * wide).min(fv.min(1. - fv) * high);
    (d, terrain::land().hash(col, row.rem_euclid(rows), salt))
}

fn point(s: Surface, i: usize, j: usize) -> Point {
    let region = terrain::land();
    let x = i as f32 / SIZE as f32;
    let y = j as f32 / SIZE as f32;
    let f = |x: f32, y: f32, n: i32, m: i32, salt: u64| {
        field(region, x, y, n, m, 7000 + s as u64 * 40 + salt)
    };
    let dust = region.hash(i as i32, j as i32, 7990 + s as u64);
    let broad = f(x, y, 3, 3, 1);
    let mid = f(x, y, 11, 11, 2);
    let fine = f(x, y, 47, 47, 3);
    let salt = 8000 + s as u64 * 40;
    match s {
        Timber => {
            let bend = 0.016 * (f(x, y, 3, 4, 4) - 0.5);
            let v = y + bend;
            let year = f(x, v, 3, 36, 5);
            let fibre = f(x, v, 9, 150, 6);
            let hair = f(x, v, 22, 250, 7);
            // Knots push the grain apart.
            let (_, who) = cells(x, y, 3, 5, salt, 0.7);
            let knot = if who > 0.72 {
                let c = Vec2::new((x * 3.).fract() - 0.5, ((y * 5.).fract() - 0.5) * 0.75);
                step(0.17, 0.03, c.length())
            } else {
                0.
            };
            let split = step(0.80, 0.87, f(x, v, 2, 26, 8)) * step(0.35, 0.6, f(x, v, 5, 60, 9));
            // The adze leaves shallow scoops.
            let scoop = f(x + 0.01 * mid, y, 13, 5, 10);
            let light = 0.70 + 0.22 * year + 0.20 * fibre + 0.10 * hair + 0.06 * dust;
            let wood = mix3(
                Vec3::new(0.50, 0.35, 0.22),
                Vec3::new(0.60, 0.46, 0.31),
                broad,
            ) * light;
            let wood = mix3(wood, Vec3::new(0.23, 0.14, 0.08), knot * 0.85);
            Point {
                color: mix3(wood, Vec3::new(0.09, 0.055, 0.035), split),
                rough: 0.66 + 0.18 * fibre + 0.10 * split,
                high: 0.0016 * fibre + 0.0008 * hair + 0.0035 * scoop - 0.0060 * split
                    + 0.0015 * knot,
                open: (1. - 0.75 * split) * (0.82 + 0.18 * fibre),
            }
        }
        Pole => {
            let v = y + 0.03 * (mid - 0.5);
            let ridge = f(x, v, 7, 24, 4);
            let fibre = f(x, v, 18, 90, 5);
            let bare = step(0.52, 0.62, f(x, y, 4, 5, 6) + 0.1 * (fibre - 0.5));
            let bark = Vec3::new(0.34, 0.25, 0.17) * (0.55 + 0.55 * ridge + 0.25 * fibre);
            let wood = Vec3::new(0.58, 0.45, 0.30) * (0.72 + 0.32 * fibre + 0.06 * dust);
            Point {
                color: mix3(bark, wood, bare),
                rough: 0.90 - 0.14 * bare,
                high: (1. - bare) * (0.006 * ridge + 0.002) + 0.0012 * fibre,
                open: 0.62 + 0.38 * ridge.max(bare),
            }
        }
        Daub => {
            let smear = f(x + 0.03 * mid, y, 5, 13, 4);
            let (joint, _) = cells(x + 0.02 * mid, y + 0.02 * fine, 6, 6, salt, 0.95);
            let dry = step(0.42, 0.62, f(x, y, 4, 4, 5));
            let crack = step(0.030, 0.004, joint) * dry;
            // Chopped straw, lying every way.
            let straw = [(41, 9, 6), (9, 41, 7)]
                .into_iter()
                .map(|(n, m, k)| {
                    let line = f(x, y, n * 3, m * 3, k);
                    step(0.80, 0.90, line)
                })
                .fold(0., f32::max);
            let clay = mix3(
                Vec3::new(0.50, 0.38, 0.26),
                Vec3::new(0.62, 0.49, 0.35),
                0.5 * broad + 0.5 * smear,
            ) * (0.84 + 0.18 * fine + 0.08 * dust);
            let color = mix3(clay, Vec3::new(0.72, 0.60, 0.38), straw * 0.6);
            Point {
                color: color * (1. - 0.6 * crack),
                rough: 0.93 - 0.05 * straw,
                high: 0.011 * smear + 0.004 * mid + 0.0016 * fine + 0.0012 * straw - 0.0065 * crack,
                open: 1. - 0.6 * crack,
            }
        }
        Plaster => {
            let trowel = f(x + 0.05 * mid, y + 0.03 * broad, 6, 9, 4);
            let (joint, _) = cells(x + 0.05 * mid, y + 0.04 * fine, 4, 3, salt, 1.);
            let crack = step(0.010, 0.002, joint) * step(0.55, 0.75, f(x, y, 3, 4, 5));
            let bare = step(0.86, 0.93, 0.7 * f(x, y, 6, 6, 6) + 0.3 * fine);
            let stain = f(x, y, 9, 2, 7) * broad;
            let lime = Vec3::new(0.88, 0.85, 0.78) * (0.93 + 0.05 * trowel + 0.03 * dust)
                - Vec3::new(0.06, 0.08, 0.11) * stain;
            let under = Vec3::new(0.62, 0.53, 0.42) * (0.85 + 0.2 * fine);
            Point {
                color: mix3(lime, under, bare * 0.8) * (1. - 0.45 * crack),
                rough: 0.80 + 0.10 * trowel + 0.08 * bare,
                high: 0.0045 * trowel + 0.0008 * fine + 0.0004 * dust
                    - 0.0028 * bare
                    - 0.0025 * crack,
                open: 1. - 0.4 * crack - 0.08 * bare,
            }
        }
        Thatch => {
            let v = y + 0.012 * (f(x, y, 5, 7, 4) - 0.5);
            let stalk = f(x, v, 4, 120, 5);
            let thin = f(x, v, 7, 230, 6);
            let bunch = f(x, v, 2, 17, 7);
            let gap = step(0.36, 0.16, 0.65 * stalk + 0.35 * bunch);
            let node = step(0.88, 0.95, f(x, v, 26, 110, 8));
            let tint = mix3(
                Vec3::new(0.46, 0.36, 0.20),
                Vec3::new(0.72, 0.60, 0.36),
                0.55 * stalk + 0.30 * thin + 0.15 * broad,
            );
            Point {
                color: tint * (1. - 0.66 * gap) * (1. - 0.25 * node) * (0.92 + 0.12 * dust),
                rough: 0.84 + 0.12 * gap,
                high: 0.0060 * stalk + 0.0028 * thin + 0.0075 * bunch - 0.004 * gap,
                open: 1. - 0.66 * gap,
            }
        }
        Hide => {
            let wrinkle = 1. - (2. * f(x + 0.05 * mid, y + 0.04 * broad, 7, 11, 4) - 1.).abs();
            let crease = step(0.90, 0.99, wrinkle) * step(0.45, 0.75, f(x, y, 5, 5, 9)) * 0.45;
            let blotch = 0.6 * broad + 0.4 * f(x, y, 6, 6, 5);
            let pore = f(x, y, 130, 130, 6);
            let tan = mix3(
                Vec3::new(0.45, 0.31, 0.20),
                Vec3::new(0.70, 0.54, 0.37),
                step(0.25, 0.75, blotch),
            );
            let worn = step(0.62, 0.8, f(x, y, 5, 4, 7));
            Point {
                color: mix3(tan, Vec3::new(0.76, 0.64, 0.49), worn * 0.45)
                    * (0.86 + 0.12 * pore + 0.06 * dust)
                    * (1. - 0.28 * crease),
                rough: 0.70 + 0.12 * pore - 0.10 * worn,
                high: 0.0055 * mid + 0.0006 * pore - 0.0028 * crease,
                open: 1. - 0.35 * crease,
            }
        }
        Rubble | Flags => {
            let floor = s == Flags;
            let (n, m) = if floor { (4, 4) } else { (6, 8) };
            let (joint, who) = cells(
                x + 0.013 * (mid - 0.5),
                y + 0.013 * (fine - 0.5),
                n,
                m,
                salt,
                0.72,
            );
            let stone = step(0.035, if floor { 0.10 } else { 0.21 }, joint);
            let tone = mix3(
                Vec3::new(0.47, 0.45, 0.42),
                Vec3::new(0.62, 0.55, 0.45),
                who,
            );
            let chip = f(x, y, 21, 21, 4);
            let moss = step(0.66, 0.82, 0.6 * f(x, y, 7, 7, 5) + 0.4 * fine) * (1. - 0.5 * stone);
            let rock = tone * (0.70 + 0.20 * chip + 0.16 * fine + 0.10 * dust);
            let mortar = if floor {
                Vec3::new(0.30, 0.25, 0.19)
            } else {
                Vec3::new(0.62, 0.56, 0.47)
            } * (0.76 + 0.3 * fine);
            let color = mix3(mortar, rock, stone);
            Point {
                color: mix3(color, Vec3::new(0.30, 0.34, 0.17), moss * 0.35),
                rough: mix_(0.95, if floor { 0.62 } else { 0.84 }, stone) + 0.05 * chip,
                high: if floor { 0.010 } else { 0.026 } * stone
                    + 0.004 * chip * stone
                    + 0.0018 * fine
                    + 0.006 * who * stone,
                open: 0.52 + 0.48 * stone,
            }
        }
        Ashlar => {
            let (d, who) = courses(x, y, 3, 5, 0.60, 0.36, salt);
            let d = d + 0.002 * (fine - 0.5);
            let block = step(0.003, 0.014, d);
            // A drafted margin round a face that was pointed.
            let boss = step(0.022, 0.034, d);
            let pick = f(x, y, 88, 88, 4);
            let bed = f(x, y, 3, 31, 5);
            let tone = mix3(
                Vec3::new(0.70, 0.64, 0.53),
                Vec3::new(0.80, 0.75, 0.65),
                who,
            );
            Point {
                color: tone
                    * (0.82 + 0.10 * bed + 0.08 * fine + 0.05 * dust)
                    * (0.60 + 0.40 * block)
                    * (1. - 0.08 * broad),
                rough: 0.78 + 0.12 * pick,
                high: 0.008 * block + boss * (0.0022 + 0.0026 * pick) + 0.0014 * bed,
                open: 0.5 + 0.5 * block,
            }
        }
        Marble => {
            let warp = 0.16 * (broad - 0.5) + 0.06 * (mid - 0.5);
            let vein = |n, m, k, w: f32| {
                let r = (2. * f(x + warp, y + 0.8 * warp, n, m, k) - 1.).abs();
                step(w, 0., r)
            };
            let veins = (0.75 * vein(4, 3, 4, 0.05) + 0.4 * vein(9, 8, 5, 0.06)).min(1.);
            let cloud = f(x + warp, y, 5, 4, 6);
            let base = mix3(
                Vec3::new(0.80, 0.78, 0.74),
                Vec3::new(0.90, 0.89, 0.86),
                cloud,
            );
            Point {
                color: mix3(base, Vec3::new(0.50, 0.51, 0.54), veins * 0.62) * (0.98 + 0.02 * dust),
                rough: 0.24 + 0.10 * mid + 0.12 * veins,
                high: 0.0012 * mid - 0.0006 * veins,
                open: 1.,
            }
        }
        Clay => {
            let soot = step(0.55, 0.9, 0.6 * broad + 0.4 * mid);
            let lichen = step(0.70, 0.78, 0.65 * f(x, y, 15, 15, 4) + 0.35 * fine);
            let comb = f(x, y, 4, 70, 5);
            let base = mix3(
                Vec3::new(0.66, 0.34, 0.21),
                Vec3::new(0.76, 0.47, 0.31),
                mid,
            ) * (0.84 + 0.12 * fine + 0.08 * comb + 0.05 * dust);
            let base = mix3(base, Vec3::new(0.34, 0.22, 0.17), 0.45 * soot);
            Point {
                color: mix3(base, Vec3::new(0.62, 0.61, 0.46), lichen * 0.5),
                rough: 0.74 + 0.12 * fine + 0.10 * lichen,
                high: 0.0012 * comb + 0.0015 * fine + 0.0016 * lichen + 0.003 * mid,
                open: 1. - 0.12 * soot,
            }
        }
        Brick => {
            let (d, who) = courses(x, y, 4, 14, 0.25, 0.0715, salt);
            let d = d + 0.0024 * (fine - 0.5);
            let brick = step(0.0035, 0.0085, d);
            let pit = step(0.72, 0.86, f(x, y, 74, 74, 4));
            let tone = mix3(
                Vec3::new(0.46, 0.22, 0.15),
                Vec3::new(0.66, 0.35, 0.23),
                who,
            ) * (0.80 + 0.18 * mid + 0.12 * fine);
            let mortar = Vec3::new(0.66, 0.62, 0.55) * (0.78 + 0.24 * fine);
            Point {
                color: mix3(mortar, tone * (1. - 0.3 * pit), brick),
                rough: 0.88 - 0.08 * brick,
                high: brick * (0.0065 + 0.002 * who - 0.0022 * pit) + 0.0012 * fine,
                open: 0.55 + 0.45 * brick,
            }
        }
        Earth => {
            let tread = f(x + 0.02 * mid, y, 7, 7, 4);
            let (joint, _) = cells(x + 0.03 * mid, y + 0.03 * fine, 5, 5, salt, 1.);
            let crack = step(0.022, 0.004, joint) * step(0.5, 0.7, broad);
            let grit = step(0.88, 0.95, f(x, y, 90, 90, 5));
            let ash = step(0.55, 0.85, f(x, y, 4, 4, 6));
            let color = mix3(
                Vec3::new(0.40, 0.30, 0.21),
                Vec3::new(0.52, 0.41, 0.30),
                tread,
            ) * (0.84 + 0.16 * fine + 0.08 * dust);
            let color = mix3(color, Vec3::new(0.42, 0.38, 0.34), 0.30 * ash);
            Point {
                color: mix3(color, Vec3::new(0.60, 0.55, 0.47), 0.6 * grit) * (1. - 0.4 * crack),
                rough: 0.94 - 0.08 * tread,
                high: 0.007 * tread + 0.0022 * grit + 0.0012 * fine - 0.0035 * crack,
                open: 1. - 0.45 * crack,
            }
        }
        Mosaic => {
            const N: usize = 64;
            let (u, v) = (x * N as f32, y * N as f32);
            let (cu, cv) = (u.floor(), v.floor());
            let edge = (u - cu).min(1. - u + cu).min((v - cv).min(1. - v + cv));
            let id = region.hash(cu as i32, cv as i32, salt);
            let set = step(0.03, 0.14 + 0.05 * id, edge);
            // Linked squares round a star, one to the metre.
            let p = Vec2::new((cu + 0.5) / N as f32 - 0.5, (cv + 0.5) / N as f32 - 0.5);
            let (a, b) = (p.abs().max_element(), p.x.abs() + p.y.abs());
            let ring = |d: f32, at: f32, w: f32| (d - at).abs() < w;
            let dark = ring(a, 0.475, 0.022)
                || ring(b, 0.40, 0.017)
                || ring(a, 0.265, 0.013)
                || (b < 0.13 && a > 0.045);
            let red = ring(a, 0.425, 0.012) || (b > 0.415 && a < 0.40 && b < 0.56);
            let gold = a < 0.045 || (ring(b, 0.20, 0.018) && a < 0.25);
            let base = if dark {
                Vec3::new(0.17, 0.17, 0.19)
            } else if red {
                Vec3::new(0.56, 0.25, 0.17)
            } else if gold {
                Vec3::new(0.72, 0.54, 0.26)
            } else {
                Vec3::new(0.84, 0.80, 0.71)
            };
            let base = base * (0.80 + 0.26 * id);
            let grout = Vec3::new(0.50, 0.46, 0.39);
            Point {
                color: mix3(grout, base, set) * (0.95 + 0.07 * mid),
                rough: mix_(0.9, 0.30 + 0.16 * id, set),
                high: set * (0.0011 + 0.0006 * id),
                open: 0.66 + 0.34 * set,
            }
        }
        Cloth => {
            let n = 64.;
            let (u, v) = (x * n, y * n);
            let over = (u.floor() as i32 + v.floor() as i32) % 2 == 0;
            let bow = |t: f32| (std::f32::consts::PI * t.fract()).sin().max(0.);
            let thread = if over {
                bow(v) * (0.6 + 0.4 * bow(u))
            } else {
                bow(u) * (0.6 + 0.4 * bow(v))
            };
            let band = (y * 8.).fract();
            let stripe = if (0.10..0.18).contains(&band) || (0.26..0.30).contains(&band) {
                0.55
            } else {
                1.
            };
            Point {
                color: Vec3::splat(0.86 * stripe) * (0.62 + 0.36 * thread + 0.08 * mid),
                rough: 0.93,
                high: 0.0011 * thread + 0.0030 * mid,
                open: 0.6 + 0.4 * thread,
            }
        }
        Wattle => {
            let (rows, stakes) = (18., 4.);
            let row = (y * rows).floor();
            let phase = if row as i32 % 2 == 0 { 0. } else { 0.5 };
            let v = (y * rows).fract() - 0.5;
            let wave = (std::f32::consts::TAU * (x * stakes * 0.5 + phase)).cos();
            let r = (1. - (v * 2.15).powi(2)).max(0.).sqrt();
            let rod = step(0.02, 0.35, r);
            let grain = f(x, y, 9, 180, 4);
            let tone = region.hash(row as i32, 3, salt);
            Point {
                color: mix3(
                    Vec3::new(0.10, 0.075, 0.05),
                    mix3(
                        Vec3::new(0.40, 0.29, 0.18),
                        Vec3::new(0.58, 0.45, 0.28),
                        tone,
                    ) * (0.72 + 0.4 * grain)
                        * (0.78 + 0.22 * wave),
                    rod,
                ),
                rough: 0.86,
                high: 0.018 * r + 0.009 * wave * rod,
                open: 0.25 + 0.75 * rod,
            }
        }
        Metal => {
            let (d, who) = cells(x, y, 9, 9, salt, 0.9);
            let dent = step(0., 0.5, d);
            let rust = step(0.55, 0.75, 0.6 * mid + 0.4 * fine);
            Point {
                color: mix3(
                    Vec3::splat(0.50 + 0.12 * who),
                    Vec3::new(0.38, 0.22, 0.13),
                    rust * 0.55,
                ),
                rough: 0.38 + 0.12 * who + 0.34 * rust,
                high: 0.0016 * dent + 0.0004 * fine,
                open: 1.,
            }
        }
        Glass => {
            let (a, b) = ((x * 4. + y * 4.).fract(), (x * 4. - y * 4. + 4.).fract());
            let d = a.min(1. - a).min(b.min(1. - b));
            let lead = step(0.075, 0.045, d);
            let who = region.hash(
                (x * 4. + y * 4.).floor() as i32 % 4,
                ((x * 4. - y * 4. + 4.).floor() as i32).rem_euclid(4),
                salt,
            );
            let pane = mix3(
                Vec3::new(0.24, 0.33, 0.30),
                Vec3::new(0.40, 0.46, 0.38),
                who,
            );
            Point {
                color: mix3(pane, Vec3::splat(0.20), lead),
                rough: mix_(0.08 + 0.05 * who, 0.55, lead),
                high: 0.0045 * lead + 0.0010 * mid + 0.0014 * who,
                open: 1.,
            }
        }
        Stone => {
            let chip = f(x, y, 17, 17, 4);
            let speck = step(0.80, 0.9, f(x, y, 120, 120, 5));
            let lichen = step(0.68, 0.80, 0.6 * f(x, y, 8, 8, 6) + 0.4 * fine);
            let rock = mix3(
                Vec3::new(0.46, 0.44, 0.41),
                Vec3::new(0.60, 0.56, 0.49),
                0.5 * broad + 0.5 * chip,
            ) * (0.80 + 0.18 * fine + 0.08 * dust);
            let rock = mix3(rock, Vec3::splat(0.27), 0.5 * speck);
            Point {
                color: mix3(rock, Vec3::new(0.60, 0.62, 0.47), 0.45 * lichen),
                rough: 0.86 + 0.08 * chip,
                high: 0.011 * mid + 0.005 * chip + 0.0018 * fine,
                open: 0.82 + 0.18 * chip,
            }
        }
    }
}

fn mix_(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The two pictures of a surface with all their smaller copies.
fn paint(s: Surface, size: usize) -> [Vec<u8>; 2] {
    let n = size;
    let jump = SIZE / n;
    let points: Vec<Point> = (0..n * n)
        .map(|k| point(s, k % n * jump, k / n * jump))
        .collect();
    let texel = s.span() / n as f32;
    let byte = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u8;
    let mut skin = Vec::with_capacity(n * n * 6);
    let mut relief = Vec::with_capacity(n * n * 6);
    for j in 0..n {
        for i in 0..n {
            let at = |u: usize, v: usize| points[v % n * n + u % n];
            let p = at(i, j);
            skin.extend([p.color.x, p.color.y, p.color.z, p.open].map(byte));
            let dx = (at(i + n - 1, j).high - at(i + 1, j).high) / (2. * texel);
            let dy = (at(i, j + n - 1).high - at(i, j + 1).high) / (2. * texel);
            let normal = Vec3::new(dx, dy, 1.).normalize();
            relief.extend(
                [
                    normal.x * 0.5 + 0.5,
                    normal.y * 0.5 + 0.5,
                    p.rough,
                    0.5 + 12. * p.high,
                ]
                .map(byte),
            );
        }
    }
    [skin, relief].map(|mut data| {
        let (mut from, mut w) = (0, n);
        for _ in 1..MIPS.min(n.ilog2() as usize) {
            for y in (0..w).step_by(2) {
                for x in (0..w).step_by(2) {
                    for k in 0..4 {
                        let at = from + (y * w + x) * 4 + k;
                        let sum: u16 = [0, 4, w * 4, w * 4 + 4]
                            .into_iter()
                            .map(|d| u16::from(data[at + d]))
                            .sum();
                        data.push(((sum + 2) / 4) as u8);
                    }
                }
            }
            from += w * w * 4;
            w /= 2;
        }
        data
    })
}

fn image(layers: Vec<u8>, size: usize, format: TextureFormat) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: Surface::ALL.len() as u32,
        },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = MIPS.min(size.ilog2() as usize) as u32;
    image.data = Some(layers);
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

fn pictures(size: usize) -> [Image; 2] {
    // One plain thread to a layer: the frame's own workers stay free.
    let hands = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 6));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, [Vec<u8>; 2])> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&s) = Surface::ALL.get(k) else {
                    return mine;
                };
                mine.push((k, paint(s, size)));
            }
        };
        let all: Vec<_> = (0..hands).map(|_| scope.spawn(work)).collect();
        all.into_iter()
            .flat_map(|t| t.join().expect("painter"))
            .collect()
    });
    done.sort_unstable_by_key(|d| d.0);
    let mut out = [Vec::new(), Vec::new()];
    for (_, [skin, relief]) in done {
        out[0].extend(skin);
        out[1].extend(relief);
    }
    let [skin, relief] = out;
    [
        image(skin, size, TextureFormat::Rgba8UnormSrgb),
        image(relief, size, TextureFormat::Rgba8Unorm),
    ]
}

pub(super) type Masonry = ExtendedMaterial<StandardMaterial, Skin>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(super) struct Skin {
    #[uniform(100)]
    pub weather: Vec4,
    #[uniform(101)]
    pub plan: Vec4,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub skins: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    #[sampler(105)]
    pub reliefs: Handle<Image>,
}

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("3b0f3a0e-52f4-4b52-9a38-9a7fe4a2c7d1");

impl MaterialExtension for Skin {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// The same surfaces as a drawing. It is a kind of its own because it must
/// stay out of the depth pass: it is looked through.
pub(super) type Drawing = ExtendedMaterial<StandardMaterial, Draft>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(super) struct Draft {
    #[uniform(100)]
    pub weather: Vec4,
    /// 1 for what is only drawn; how much of it is seen; 1 where it cannot be.
    #[uniform(101)]
    pub plan: Vec4,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub skins: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    #[sampler(105)]
    pub reliefs: Handle<Image>,
}

impl MaterialExtension for Draft {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Shared by every building there is.
#[derive(Resource)]
pub(super) struct Materials {
    pub solid: Handle<Masonry>,
    /// The house in the planner, and where it cannot stand.
    pub plan: Handle<Drawing>,
    pub refused: Handle<Drawing>,
    /// What is still to be built of a house that was staked out.
    pub wanted: Handle<Drawing>,
}

#[derive(Resource)]
pub(super) struct Painting(Task<[Image; 2]>);

pub(super) fn setup(
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Masonry>>,
    mut drawings: ResMut<Assets<Drawing>>,
) {
    shaders.insert(
        SHADER.id(),
        Shader::from_wgsl(SOURCE, "chronicles_masonry.wgsl"),
    );
    // A small picture stands in until the whole one is painted.
    let [skins, reliefs] = pictures(16).map(|i| images.add(i));
    let base = StandardMaterial {
        perceptual_roughness: 0.9,
        double_sided: true,
        cull_mode: None,
        ..default()
    };
    let solid = materials.add(Masonry {
        base: base.clone(),
        extension: Skin {
            weather: Vec4::ZERO,
            plan: Vec4::ZERO,
            skins: skins.clone(),
            reliefs: reliefs.clone(),
        },
    });
    let mut make = |plan: Vec4| {
        drawings.add(Drawing {
            base: base.clone(),
            extension: Draft {
                weather: Vec4::ZERO,
                plan,
                skins: skins.clone(),
                reliefs: reliefs.clone(),
            },
        })
    };
    commands.insert_resource(Materials {
        solid,
        plan: make(Vec4::new(1., 0.86, 0., 0.)),
        refused: make(Vec4::new(1., 0.86, 1., 0.)),
        wanted: make(Vec4::new(1., 0.19, 0., 0.)),
    });
    commands.insert_resource(Painting(
        AsyncComputeTaskPool::get().spawn(async { pictures(SIZE) }),
    ));
}

/// Hang the finished pictures, and keep up with the weather.
pub(super) fn keep(
    mut commands: Commands,
    painting: Option<ResMut<Painting>>,
    mine: Option<Res<Materials>>,
    weather: Option<Res<weather::Weather>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Masonry>>,
    mut drawings: ResMut<Assets<Drawing>>,
) {
    let Some(mine) = mine else { return };
    if let Some(mut painting) = painting
        && let Some(done) = block_on(poll_once(&mut painting.0))
    {
        let [skins, reliefs] = done.map(|i| images.add(i));
        if let Some(m) = materials.get_mut(&mine.solid) {
            m.extension.skins = skins.clone();
            m.extension.reliefs = reliefs.clone();
        }
        for m in [&mine.plan, &mine.refused, &mine.wanted] {
            if let Some(m) = drawings.get_mut(m) {
                m.extension.skins = skins.clone();
                m.extension.reliefs = reliefs.clone();
            }
        }
        commands.remove_resource::<Painting>();
    }
    let Some(weather) = weather else { return };
    let now = weather.surface_conditions();
    if materials
        .get(&mine.solid)
        .is_some_and(|m| m.extension.weather != now)
        && let Some(m) = materials.get_mut(&mine.solid)
    {
        m.extension.weather = now;
    }
}

const SOURCE: &str = r#"
#import bevy_pbr::{
    forward_io::{VertexOutput,FragmentOutput},
    mesh_view_bindings::{lights,view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing},
}
@group(2) @binding(100) var<uniform> weather:vec4<f32>;
@group(2) @binding(101) var<uniform> plan:vec4<f32>;
@group(2) @binding(102) var skins:texture_2d_array<f32>;
@group(2) @binding(103) var skins_sampler:sampler;
@group(2) @binding(104) var reliefs:texture_2d_array<f32>;
@group(2) @binding(105) var reliefs_sampler:sampler;

fn grain(p:vec2<f32>)->f32 {
    let u=fract(vec3<f32>(p.xyx)*vec3<f32>(0.1031,0.1157,0.0922));
    let v=u+dot(u,u.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
fn cloudy(q:vec2<f32>)->f32 {
    let p=floor(q);
    let f=smoothstep(vec2<f32>(0.),vec2<f32>(1.),fract(q));
    return mix(mix(grain(p),grain(p+vec2<f32>(1.,0.)),f.x),
        mix(grain(p+vec2<f32>(0.,1.)),grain(p+1.),f.x),f.y);
}
@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var out:FragmentOutput;
    let layer=i32(round(in.uv_b.x));
    let skin=textureSample(skins,skins_sampler,in.uv,layer);
    let relief=textureSample(reliefs,reliefs_sampler,in.uv,layer);
    let p=in.world_position.xyz;
    let dpx=dpdx(p);
    let dpy=dpdy(p);
    let dux=dpdx(in.uv);
    let duy=dpdy(in.uv);
    if plan.x>0.5 {
        // A drawing: seen through like a screen, its faces told apart by tone.
        let c=vec2<u32>(in.position.xy)%4u;
        var order=array<f32,16>(0.,8.,2.,10.,12.,4.,14.,6.,3.,11.,1.,9.,15.,7.,13.,5.);
        // What is staked out does not hang before the eyes of who walks in it.
        let clear=select(smoothstep(2.5,8.,distance(in.world_position.xyz,view.world_position)),1.,plan.y>0.5);
        if (order[c.y*4u+c.x]+0.5)/16.>plan.y*clear {discard;}
        let n=normalize(in.world_normal);
        let tone=0.42+0.30*abs(n.y)+0.17*abs(n.x);
        let line=1.-smoothstep(0.25,0.95,skin.a);
        let paper=mix(vec3<f32>(0.035,0.13,0.30),vec3<f32>(0.24,0.52,0.86),tone);
        var ink=mix(paper,vec3<f32>(0.80,0.93,1.),0.75*line+0.24*dot(skin.rgb,vec3<f32>(0.33)));
        if plan.z>0.5 {ink=ink.brg*vec3<f32>(1.15,0.62,0.55);}
        out.color=vec4<f32>(ink,1.);
        return out;
    }
    var pbr=pbr_input_from_standard_material(in,front);
    let sky=in.color.a;
    var color=skin.rgb*in.color.rgb;
    // The relief follows the picture; no tangents are stored.
    let n=pbr.N;
    let px=cross(dpy,n);
    let py=cross(n,dpx);
    let t=px*dux.x+py*duy.x;
    let b=px*dux.y+py*duy.y;
    let size=max(dot(t,t),dot(b,b));
    let xy=relief.xy*2.-1.;
    if size>0. {
        let k=inverseSqrt(size);
        let z=sqrt(max(1.-dot(xy,xy),0.04));
        pbr.N=normalize(t*k*xy.x+b*k*xy.y+n*z);
    }
    var rough=relief.z;
    // Nothing that large is the same all over.
    let stain=cloudy(vec2<f32>(p.x+p.z,p.y*0.6)*0.9)*0.6+cloudy(vec2<f32>(p.x-p.z,p.y)*3.1)*0.4;
    color*=0.90+0.20*stain;
    if weather.x+weather.y>0.001 && sky>0.8 {
        let flat=smoothstep(0.30,0.92,n.y);
        let mask=0.6*cloudy(p.xz*1.7+p.y)+0.4*cloudy(p.xz*7.3-p.y);
        let snow=smoothstep(0.26,0.62,weather.y*flat*0.9+mask*0.45-0.22);
        let wet=weather.x*(0.34+0.66*flat)*(1.-snow);
        color*=1.-wet*(0.22+0.20*mask);
        rough=mix(rough,0.24,0.55*wet*(0.5+0.5*mask));
        color=mix(color,vec3<f32>(0.70,0.81,0.93)*(0.75+0.27*mask),snow);
        rough=mix(rough,0.75,snow);
    }
    // Relief finer than a pixel shows as a duller surface instead.
    let far=length(fwidth(in.uv))*128.;
    rough=mix(rough,max(rough,0.62),smoothstep(0.7,4.,far)*0.7);
    pbr.material.base_color=vec4<f32>(color,1.);
    pbr.material.perceptual_roughness=clamp(rough,0.06,1.);
    if layer==16 {pbr.material.metallic=clamp(1.35-1.5*relief.z,0.,0.9);}
    let shut=skin.a*sky;
    pbr.diffuse_occlusion=vec3<f32>(shut);
    pbr.specular_occlusion=shut;
    var lit=apply_pbr_lighting(pbr);
    if lights.n_directional_lights>0u {
        let key=lights.directional_lights[0];
        // The ground outside throws light under eaves and through doors.
        let ground=(0.5-0.5*pbr.N.y)*(0.35+0.65*sky);
        lit=vec4<f32>(lit.rgb+color*vec3<f32>(0.052,0.055,0.040)*ground*skin.a*key.color.rgb*view.exposure,lit.a);
        // In a room the day goes from wall to wall, most of it off the floor.
        let within=1.-smoothstep(0.58,0.80,sky);
        let round=0.75-0.18*pbr.N.y+0.12*abs(pbr.N.x);
        lit=vec4<f32>(lit.rgb+color*vec3<f32>(0.088,0.080,0.066)*within*round*skin.a*key.color.rgb*view.exposure,lit.a);
    }
    lit=vec4<f32>(lit.rgb+color*in.uv_b.y,1.);
    out.color=main_pass_post_lighting_processing(pbr,lit);
    return out;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_has_its_own_colour_relief_and_roughness() {
        let mut seen: Vec<[f32; 3]> = Vec::new();
        for s in Surface::ALL {
            let [skin, relief] = paint(s, 128);
            assert_eq!(skin.len(), relief.len());
            let of = |data: &[u8], k: usize| {
                let v: Vec<f32> = data[..128 * 128 * 4]
                    .chunks_exact(4)
                    .map(|p| f32::from(p[k]) / 255.)
                    .collect();
                let mean = v.iter().sum::<f32>() / v.len() as f32;
                let off = v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32;
                (mean, off.sqrt())
            };
            let (red, spread) = of(&skin, 0);
            let (rough, _) = of(&relief, 2);
            assert!(spread > 0.01, "{s:?} is one flat colour");
            assert!(of(&relief, 0).1 > 0.002, "{s:?} has no relief");
            assert!((0.05..0.99).contains(&rough), "{s:?} roughness {rough}");
            let now = [red, of(&skin, 2).0, rough];
            assert!(
                seen.iter()
                    .all(|old| (0..3).any(|k| (old[k] - now[k]).abs() > 0.008)),
                "{s:?} looks like another one"
            );
            seen.push(now);
        }
    }

    #[test]
    fn the_layers_and_their_smaller_copies_fill_the_picture() {
        let [skin, _] = pictures(16);
        let copies: usize = (0..4).map(|k| (16 >> k) * (16 >> k) * 4).sum();
        assert_eq!(skin.data.unwrap().len(), copies * Surface::ALL.len());
        assert_eq!(Surface::ALL[Metal as usize], Metal);
        assert!(
            Surface::ALL
                .iter()
                .enumerate()
                .all(|(k, &s)| k == s as usize)
        );
    }
}
