//! Where hands go on a person's own body, and how thick that body is.
//!
//! Read off the finished skin at rest, so that a hand meets this person's
//! mouth, cheek or waist and not somebody else's.
use crate::{
    bone::{self, CHEST, HEAD, LOIN, PELVIS, RIBS},
    math::{lerp, smooth},
    pose::Joints,
    rig::Skeleton,
};
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// A place on the skin and the way it faces, at rest, and the bone it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub bone: usize,
    pub at: Vec3,
    pub out: Vec3,
}

/// What there is of somebody's hair for the hands to take, at rest and on
/// the head. Whoever draws the hair knows it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Locks {
    /// Where it is held together when it is tied, for the hand of each side:
    /// the same place twice unless there are two tails.
    pub tie: Option<[Vec3; 2]>,
    /// A strand beside the face or before the shoulder, where a finger goes
    /// behind it.
    pub strand: [Option<Vec3>; 2],
}

/// Heights the trunk is measured at: the first, the step, how many.
const LOW: f32 = 0.78;
const RISE: f32 = 0.04;
const SLICES: usize = 17;

/// Skin of a trunk and a face, asked for by position in the rest pose.
pub trait Skin {
    /// The front of the body at `(x, y)`: the largest `z`.
    fn front(&self, x: f32, y: f32) -> Option<f32>;
    /// Its back: the least `z`.
    fn back(&self, x: f32, y: f32) -> Option<f32>;
    /// Its left side at height `y`, arms left out: the largest `x`.
    fn side(&self, y: f32, z: f32) -> Option<f32>;
}

/// A skin of triangles, sorted into cells: a look at one place only has to
/// try the few that lie there.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    corners: Vec<[Vec3; 3]>,
    /// The triangles over each cell, seen from the front and from the side.
    cells: [HashMap<[i32; 2], Vec<u32>>; 2],
}

/// Metres across one cell.
const CELL: f32 = 0.03;

impl Sheet {
    pub fn new(triangles: impl Iterator<Item = [Vec3; 3]>) -> Self {
        let mut s = Self::default();
        for t in triangles {
            let id = s.corners.len() as u32;
            s.corners.push(t);
            for (k, cells) in s.cells.iter_mut().enumerate() {
                let p = t.map(|v| Self::seen(k, v).0);
                let low = p[0].min(p[1]).min(p[2]) / CELL;
                let high = p[0].max(p[1]).max(p[2]) / CELL;
                for i in low.x.floor() as i32..=high.x.floor() as i32 {
                    for j in low.y.floor() as i32..=high.y.floor() as i32 {
                        cells.entry([i, j]).or_default().push(id);
                    }
                }
            }
        }
        s
    }

    /// A point as seen from the front or the side, and how near it is.
    fn seen(way: usize, v: Vec3) -> (Vec2, f32) {
        if way == 0 {
            (Vec2::new(v.x, v.y), v.z)
        } else {
            (Vec2::new(v.y, v.z), v.x)
        }
    }

    /// Everything that lies at `p`, the nearest and the farthest of it.
    fn at(&self, way: usize, p: Vec2) -> Option<[f32; 2]> {
        let cell = p / CELL;
        let there = self.cells[way].get(&[cell.x.floor() as i32, cell.y.floor() as i32])?;
        let mut span: Option<[f32; 2]> = None;
        for &id in there {
            let [a, b, c] = self.corners[id as usize].map(|v| Self::seen(way, v));
            let (u, v, w) = (b.0 - a.0, c.0 - a.0, p - a.0);
            let area = u.perp_dot(v);
            if area.abs() < 1e-12 {
                continue;
            }
            let (s, t) = (w.perp_dot(v) / area, u.perp_dot(w) / area);
            if s < 0. || t < 0. || s + t > 1. {
                continue;
            }
            let near = a.1 + s * (b.1 - a.1) + t * (c.1 - a.1);
            let [low, high] = span.unwrap_or([near; 2]);
            span = Some([low.min(near), high.max(near)]);
        }
        span
    }
}

impl Skin for Sheet {
    fn front(&self, x: f32, y: f32) -> Option<f32> {
        self.at(0, Vec2::new(x, y)).map(|s| s[1])
    }
    fn back(&self, x: f32, y: f32) -> Option<f32> {
        self.at(0, Vec2::new(x, y)).map(|s| s[0])
    }
    fn side(&self, y: f32, z: f32) -> Option<f32> {
        self.at(1, Vec2::new(y, z)).map(|s| s[1])
    }
}

/// The skin of an average figure, for want of a mesh.
pub struct Plain {
    pub broad: bool,
}

#[rustfmt::skip]
const FACE: [f32; 27] = [
    0.036, 0.035, 0.034, 0.034, 0.039, 0.072, 0.093, 0.095, 0.093, 0.098, 0.102, 0.099, 0.110,
    0.111, 0.105, 0.099, 0.097, 0.098, 0.099, 0.098, 0.096, 0.093, 0.089, 0.084, 0.076, 0.065, 0.048,
];
/// Front, back and half width up the trunk.
#[rustfmt::skip]
const WOMAN: [[f32; 3]; SLICES] = [
    [0.110, -0.060, 0.166], [0.109, -0.070, 0.170], [0.100, -0.078, 0.174], [0.093, -0.101, 0.173],
    [0.095, -0.114, 0.164], [0.098, -0.114, 0.154], [0.102, -0.102, 0.145], [0.095, -0.088, 0.132],
    [0.095, -0.080, 0.119], [0.100, -0.077, 0.114], [0.109, -0.077, 0.120], [0.130, -0.079, 0.125],
    [0.152, -0.087, 0.136], [0.140, -0.093, 0.144], [0.110, -0.094, 0.150], [0.087, -0.087, 0.150],
    [0.061, -0.076, 0.120],
];
#[rustfmt::skip]
const MAN: [[f32; 3]; SLICES] = [
    [0.120, -0.055, 0.152], [0.119, -0.062, 0.148], [0.117, -0.068, 0.144], [0.127, -0.086, 0.138],
    [0.124, -0.101, 0.139], [0.118, -0.103, 0.144], [0.112, -0.096, 0.144], [0.104, -0.094, 0.142],
    [0.101, -0.102, 0.140], [0.104, -0.111, 0.144], [0.107, -0.114, 0.151], [0.112, -0.114, 0.158],
    [0.120, -0.114, 0.167], [0.112, -0.111, 0.165], [0.093, -0.105, 0.170], [0.077, -0.094, 0.175],
    [0.055, -0.080, 0.130],
];

impl Skin for Plain {
    fn front(&self, x: f32, y: f32) -> Option<f32> {
        if y > 1.455 {
            let i = ((y - 1.46) / 0.01).clamp(0., 25.99);
            let z = lerp(FACE[i as usize], FACE[i as usize + 1], i.fract());
            // Falls away toward the sides of a head.
            return Some(z - 7.5 * x * x - 0.10 * x.abs());
        }
        let s = self.slice(y);
        Some(s[0] - 0.9 * x * x)
    }
    fn back(&self, x: f32, y: f32) -> Option<f32> {
        Some(self.slice(y)[1] + 1.2 * x * x)
    }
    fn side(&self, y: f32, _: f32) -> Option<f32> {
        Some(self.slice(y)[2])
    }
}

impl Plain {
    fn slice(&self, y: f32) -> [f32; 3] {
        let t = if self.broad { &MAN } else { &WOMAN };
        let i = ((y - LOW) / RISE).clamp(0., SLICES as f32 - 1.001);
        let (k, f) = (i as usize, i.fract());
        std::array::from_fn(|c| lerp(t[k][c], t[k + 1][c], f))
    }
}

#[derive(Clone, Debug)]
pub struct Marks {
    pub mouth: Spot,
    pub chin: Spot,
    pub nose: Spot,
    pub brow: Spot,
    /// The right and the left of each pair.
    pub eye: [Spot; 2],
    pub cheek: [Spot; 2],
    pub temple: [Spot; 2],
    /// Below the ear, where a hand is laid along a face.
    pub jaw: [Spot; 2],
    /// Behind the ear, and the back of the neck.
    pub nape: [Spot; 2],
    pub throat: Spot,
    pub heart: Spot,
    pub belly: Spot,
    /// The sides above the hip bones, and the small of the back.
    pub waist: [Spot; 2],
    pub back: Spot,
    /// Front of the hips, for hands folded low.
    pub lap: Spot,
    /// The outside of the upper arms and the top of the forearms.
    pub sleeve: [Spot; 2],
    pub forearm: [Spot; 2],
    /// Where the outside of each upper arm is, seen from the chest, while
    /// both arms are laid round the body. Two arms that hold each other
    /// would chase one another if each went by where the other is.
    pub hug: [Spot; 2],
    /// The front of the thighs and the knees.
    pub thigh: [Spot; 2],
    pub knee: [Spot; 2],
    /// Whether a hand gets hold of the other upper arm in front of this
    /// chest. See [`crate::act::embraces`].
    pub embraces: bool,
    pub locks: Locks,
    girth: [[f32; 3]; SLICES],
    /// How much further out the front is than that of most people.
    swell: [f32; SLICES],
    /// The back at each height, from the spine round to the side.
    rear: [[f32; ROUND.len()]; SLICES],
    /// The same as it is, where a palm would lie over both halves of it.
    seat: [[f32; ROUND.len()]; SLICES],
}

/// Where the back is measured, in shares of the half width.
const ROUND: [f32; 6] = [0., 0.25, 0.48, 0.68, 0.84, 0.95];

/// The back `x` metres from the spine, at a height at which half the width is
/// `side`.
fn behind(rows: &[[f32; ROUND.len()]; SLICES], side: f32, x: f32, y: f32) -> f32 {
    let i = ((y - LOW) / RISE).clamp(0., SLICES as f32 - 1.001);
    let (k, f) = (i as usize, i.fract());
    let r = (x.abs() / side).min(ROUND[ROUND.len() - 1]);
    let n = ROUND.iter().rposition(|a| *a <= r).unwrap_or(0);
    let n = n.min(ROUND.len() - 2);
    let share = (r - ROUND[n]) / (ROUND[n + 1] - ROUND[n]);
    let of = |row: &[f32; ROUND.len()]| lerp(row[n], row[n + 1], share);
    lerp(of(&rows[k]), of(&rows[k + 1]), f)
}

impl Marks {
    pub fn measure(s: &Skeleton, skin: &dyn Skin) -> Self {
        let plain = Plain { broad: s.broad };
        let front = |x: f32, y: f32| {
            let usual = plain.front(x, y).unwrap_or(0.1);
            // A look through an eye finds the back of the skull: there the
            // lids above and below say where the face is.
            let there = |y: f32| skin.front(x, y).filter(|z| *z > usual - 0.045);
            there(y)
                .or_else(|| Some(0.5 * (there(y + 0.016)? + there(y - 0.016)?)))
                .unwrap_or(usual)
        };
        // The way the skin faces, from how it falls away on either side.
        let face = |bone: usize, x: f32, y: f32| {
            let e = 0.012;
            let z = front(x, y);
            let slope = |a: f32, b: f32| ((a - b) / (2. * e)).clamp(-1.6, 1.6);
            let dx = slope(front(x + e, y), front(x - e, y));
            let dy = slope(front(x, y + e), front(x, y - e));
            Spot {
                bone,
                at: Vec3::new(x, y, z),
                out: Vec3::new(-dx, -dy, 1.).normalize(),
            }
        };
        let up = s.rest[HEAD].y - 1.562;
        let highest = |from: f32, to: f32| {
            let mut best = (f32::MIN, from);
            for i in 0..=16 {
                let y = lerp(from, to, i as f32 / 16.);
                best = if front(0., y) > best.0 {
                    (front(0., y), y)
                } else {
                    best
                };
            }
            best.1
        };
        let nose = highest(1.570 + up, 1.605 + up);
        let pair = |f: &dyn Fn(f32, usize) -> Spot| [f(-1., 0), f(1., 1)];
        let girth: [[f32; 3]; SLICES] = std::array::from_fn(|i| {
            let y = LOW + RISE * i as f32;
            let whole = plain.slice(y);
            // Somebody thin may be no wider than that.
            let there = |x: f32| skin.front(x, y).filter(|z| *z > 0.);
            let mid = [0., 0.06, 0.09].into_iter().filter_map(there);
            let mid = mid.reduce(f32::max).unwrap_or(whole[0]);
            let back = skin.back(0.05, y).unwrap_or(whole[1]);
            let side = skin.side(y, -0.01).unwrap_or(whole[2]);
            [mid.max(0.03), back.min(-0.03), side.clamp(0.09, 0.34)]
        });
        let seat: [[f32; ROUND.len()]; SLICES] = std::array::from_fn(|i| {
            let [front, back, side] = girth[i];
            let mut last = back;
            ROUND.map(|r| {
                let there = skin.back(r * side, LOW + RISE * i as f32);
                // Where an arm was cut away one sees the inside of the chest.
                let there = there.filter(|z| *z < 0.5 * (front + back) + 0.02);
                last = there.unwrap_or(last);
                last
            })
        });
        let swell = std::array::from_fn(|i| {
            let usual = plain.slice(LOW + RISE * i as f32)[0];
            (girth[i][0] - usual - 0.02).max(0.)
        });
        let side = |y: f32| {
            let i = ((y - LOW) / RISE).clamp(0., SLICES as f32 - 1.001);
            lerp(girth[i as usize][2], girth[i as usize + 1][2], i.fract())
        };
        let outward = |bone: usize, x: f32, y: f32, z: f32, out: Vec3| Spot {
            bone,
            at: Vec3::new(x, y, z),
            out: out.normalize(),
        };
        let level = |mut p: Spot| {
            p.out = Vec3::new(p.out.x * 0.5, p.out.y * 0.35, p.out.z).normalize();
            p
        };
        let back = skin.back(0., 1.03).unwrap_or(-0.10);
        let limb = |side: usize, part: usize, next: usize, t: f32, out: Vec3, r: f32| {
            let (a, b) = (s.at(side, part), s.at(side, next));
            Spot {
                bone: bone::of(side, part),
                at: a.lerp(b, t) + out * r,
                out,
            }
        };
        Self {
            mouth: level(face(HEAD, 0., nose - 0.031)),
            chin: face(HEAD, 0., 1.522 + up),
            nose: level(face(HEAD, 0., nose)),
            brow: face(HEAD, 0., 1.668 + up),
            eye: pair(&|x, _| level(face(HEAD, 0.031 * x, 1.616 + up))),
            cheek: pair(&|x, _| face(HEAD, 0.043 * x, 1.572 + up)),
            temple: pair(&|x, _| {
                outward(HEAD, 0.074 * x, 1.640 + up, 0.035, Vec3::new(x, 0.1, 0.35))
            }),
            jaw: pair(&|x, _| {
                let (y, z) = (1.552 + up, 0.018);
                let half = skin.side(y, z).filter(|h| (0.045..0.085).contains(h));
                outward(
                    HEAD,
                    half.unwrap_or(0.062) * x,
                    y,
                    z,
                    Vec3::new(x, -0.20, 0.22),
                )
            }),
            nape: pair(&|x, _| {
                outward(
                    bone::NAPE,
                    0.040 * x,
                    1.492 + 0.5 * up,
                    -0.052,
                    Vec3::new(0.55 * x, 0., -1.),
                )
            }),
            throat: level(face(CHEST, 0., 1.415)),
            heart: level(face(CHEST, 0.045, 1.315)),
            // The whole palm above the belt.
            belly: level(face(LOIN, 0., 1.120)),
            waist: pair(&|x, _| {
                outward(
                    LOIN,
                    (side(1.045) + 0.004) * x,
                    1.045,
                    0.01,
                    Vec3::new(x, 0.05, 0.12),
                )
            }),
            back: outward(LOIN, 0., 1.03, back, Vec3::NEG_Z),
            lap: level(face(PELVIS, 0., 0.93)),
            sleeve: pair(&|x, k| {
                limb(
                    k,
                    bone::ARM,
                    bone::ELBOW,
                    0.55,
                    Vec3::new(0.85 * x, 0., 0.5).normalize(),
                    0.040 * s.limbs[0],
                )
            }),
            hug: pair(&|x, k| {
                let shoulder = s.at(k, bone::ARM);
                let along = Vec3::new(-0.26 * x, -0.80, 0.54).normalize();
                let out = Vec3::new(0.62 * x, 0.12, 0.78).normalize();
                Spot {
                    bone: CHEST,
                    at: shoulder
                        + along * (0.56 * s.arm[k].lengths[0])
                        + out * (0.042 * s.limbs[0]),
                    out,
                }
            }),
            forearm: pair(&|x, k| {
                limb(
                    k,
                    bone::FOREARM,
                    bone::HAND,
                    0.45,
                    Vec3::new(0.5 * x, 0., 0.85).normalize(),
                    0.034 * s.limbs[1],
                )
            }),
            // Low on the thigh, where one props oneself up: under a skirt.
            thigh: pair(&|_, k| {
                let down = if s.broad { 0.74 } else { 0.80 };
                let at = s.at(k, bone::THIGH).lerp(s.at(k, bone::SHIN), down);
                Spot {
                    bone: bone::of(k, bone::THIGH),
                    at: at.with_z(skin.front(at.x, at.y).unwrap_or(at.z + 0.085)),
                    out: Vec3::Z,
                }
            }),
            knee: pair(&|_, k| {
                limb(
                    k,
                    bone::THIGH,
                    bone::SHIN,
                    0.93,
                    Vec3::new(0., -0.15, 1.).normalize(),
                    0.060 * lerp(1., s.limbs[2], 0.4),
                )
            }),
            embraces: true,
            locks: Locks::default(),
            girth,
            swell,
            rear: std::array::from_fn(|i| {
                let mut last = girth[i][1];
                seat[i].map(|z| {
                    last = last.max(z);
                    last
                })
            }),
            seat,
        }
    }

    /// Where the back is, `x` metres to the side of the spine at rest, and
    /// how fast it falls away there toward the flank.
    pub fn rear(&self, x: f32, y: f32) -> (f32, f32) {
        let side = self.slice(y)[2].max(0.05);
        let at = |x: f32| behind(&self.rear, side, x, y);
        // As a palm feels it, which is wide.
        const HALF: f32 = 0.03;
        let (x, last) = (x.abs(), ROUND[ROUND.len() - 1] * side);
        let (a, b) = ((x - HALF).max(-last), (x + HALF).min(last));
        (at(x), (at(b) - at(a)) / (b - a).max(0.01))
    }

    /// Where the skin of the back is there, both halves of the seat apart.
    /// `side` is half the width at that height.
    pub fn seat(&self, side: f32, x: f32, y: f32) -> f32 {
        behind(&self.seat, side, x, y)
    }

    /// Front, back and half width of the trunk at a height, at rest.
    pub fn slice(&self, y: f32) -> [f32; 3] {
        let i = ((y - LOW) / RISE).clamp(0., SLICES as f32 - 1.001);
        let (k, f) = (i as usize, i.fract());
        std::array::from_fn(|c| lerp(self.girth[k][c], self.girth[k + 1][c], f))
    }

    /// How much further from the body than with most people a hand is held
    /// that is in the air in front of it, `x` to the side: the forearm comes
    /// over the belly from below.
    pub fn ahead(&self, x: f32, y: f32) -> f32 {
        let at = |y: f32| {
            let i = ((y - LOW) / RISE).clamp(0., SLICES as f32 - 1.001);
            let k = i as usize;
            lerp(self.swell[k], self.swell[k + 1], i.fract())
        };
        let out = at(y).max(at(y - 0.05)).max(at(y - 0.10));
        out * (1. - smooth((y - 1.36) / 0.12)) * (1. - smooth((x.abs() - 0.14) / 0.14))
    }

    /// How deep a point is in the trunk. Negative outside.
    pub fn depth(&self, s: &Skeleton, joints: &[crate::pose::Joint], p: Vec3) -> f32 {
        self.about(s, joints, p, None).deep
    }

    /// Where a point is, seen from the piece of trunk nearest to it, or from
    /// the thigh of that side and what is worn over it.
    pub fn about(
        &self,
        s: &Skeleton,
        joints: &[crate::pose::Joint],
        p: Vec3,
        leg: Option<usize>,
    ) -> About {
        let mut best = About {
            deep: f32::MIN,
            bone: PELVIS,
            at: Vec2::X,
            size: Vec2::ONE,
        };
        if let Some(k) = leg {
            let b = bone::of(k, bone::THIGH);
            let (hip, knee) = (s.at(k, bone::THIGH), s.at(k, bone::SHIN));
            let q = joints[b].turn.inverse() * (p - joints[b].at);
            let long = knee - hip;
            let t = q.dot(long) / long.length_squared();
            // Somebody who squats has the arms over the thighs or between
            // them, and has put them there.
            let upright = -(joints[b].turn * long).y / long.length();
            let upright = smooth((upright - 0.55) / 0.30);
            if t > 0. && upright > 0. {
                let limb = lerp(0.092 * s.limbs[2], 0.060, t.min(1.));
                let r = if s.broad {
                    limb
                } else {
                    // A skirt stands off the leg down to its hem.
                    let worn = lerp(0.104 * s.limbs[2], 0.146, (t / 0.41).min(1.));
                    lerp(limb, worn, smooth((0.52 - t) / 0.10))
                };
                let off = q - long * t;
                best = About {
                    deep: r * upright - off.length() - 1.6 * (t - 1.).max(0.) * long.length(),
                    bone: b,
                    at: Vec2::new(off.x, off.z) / r,
                    size: Vec2::splat(r),
                };
            }
        }
        for b in [PELVIS, LOIN, RIBS, CHEST] {
            let j = &joints[b];
            let q = s.bind[b] + j.turn.inverse() * (p - j.at) / j.scale;
            let top = if b == CHEST { 1.44 } else { s.bind[b + 1].y };
            let low = if b == PELVIS { LOW } else { s.bind[b].y };
            // How far past the ends of this piece of trunk it is.
            let past = (q.y - top).max(low - q.y).max(0.);
            let [front, back, side] = self.slice(q.y.clamp(low, top));
            let (mid, half) = ((front + back) * 0.5, (front - back) * 0.5);
            let v = Vec2::new(q.x / side, (q.z - mid) / half);
            // A rounded box rather than an ellipse: between the two powers.
            let (x2, y2) = (v.x * v.x, v.y * v.y);
            let r = 0.6 * (x2 + y2).sqrt() + 0.4 * (x2 * x2 + y2 * y2).sqrt().sqrt();
            let deep = (1. - r) * side.min(half) - 1.6 * past;
            if deep > best.deep {
                best = About {
                    deep,
                    bone: b,
                    at: v,
                    size: Vec2::new(side, half),
                };
            }
        }
        best
    }
}

/// A point beside or inside the trunk.
#[derive(Clone, Copy, Debug)]
pub struct About {
    pub deep: f32,
    /// The part of the body, where the point is in a cut across it, in half
    /// widths, and those half widths.
    pub bone: usize,
    at: Vec2,
    size: Vec2,
}

impl About {
    /// Which way round the body it is, for the arm of this side: 0 beside
    /// it, a quarter turn in front, minus a quarter behind. Half a turn is
    /// the far side, where this arm never comes past.
    pub fn round(&self, sx: f32) -> f32 {
        self.at.y.atan2(self.at.x * sx)
    }

    /// The way out of the body there.
    pub fn out(&self, joints: &[crate::pose::Joint], sx: f32, round: f32) -> Vec3 {
        let v = Vec2::new(round.cos() * sx / self.size.x, round.sin() / self.size.y);
        let v = v.normalize_or(Vec2::X);
        joints[self.bone].turn * Vec3::new(v.x, 0., v.y)
    }
}

impl Spot {
    /// The same place moved over the skin.
    pub fn by(mut self, x: f32, y: f32, z: f32) -> Self {
        self.at += Vec3::new(x, y, z);
        self
    }

    pub fn facing(mut self, out: Vec3) -> Self {
        self.out = out.normalize();
        self
    }

    /// Where it is now and the way it faces.
    pub fn now(&self, s: &Skeleton, j: &Joints) -> (Vec3, Vec3) {
        let b = &j.all[self.bone];
        (
            b.place(s.bind[self.bone], self.at),
            (b.turn * self.out).normalize(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::Pose;

    #[test]
    fn a_sheet_finds_the_skin_in_front_behind_and_beside() {
        // A box around the middle, two triangles a side.
        let (w, d) = (0.17, 0.11);
        let ring = [(-w, d), (w, d), (w, -d), (-w, -d)];
        let mut faces = Vec::new();
        for i in 0..4 {
            let ((a, b), (c, e)) = (ring[i], ring[(i + 1) % 4]);
            for y in 0..20 {
                let (low, high) = (0.07 * y as f32, 0.07 * (y + 1) as f32);
                let p = [
                    Vec3::new(a, low, b),
                    Vec3::new(c, low, e),
                    Vec3::new(c, high, e),
                    Vec3::new(a, high, b),
                ];
                faces.extend([[p[0], p[1], p[2]], [p[0], p[2], p[3]]]);
            }
        }
        let s = Sheet::new(faces.into_iter());
        for (x, y) in [(0., 0.9), (0.09, 1.21), (-0.16, 0.33)] {
            assert!((s.front(x, y).unwrap() - d).abs() < 1e-5);
            assert!((s.back(x, y).unwrap() + d).abs() < 1e-5);
            assert!((s.side(y, 0.3 * x).unwrap() - w).abs() < 1e-5);
        }
        assert_eq!(s.front(0.3, 1.), None);
        assert_eq!(s.front(0., 1.9), None);
    }

    #[test]
    fn the_face_and_the_trunk_are_where_they_should_be() {
        for broad in [true, false] {
            let s = Skeleton::plain(broad);
            let m = Marks::measure(&s, &Plain { broad });
            assert!(m.nose.at.y > m.mouth.at.y && m.mouth.at.y > m.chin.at.y);
            assert!(m.brow.at.y > m.eye[0].at.y);
            assert!((m.eye[0].at.x + m.eye[1].at.x).abs() < 1e-6);
            let t = Pose::rest(&s).trunk(&s);
            for y in [0.9, 1.05, 1.15, 1.3] {
                let [front, back, side] = m.slice(y);
                assert!(m.depth(&s, &t, Vec3::new(0., y, 0.)) > 0.05);
                for p in [
                    Vec3::new(0., y, front),
                    Vec3::new(0., y, back),
                    Vec3::new(side, y, (front + back) * 0.5),
                ] {
                    assert!(m.depth(&s, &t, p).abs() < 0.012, "{p}");
                    let at = m.about(&s, &t, p * Vec3::new(1.3, 1., 1.3), None);
                    let out = at.out(&t, 1., at.round(1.));
                    assert!(at.deep < 0. && out.dot(p.with_y(0.)) > 0.);
                }
            }
        }
    }
}
