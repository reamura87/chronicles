//! What is worn on the head: bands and wreaths over the hair, hats and caps
//! that press it down, and hoods and veils that hide it.
use super::*;
use profile::Hat;

/// What becomes of the hair under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cover {
    /// It is worn as ever.
    Open,
    /// It lies close to the head and comes out below.
    Pressed,
    /// Only what lies on the skull may be seen.
    Hidden,
}

/// What somebody really has on their head.
pub(super) fn worn(p: Profile) -> Hat {
    match p.headwear() {
        Hat::Rank => {
            let robed = robe::aged(p.era);
            if p.noble > 0 && robed {
                if p.noble > 1 {
                    Hat::Crown
                } else {
                    Hat::Circlet
                }
            } else if p.arms > 0 && robed {
                Hat::Helmet
            } else {
                Hat::Bare
            }
        }
        hat => hat,
    }
}

pub(crate) fn cover(p: Profile) -> Cover {
    match worn(p) {
        Hat::Bare
        | Hat::Rank
        | Hat::Headband
        | Hat::Flowers
        | Hat::Laurel
        | Hat::Feathers
        | Hat::Circlet
        | Hat::Tiara
        | Hat::Crown => Cover::Open,
        Hat::Veil
        | Hat::Wimple
        | Hat::Hood
        | Hat::Mail
        | Hat::Hennin
        | Hat::Kerchief
        | Hat::Coif
        | Hat::Turban => Cover::Hidden,
        _ => Cover::Pressed,
    }
}

/// The head, and how far out cloth lies that is drawn taut over it.
struct Head {
    centre: Vec3,
    top: f32,
    /// The height a band sits at, and how far it is from the middle to the
    /// side and to the front there, over the hair.
    foot: f32,
    rx: f32,
    rz: f32,
    /// How far it reaches in directions all round it.
    far: Vec<(Vec3, f32)>,
    /// How far the neck and the shoulders reach, from the lowest level up.
    trunk: Vec<[f32; PULLS]>,
}

/// What a band stands off further at the back, where there is more hair.
pub(super) fn behind(a: f32) -> f32 {
    0.013 * (-a.cos()).max(0.)
}

const LOW: f32 = 1.28;
const STEP: f32 = 0.03;

/// A direction from the middle of the head, `a` round it from the front and
/// `b` down from its top.
fn dir(a: f32, b: f32) -> Vec3 {
    let ((s, c), (r, h)) = (a.sin_cos(), b.sin_cos());
    Vec3::new(s * r, h, c * r)
}

impl Head {
    fn new(s: &Skin) -> Option<Self> {
        let top = s.at.iter().map(|a| a.y).fold(0., f32::max);
        let foot = top - 0.076;
        let near =
            s.at.iter()
                .filter(|a| (a.y - foot).abs() < 0.016 && a.x < 0.12);
        let (mut wide, mut front, mut back) = (0.070_f32, f32::MIN, f32::MAX);
        for a in near {
            wide = wide.max(a.x);
            front = front.max(a.p.z);
            back = back.min(a.p.z);
        }
        if front <= back {
            return None;
        }
        let axis = (front + back) * 0.5;
        let centre = Vec3::new(0., top - 0.108, axis);
        // The nose is no part of what a cloth lies on.
        let skull: Vec<Vec3> =
            s.at.iter()
                .filter(|a| a.y > top - 0.225 && a.x < 0.13 && a.p.z < front - 0.004)
                .map(|a| a.p - centre)
                .collect();
        const WAYS: usize = 170;
        let far = (0..WAYS)
            .map(|i| {
                let y = 1. - 2. * (i as f32 + 0.5) / WAYS as f32;
                let n = dir(i as f32 * 2.399_963, y.acos());
                (n, skull.iter().map(|p| p.dot(n)).fold(0., f32::max))
            })
            .collect();
        let body: Vec<_> =
            s.at.iter()
                .filter(|a| a.y < 1.56 && a.arm < 0.6)
                .map(|a| (a.p - Vec3::Z * axis, body::Blend::default()))
                .collect();
        let trunk = (0..8)
            .map(|i| {
                let y = LOW + STEP * i as f32;
                hull(&body, y - 0.012..y + 0.022)
            })
            .collect();
        Some(Self {
            centre,
            top,
            foot,
            rx: wide + 0.026,
            rz: (front - back) * 0.5 + 0.024,
            far,
            trunk,
        })
    }

    /// How far it is from the middle of the head to a cloth over it. Round
    /// everywhere, as cloth has no corners.
    fn out(&self, d: Vec3) -> f32 {
        const SOFT: f32 = 260.;
        let sum: f32 = self
            .far
            .iter()
            .filter_map(|&(n, far)| {
                let c = d.dot(n);
                (c > 0.3).then(|| (-SOFT * (far / c - 0.1)).exp())
            })
            .sum();
        0.1 - sum.max(1e-30).ln() / SOFT + 0.0075
    }

    /// A place `off` metres over the skin. Over the ears and below there is no
    /// hair under it.
    fn over(&self, d: Vec3, off: f32) -> Vec3 {
        let hair = ramp((d.y + 0.35) / 0.45) * ramp((0.75 - d.z) / 0.3 + d.y);
        self.centre + d * (self.out(d) + off * (0.45 + 0.55 * hair))
    }

    /// How far from the middle neck and shoulders reach at a height.
    fn body(&self, a: f32, y: f32) -> f32 {
        let t = ((y - LOW) / STEP).clamp(0., self.trunk.len() as f32 - 1.001);
        let i = t as usize;
        let (p, q) = (round(&self.trunk[i], a), round(&self.trunk[i + 1], a));
        p + (q - p) * (t - i as f32)
    }

    /// A band round the head over the hair, `high` metres broad and `thick`,
    /// both as told for a place round it, and `up` from where it sits.
    fn band(
        &self,
        m: &mut Paint,
        code: f32,
        up: f32,
        size: impl Fn(f32) -> [f32; 2],
        dye: impl Fn(f32, f32) -> Vec3,
    ) {
        sheet(m, [112, 10], code, |u, v| {
            let a = TAU * u;
            let (q, c) = (TAU * v).sin_cos();
            let [high, thick] = size(a);
            let out = 0.005 + thick * c;
            let y = self.foot + up + 0.5 * high * (1. + q) + 0.012 * a.cos();
            (
                Vec3::new(
                    (self.rx + out) * a.sin(),
                    y,
                    self.centre.z + (self.rz + out + behind(a)) * a.cos(),
                ),
                dye(a, v),
                // How far from its nearer edge, for what is woven into it.
                if (0.25..0.75).contains(&v) {
                    1.
                } else {
                    0.5 * high * (1. - q.abs())
                },
            )
        });
    }

    /// Where something is fastened on such a band.
    fn on_band(&self, a: f32, up: f32, out: f32) -> Vec3 {
        Vec3::new(
            (self.rx + out) * a.sin(),
            self.foot + up + 0.012 * a.cos(),
            self.centre.z + (self.rz + out + behind(a)) * a.cos(),
        )
    }

    /// A hat that is round: rings of it from the edge of the brim to its top,
    /// each with its share of the width of the head, what it is wider than
    /// that, and its height over where it sits.
    fn turned(
        &self,
        m: &mut Paint,
        code: f32,
        rings: &[[f32; 3]],
        shape: impl Fn(f32, f32) -> Vec3,
        dye: impl Fn(f32, f32) -> Vec3,
    ) {
        sheet(m, [64, 7 * (rings.len() - 1)], code, |u, v| {
            let a = TAU * u;
            let t = v * (rings.len() - 1) as f32;
            let i = (t as usize).min(rings.len() - 2);
            let f = t - i as f32;
            let at = |k: usize| Vec3::from(rings[k.min(rings.len() - 1)]);
            // Through all the rings in one curve.
            let (p, q) = (at(i), at(i + 1));
            let before = if i == 0 { p * 2. - q } else { at(i - 1) };
            let after = if i + 2 < rings.len() { at(i + 2) } else { q };
            let c = p
                + (q - before) * (0.5 * f)
                + (before * 2. - p * 5. + q * 4. - after) * (0.5 * f * f)
                + ((p - q) * 3. + after - before) * (0.5 * f * f * f);
            let (x, z) = (self.rx * c.x + c.y, self.rz * c.x + c.y);
            let p = Vec3::new(
                x.max(0.) * a.sin(),
                self.foot + 0.012 + c.z + 0.012 * a.cos(),
                self.centre.z + z.max(0.) * a.cos(),
            );
            (p + shape(a, t), dye(a, t), 1.)
        });
    }

    /// Cloth laid over the head, that reaches down from its top as far as
    /// `long` tells for a place round it, as an angle. Where it `hangs` it
    /// falls straight from the widest place and lies on the shoulders.
    fn drape(
        &self,
        m: &mut Paint,
        code: f32,
        off: f32,
        hangs: bool,
        long: impl Fn(f32) -> f32,
        dye: impl Fn(f32, f32) -> Vec3,
    ) {
        const LEVEL: f32 = 1.42;
        sheet(m, [84, 30], code, |u, v| {
            let a = TAU * u;
            let end = long(a);
            let q = end * v;
            let left = (end - q) * 0.115;
            let fold = (a * 13. + 1.3 * (a * 4.).sin()).sin();
            if !hangs || q <= LEVEL {
                // It creases a little towards the back.
                let crease = 0.0016 * fold * ramp((q - 0.5) / 0.8);
                let p = self.over(dir(a, q), off + crease);
                return (p, dye(a, v) * (1. + 26. * crease), left);
            }
            let p = self.over(dir(a, LEVEL), off);
            let drop = (q - LEVEL) * 0.118;
            let y = p.y - drop;
            let far = Vec2::new(p.x, p.z - self.centre.z).length() + 0.10 * drop;
            let near = self.body(a, y) + 0.020;
            let r = 0.5 * (far + near + (far - near).hypot(0.016));
            let r = r + 0.011 * ramp(drop / 0.10) * fold;
            (
                Vec3::new(r * a.sin(), y, self.centre.z + r * a.cos()),
                dye(a, v) * (1. + 0.13 * fold * ramp(drop / 0.08)),
                left,
            )
        });
    }

    /// Cloth round the whole head with an opening for the face, and round the
    /// neck down to the shoulders. `peak` is how far it stands off behind.
    fn hood(&self, s: &Skin, m: &mut Paint, code: f32, [off, peak, open]: [f32; 3], dye: Vec3) {
        sheet(m, [72, 24], code, |u, v| {
            // Round the way one looks: 0 over the forehead, half a turn under
            // the chin.
            let t = TAU * (u - 0.5);
            let chin = ramp((t.abs() - 1.9) / 0.9);
            let edge = open + (1.28 - open) * ramp(t.abs() / 1.5) - 0.02 * chin;
            let f = edge + (PI - edge) * v;
            let (r, z) = f.sin_cos();
            let d = Vec3::new(t.sin() * r, t.cos() * r, z);
            let behind = (d.angle_between(Vec3::new(0., 0.62, -0.78)) / 0.62).powi(2);
            // The edge is turned back.
            let roll = 0.004 * bell((f - edge - 0.05) / 0.05);
            let crease = 0.0022 * (t * 7. + 5. * f).sin() * ramp((f - edge) / 0.4);
            let p = self.over(d, off + roll + crease + peak * (-behind).exp());
            (p, dye * (0.97 + 22. * crease), (f - edge) * 0.11)
        });
        // Round the neck.
        const STEPS: usize = 60;
        let edge = s.edge(-0.012, [0.066, 1.412, 1.440], 0.);
        let feet: Vec<_> = (0..=STEPS)
            .map(|i| edge(TAU * i as f32 / STEPS as f32))
            .collect();
        sheet(m, [STEPS, 10], code, |u, v| {
            let a = TAU * u;
            let (r, y) = feet[(u * STEPS as f32).round() as usize];
            let ahead = ramp((a.cos() + 0.2) / 1.1);
            let foot = Vec3::new(
                (r + 0.024) * a.sin(),
                y - 0.004,
                -0.012 + (r + 0.024) * a.cos(),
            );
            let up = self.top - 0.196 + 0.052 * (1. - ahead);
            let chin = dir(a, 1.62 + 0.50 * ahead);
            let head = self.over(chin, off * (1.25 - 0.35 * ahead)).with_y(up);
            let slack = 0.010 * (PI * v).sin() * (1. + 0.6 * (a * 5. + 4. * v).sin());
            let out = Vec3::new(a.sin(), 0., a.cos());
            let shade = 0.90 + 0.08 * (a * 5. + 4. * v).sin();
            (foot.lerp(head, v) + out * slack, dye * shade, 1.)
        });
    }

    /// Hangs what was sewn since `first` on the head, and on the chest what
    /// lies on the shoulders.
    fn carry(&self, m: &mut Paint, first: usize) {
        let _ = first;
        let have = m.blend.len();
        for i in have..m.xyz.len() {
            let t = ramp((self.top - 0.165 - m.xyz[i][1]) / 0.13);
            m.blend
                .push(body::Blend::pair(bone::HEAD, bone::CHEST, 0.92 * t));
        }
    }
}

/// A round stem along a curve through `path`, as thick as `r` tells.
pub(super) fn stem(
    m: &mut Paint,
    code: f32,
    path: &[Vec3],
    n: usize,
    r: impl Fn(f32) -> f32,
    dye: impl Fn(f32) -> Vec3,
) {
    let at = |t: f32| {
        let t = t.clamp(0., 1.) * (path.len() - 1) as f32;
        let i = (t as usize).min(path.len() - 2);
        let f = t - i as f32;
        let (p, q) = (path[i], path[i + 1]);
        let before = if i == 0 { p * 2. - q } else { path[i - 1] };
        let after = path.get(i + 2).copied().unwrap_or(q * 2. - p);
        p + (q - before) * (0.5 * f)
            + (before * 2. - p * 5. + q * 4. - after) * (0.5 * f * f)
            + ((p - q) * 3. + after - before) * (0.5 * f * f * f)
    };
    sheet(m, [8, n], code, |u, v| {
        let along = (at(v + 0.02) - at(v - 0.02)).normalize_or(Vec3::Y);
        let across = along.any_orthonormal_vector();
        let (s, c) = (TAU * u).sin_cos();
        let p = at(v) + (across * c + along.cross(across) * s) * r(v);
        (p, dye(v), 1.)
    });
}

/// A leaf, a petal or a feather: from `root` along `way`, its face towards
/// `out`, bent back by `bend`.
fn leaf(
    m: &mut Paint,
    code: f32,
    [root, way, out]: [Vec3; 3],
    [long, wide, bend]: [f32; 3],
    n: usize,
    dye: impl Fn(f32, f32) -> Vec3,
) {
    let across = way.cross(out).normalize_or(Vec3::X);
    sheet(m, [2, n], code, |u, v| {
        let side = 2. * u - 1.;
        let w = wide * (PI * (0.06 + 0.93 * v)).sin().max(0.).powf(0.7);
        let p = root
            + way * (long * v)
            + out * (bend * v * v + 0.16 * wide * side * side)
            + across * (w * side);
        (p, dye(side.abs(), v), 1.)
    });
}

/// Puts `hat` on.
pub(super) fn put(s: &Skin, m: &mut Paint, p: Profile, d: &Dyes) {
    let hat = worn(p);
    match hat {
        Hat::Bare | Hat::Rank => return,
        Hat::Circlet => return robe::crown(s, m, Profile { noble: 1, ..p }),
        Hat::Crown => return robe::crown(s, m, Profile { noble: 2, ..p }),
        Hat::Helmet => return robe::helmet(s, m, p),
        _ => {}
    }
    let Some(head) = Head::new(s) else { return };
    let first = m.xyz.len();
    let own = |key| chronicles_motion::math::unit(p.seed ^ 0x4A7, key);
    let plain = |f: Fabric| f.code(f, 0.);
    let (leather, wool, linen) = (
        plain(Fabric::Leather),
        plain(Fabric::Wool),
        plain(Fabric::Cotton),
    );
    // Metal is dark in the shade; what glitters has to shine there too.
    let shine = plain(Fabric::Satin);
    let white = d.light.lerp(tone(0xf1eadb), 0.6);
    let fur = tone([0x6b5138, 0x4a3526, 0x857058][(own(4) * 2.99) as usize]);
    // Dyed cloth of another colour than the gown.
    let felt = [
        tone(0x5a3a24),
        tone(0x3c4a34),
        tone(0x6c2c26),
        tone(0x33425a),
    ][(own(5) * 3.99) as usize];
    let hide = p.era == chronicles_mind::era::Era::Paleolithic;
    match hat {
        Hat::Headband => {
            let (code, dye) = if hide {
                (leather, d.leather * 1.1)
            } else {
                (Fabric::Wool.woven(Motif::Zigzag, 0.021), d.dark)
            };
            head.band(m, code, -0.002, |_| [0.021, 0.0030], |_, _| dye);
            // Knotted at the back, with both ends hanging.
            for side in [-1., 1.] {
                let root = head.on_band(PI + 0.05 * side, 0.012, 0.012);
                let way = Vec3::new(0.30 * side, -1., -0.16).normalize();
                leaf(
                    m,
                    code,
                    [root, way, Vec3::NEG_Z],
                    [0.105, 0.0085, 0.012],
                    8,
                    |_, v| dye * (0.95 - 0.1 * v),
                );
            }
        }
        Hat::Flowers => {
            let green = tone(0x4e6a34);
            head.band(
                m,
                wool,
                -0.002,
                |a| [0.011 + 0.003 * (a * 23.).sin(), 0.0045],
                |a, _| green * (0.75 + 0.25 * (a * 31.).sin()),
            );
            let petals = [
                tone(0xe9e2d2),
                tone(0xd98a96),
                tone(0xe0b34e),
                tone(0x8e86c4),
            ];
            const COUNT: usize = 20;
            for i in 0..COUNT {
                let a = TAU * (i as f32 + 0.5 * own(20 + i as u64)) / COUNT as f32;
                let out = Vec3::new(a.sin(), 0.25, a.cos()).normalize();
                let at = head.on_band(a, 0.006 + 0.010 * own(50 + i as u64), 0.011);
                for k in [-1., 1.] {
                    let way = (Vec3::Y.cross(out) * k + Vec3::Y * 0.3).normalize();
                    leaf(
                        m,
                        linen,
                        [at, way, out],
                        [0.026, 0.0065, -0.004],
                        4,
                        |x, _| green * (1.15 - 0.3 * x),
                    );
                }
                let size = 0.0105 + 0.0055 * own(80 + i as u64);
                let dye = petals[(own(110 + i as u64) * 3.99) as usize];
                let (x, y) = (Vec3::Y.cross(out).normalize(), out);
                let up = y.cross(x);
                let turn = TAU * own(140 + i as u64);
                sheet(m, [25, 4], linen, |u, v| {
                    let t = TAU * u;
                    let r = size * v * (0.60 + 0.40 * (2.5 * t).sin().abs().sqrt());
                    let (q, c) = (t + turn).sin_cos();
                    let p = at + (x * c + up * q) * r + out * (0.004 + 0.35 * r * v);
                    let heart = ramp((0.34 - v) / 0.08);
                    (p, dye.lerp(tone(0xd9a02e), heart) * (0.80 + 0.22 * v), 1.)
                });
            }
        }
        Hat::Laurel => {
            let green = tone(0x5d7238);
            head.band(m, wool, 0., |_| [0.007, 0.0030], |_, _| green * 0.6);
            const COUNT: usize = 17;
            for side in [-1., 1.] {
                for i in 0..COUNT {
                    let t = i as f32 / COUNT as f32;
                    // From the back forward, open over the forehead.
                    let a = side * (PI - 0.06 - (PI - 0.22) * t);
                    let out = Vec3::new(a.sin(), 0.10, a.cos()).normalize();
                    let ahead = Vec3::new(-side * a.cos(), 0., side * a.sin());
                    for k in [-1., 1.] {
                        let way = (ahead + Vec3::Y * (0.62 * k)).normalize();
                        let root = head.on_band(a, 0.004, 0.006);
                        leaf(
                            m,
                            shine,
                            [root, way, out],
                            [0.036, 0.0078, 0.004],
                            5,
                            |x, v| green * (1.25 - 0.35 * x) * (0.85 + 0.25 * v),
                        );
                    }
                }
            }
        }
        Hat::Feathers => {
            head.band(
                m,
                leather,
                -0.002,
                |_| [0.016, 0.0030],
                |a, _| d.leather * (1. + 0.15 * (a * 40.).sin()),
            );
            let count = 3 + (own(6) * 3.) as usize;
            for i in 0..count {
                let k = i as f32 - 0.5 * (count - 1) as f32;
                let a = 2.55 + 0.17 * k;
                let out = Vec3::new(a.sin(), 0., a.cos());
                let way = (Vec3::Y + out * 0.34 + Vec3::Y.cross(out) * (0.20 * k)).normalize();
                let root = head.on_band(a, -0.004, 0.007);
                let long = 0.185 - 0.018 * k.abs();
                let pale = if i % 2 == 0 {
                    tone(0xe6dcc6)
                } else {
                    tone(0x8a6238)
                };
                leaf(
                    m,
                    wool,
                    [root, way, out],
                    [long, 0.0145, 0.030],
                    16,
                    |x, v| {
                        let quill = ramp((0.12 - x) / 0.1);
                        let bars = 0.88 + 0.12 * (v * 46. - 3. * x).sin();
                        pale.lerp(tone(0x1f1814), ramp((v - 0.70) / 0.06))
                            * bars
                            * (1. + 0.4 * quill)
                    },
                );
            }
        }
        Hat::Tiara => {
            let gold = tone(0xf0bf4a);
            let gem = [tone(0xa3142a), tone(0x1d3f9e), tone(0x17704a)][(p.seed % 3) as usize];
            head.band(
                m,
                shine,
                0.002,
                |a| {
                    let front = ramp((a.cos() - 0.05) / 0.95);
                    let point = (a * 5.5).cos().abs().powf(1.6);
                    [0.007 + front * (0.014 + 0.030 * point * front), 0.0024]
                },
                |_, _| gold,
            );
            for i in -2_i32..=2 {
                let a = i as f32 * PI / 5.5;
                let out = Vec3::new(a.sin(), 0., a.cos());
                let size = 0.0066 - 0.0009 * i.abs() as f32;
                stone(
                    m,
                    head.on_band(a, 0.014, 0.008),
                    out,
                    [size, 1.3 * size],
                    gem,
                );
            }
        }
        Hat::Kerchief => {
            let dye = if own(7) < 0.5 { d.main } else { white };
            let code = Fabric::Cotton.woven(Motif::Edged, 0.012);
            head.drape(
                m,
                code,
                0.022,
                false,
                |a| {
                    let side = ramp((a.sin().abs() - 0.45) / 0.45);
                    let back = ramp((-a.cos() + 0.15) / 0.8);
                    0.98 + 0.50 * side * (1. - back) + 0.84 * back
                },
                |_, v| dye * (0.94 + 0.06 * v),
            );
            let knot = head.over(dir(PI, 1.80), 0.024);
            sheet(m, [14, 8], linen, |u, v| {
                let n = dir(TAU * u, PI * v);
                (knot + n * Vec3::new(0.017, 0.012, 0.012), dye * 0.9, 1.)
            });
            for side in [-1., 1.] {
                let way = Vec3::new(0.42 * side, -1., -0.25).normalize();
                leaf(
                    m,
                    linen,
                    [knot, way, Vec3::NEG_Z],
                    [0.095, 0.021, 0.016],
                    8,
                    |_, v| dye * (0.86 + 0.12 * v),
                );
            }
        }
        Hat::Coif => {
            head.drape(
                m,
                linen,
                0.022,
                false,
                |a| {
                    let side = ramp((a.sin().abs() - 0.30) / 0.50);
                    let back = ramp((-a.cos() + 0.2) / 0.9);
                    (0.98 + 0.88 * side).max(0.98 + 0.94 * back)
                },
                |a, v| {
                    // A seam over the top, from the front to the back.
                    let seam = bell(a.sin() * v / 0.02);
                    white * (1. - 0.10 * seam)
                },
            );
            // Tied under the chin.
            sheet(m, [36, 3], linen, |u, v| {
                let t = 1.75 + (TAU - 3.5) * u;
                let f = 1.34 + 0.09 * (v - 0.5);
                let (r, z) = f.sin_cos();
                let p = head.over(Vec3::new(t.sin() * r, t.cos() * r, z), 0.004);
                (p, white * 0.95, 0.011 * v.min(1. - v))
            });
        }
        Hat::Veil | Hat::Wimple => {
            let under = hat == Hat::Wimple;
            if under {
                head.hood(s, m, linen, [0.022, 0., 0.50], white);
            }
            let dye = if under {
                d.dark * 0.8
            } else if own(8) < 0.55 {
                white
            } else {
                d.main.lerp(white, 0.35)
            };
            head.drape(
                m,
                Fabric::Cotton.woven(Motif::Edged, if under { 0. } else { 0.012 }),
                if under { 0.033 } else { 0.027 },
                true,
                |a| {
                    let side = ramp((a.sin().abs().max(-a.cos()) - 0.72) / 0.25);
                    let back = ramp((-a.cos() + 0.1) / 0.9);
                    let front = if under { 0.62 } else { 0.70 };
                    front + (2.42 - front) * side + 0.95 * back
                },
                |_, _| dye,
            );
            if !under {
                let over = Head {
                    rx: head.rx + 0.009,
                    rz: head.rz + 0.007,
                    far: Vec::new(),
                    trunk: Vec::new(),
                    ..head
                };
                over.band(m, shine, -0.004, |_| [0.007, 0.0026], |_, _| tone(0xe6c27a));
            }
        }
        Hat::Hood | Hat::Mail => {
            let mail = hat == Hat::Mail;
            let (code, dye, off, low) = if mail {
                (
                    plain(Fabric::Knit),
                    tone(0x6d747c),
                    [0.022, 0., 0.50],
                    1.340,
                )
            } else if hide {
                (leather, d.dark, [0.026, 0.012, 0.76], 1.285)
            } else {
                (wool, d.dark, [0.026, 0.030, 0.76], 1.285)
            };
            head.hood(s, m, code, off, dye);
            head.carry(m, first);
            let end = |a: &At| low + 0.030 * ramp(a.p.z / 0.06);
            let fold = |a: &At| {
                let round = a.p.x.atan2(a.p.z + 0.02);
                (round * 9. + wave(a.p, 2.)).sin() * ramp((1.42 - a.y) / 0.10)
            };
            s.sew(
                m,
                &Cut {
                    on: &|a| neckline(a, 0.060, 1.424, 1.446).min(a.y - end(a)),
                    ease: &|a| 0.0205 + if mail { 0.001 } else { 0.0045 } * fold(a),
                    taut: 12,
                    dye: &|a| dye * (0.93 + 0.07 * fold(a)),
                    code,
                    thick: 0.008,
                },
            );
        }
        Hat::Turban => {
            let dye = d.main.lerp(white, 0.25);
            // Wound round and round, each turn a little higher than the last.
            head.turned(
                m,
                plain(Fabric::Satin),
                &[
                    [0.98, -0.010, -0.020],
                    [1.00, 0.020, -0.018],
                    [1.00, 0.040, 0.006],
                    [1.00, 0.036, 0.036],
                    [0.96, 0.018, 0.062],
                    [0.70, 0.004, 0.084],
                    [0.34, 0., 0.097],
                    [0., 0., 0.100],
                ],
                |a, t| {
                    let wound = (t * 3.4 + 1.2 * (a + 0.4).cos() + 0.5 * a.sin()).sin();
                    let on = ramp(t) * ramp((5. - t) / 1.5);
                    Vec3::new(a.sin(), 0.35, a.cos())
                        * (0.0075 * on * (2. * wound.abs().sqrt() - 1.))
                },
                |a, t| {
                    let wound = (t * 3.4 + 1.2 * (a + 0.4).cos() + 0.5 * a.sin()).sin();
                    dye * (1.05 - 0.42 * (1. - wound.abs()).powi(4))
                },
            );
            let gold = tone(0xe6c27a);
            let at = head.on_band(0., 0.038, 0.047);
            sheet(m, [18, 5], shine, |u, v| {
                let (s, c) = (TAU * u).sin_cos();
                let r = 0.0125 * v;
                let p = at + Vec3::new(r * s, r * 1.25 * c, 0.006 * (1. - v * v));
                (p, if v < 0.55 { tone(0x8e1c2c) } else { gold }, 1.)
            });
        }
        Hat::Felt => head.turned(
            m,
            wool,
            &[
                [1.00, -0.004, -0.012],
                [1.00, 0.010, -0.013],
                [1.00, 0.013, 0.004],
                [1.00, 0.004, 0.017],
                [0.95, 0., 0.052],
                [0.72, 0., 0.098],
                [0.34, 0., 0.124],
                [0., 0., 0.132],
            ],
            |a, t| {
                // Its tip leans back a little.
                let lean = ramp((t - 3.) / 4.);
                Vec3::new(0., -0.006 * lean, -0.022 * lean) + Vec3::Y * (0.0015 * (a * 5.).sin())
            },
            |a, t| {
                let edge = ramp((3. - t) / 0.4);
                felt * (1. - 0.22 * edge) * (0.96 + 0.04 * (a * 7. + t).sin())
            },
        ),
        Hat::Beret => {
            head.turned(
                m,
                wool,
                &[
                    [1.00, -0.003, -0.010],
                    [1.00, 0.004, -0.010],
                    [1.00, 0.004, 0.010],
                    [1.00, 0.034, 0.024],
                    [1.00, 0.047, 0.044],
                    [0.98, 0.022, 0.066],
                    [0.55, 0.008, 0.080],
                    [0., 0., 0.083],
                ],
                |a, t| {
                    // It hangs over to one side.
                    let on = ramp((t - 2.) / 2.);
                    let side = a.sin();
                    Vec3::new(0.014 * on, -0.020 * on * side.max(0.), 0.)
                        + Vec3::Y * (0.003 * on * (a * 9.).sin())
                },
                |a, t| {
                    let edge = ramp((2.4 - t) / 0.4);
                    felt * (1. - 0.30 * edge) * (0.95 + 0.05 * (a * 9.).sin())
                },
            );
            let root = head.on_band(1.9, 0.034, 0.034);
            let way = Vec3::new(0.35, 0.72, -0.62).normalize();
            leaf(
                m,
                wool,
                [root, way, Vec3::X],
                [0.125, 0.012, 0.030],
                14,
                |x, v| tone(0xe6dcc6) * (0.85 + 0.15 * (v * 40. - 3. * x).sin()),
            );
        }
        Hat::Straw | Hat::Broad => {
            let straw = hat == Hat::Straw;
            let brim = if straw { 0.128 } else { 0.092 };
            let dye = if straw { tone(0xc9a45e) } else { felt };
            let code = if straw { plain(Fabric::Knit) } else { wool };
            head.turned(
                m,
                code,
                &[
                    [1.00, 0.004, 0.000],
                    [1.00, brim, -0.014],
                    [1.00, brim + 0.004, -0.010],
                    [1.00, brim, -0.006],
                    [1.00, 0.020, 0.006],
                    [1.00, 0.004, 0.012],
                    [0.97, 0.002, 0.050],
                    [0.84, 0., 0.092],
                    [0.45, 0., 0.106],
                    [0., 0., 0.108],
                ],
                |a, t| {
                    // The brim waves, and that of a felt hat is turned up at
                    // the back.
                    let out = ramp(t) * ramp((4.6 - t) / 0.8);
                    let up = if straw {
                        0.006 * (a * 3. + 0.6).sin()
                    } else {
                        0.050 * ramp((-a.cos() - 0.05) / 0.9) + 0.004 * (a * 2.).sin()
                    };
                    Vec3::Y * (out * up)
                },
                |a, t| {
                    let ring = if straw {
                        0.90 + 0.10 * (t * 17.).sin() * (0.7 + 0.3 * (a * 60.).sin())
                    } else {
                        0.96 + 0.04 * (a * 6. + t).sin()
                    };
                    let band = ramp((t - 5.0) / 0.12) * ramp((5.7 - t) / 0.12);
                    (dye * ring).lerp(if straw { d.main } else { d.leather }, band)
                },
            );
        }
        Hat::Fur | Hat::Antlers => {
            head.turned(
                m,
                wool,
                &[
                    [0.98, -0.006, -0.026],
                    [1.00, 0.020, -0.028],
                    [1.00, 0.034, -0.004],
                    [1.00, 0.030, 0.026],
                    [1.00, 0.006, 0.042],
                    [0.88, 0.002, 0.078],
                    [0.50, 0., 0.106],
                    [0., 0., 0.113],
                ],
                |a, t| {
                    // Tufts of it stand off, finer on the crown.
                    let much = if t < 4. { 0.0042 } else { 0.0020 };
                    let tuft = (a * 29. + 3. * (t * 2.3).sin()).sin() * (t * 7.3 + a * 5.).sin();
                    Vec3::new(a.sin(), 0.3, a.cos()) * (much * tuft * ramp(7. - t))
                },
                |a, t| {
                    let tuft = (a * 29. + 3. * (t * 2.3).sin()).sin() * (t * 7.3 + a * 5.).sin();
                    let crown = if hide || hat == Hat::Antlers {
                        0.82
                    } else {
                        0.62
                    };
                    fur * (0.92 + 0.26 * tuft) * if t < 4. { 1. } else { crown }
                },
            );
            if hat == Hat::Antlers {
                let horn = |t: f32| tone(0x8d7655).lerp(tone(0xe2d3b2), ramp((t - 0.45) / 0.5));
                for side in [-1., 1.] {
                    let at = |x: f32, y: f32, z: f32| {
                        Vec3::new(side * x, head.top + y, head.centre.z + z)
                    };
                    let main = [
                        at(0.045, 0.005, 0.02),
                        at(0.085, 0.080, 0.00),
                        at(0.150, 0.150, -0.03),
                        at(0.165, 0.235, -0.01),
                        at(0.130, 0.310, 0.03),
                    ];
                    stem(m, leather, &main, 22, |t| 0.0098 * (1. - 0.82 * t), horn);
                    for (from, to, bow) in [
                        (
                            at(0.074, 0.060, 0.005),
                            at(0.090, 0.130, 0.105),
                            at(0.080, 0.080, 0.065),
                        ),
                        (
                            at(0.147, 0.145, -0.028),
                            at(0.225, 0.215, 0.035),
                            at(0.200, 0.160, 0.005),
                        ),
                        (
                            at(0.166, 0.225, -0.012),
                            at(0.215, 0.310, -0.04),
                            at(0.205, 0.255, -0.03),
                        ),
                    ] {
                        stem(
                            m,
                            leather,
                            &[from, bow, to],
                            10,
                            |t| 0.0068 * (1. - 0.85 * t),
                            |t| horn(0.3 + 0.7 * t),
                        );
                    }
                }
            }
        }
        Hat::Hennin => {
            let tip = head.centre + Vec3::new(0., 0.300, -0.265);
            let gold = tone(0xe0b552);
            sheet(
                m,
                [60, 24],
                Fabric::Brocade.woven(Motif::Gold, 0.),
                |u, v| {
                    let a = TAU * u;
                    let behind = ramp((0.5 - 0.5 * a.cos()) * 1.1);
                    let base = head.over(dir(a, 0.80 + 0.62 * behind), 0.022);
                    // Rounded over the edge, straight up to the tip.
                    let t = ramp(v / 0.05) * 0.03 + 0.97 * v;
                    let p = base.lerp(tip + Vec3::new(0.013 * a.sin(), 0., 0.013 * a.cos()), t);
                    let edge = ramp((0.075 - v) / 0.01);
                    (p, d.main.lerp(gold, edge), 1.)
                },
            );
            // A thin cloth from the tip down the back.
            let dye = white;
            sheet(m, [16, 26], linen, |u, v| {
                let x = 2. * u - 1.;
                let wide = 0.012 + 0.150 * v.powf(0.8);
                let fold = (x * 8. + 2. * v).sin();
                let p = Vec3::new(
                    x * wide,
                    tip.y + 0.008 + 0.03 * (PI * v).sin() - 0.500 * v.powf(1.25),
                    tip.z - 0.055 * (PI * v).sin() + 0.075 * v - 0.030 * v * x * x
                        + 0.010 * fold * v,
                );
                let left = (0.5 * (1. - v)).min(wide * (1. - x.abs()));
                (p, dye * (0.90 + 0.10 * fold), left)
            });
        }
        Hat::Kettle => {
            let steel = tone(0x646b74);
            head.turned(
                m,
                shine,
                &[
                    [1.00, 0.002, -0.004],
                    [1.00, 0.060, -0.032],
                    [1.00, 0.064, -0.029],
                    [1.00, 0.060, -0.025],
                    [1.00, 0.016, 0.000],
                    [1.00, 0.003, 0.010],
                    [0.94, 0.002, 0.056],
                    [0.70, 0., 0.094],
                    [0.32, 0., 0.112],
                    [0., 0., 0.117],
                ],
                |a, t| {
                    // A ridge over the top, from the front to the back.
                    let on = ramp((t - 6.) / 1.);
                    Vec3::Y * (0.005 * on * bell(a.sin() / 0.12) * ramp((9. - t) / 1.))
                },
                |a, t| {
                    let rim = bell((t - 2.) / 0.6);
                    let rivet = bell((t - 5.4) / 0.10) * bell(((a * 9. / PI).fract() - 0.5) / 0.10);
                    steel * (1. + 0.35 * rim) * (1. + 0.7 * rivet)
                },
            );
        }
        _ => {}
    }
    head.carry(m, first);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever is put on a head lies outside of it and is in one piece.
    #[test]
    fn every_hat_fits_every_head() {
        let engine = preview_engine(true);
        let all = profile::generate(engine.world(), profile::SEED);
        for who in [0, 1] {
            let mut p = all[&direct::actor(who)];
            let skin = Part::Face.geometry(p);
            let s = Skin::new(&skin, p.broad);
            for era in [
                chronicles_mind::era::Era::Paleolithic,
                chronicles_mind::era::Era::Classical,
                chronicles_mind::era::Era::Medieval,
            ] {
                p.era = era;
                let d = Dyes::of(p);
                for (hat, name) in profile::HATS {
                    p.sliders[profile::HEADWEAR] = profile::hat_slot(hat);
                    let mut m = Paint::default();
                    put(&s, &mut m, p, &d);
                    assert_eq!(m.xyz.len(), m.blend.len(), "{name}");
                    assert_eq!(m.xyz.len(), m.plain.len(), "{name}");
                    assert_eq!(m.xyz.is_empty(), matches!(worn(p), Hat::Bare), "{name}");
                    assert!(m.xyz.len() < 11_000, "{name}: {}", m.xyz.len());
                    let top = s.at.iter().map(|a| a.y).fold(0., f32::max);
                    for v in &m.xyz {
                        assert!(v.iter().all(|x| x.is_finite()), "{name}");
                        let off = Vec3::from(*v) - Vec3::new(0., top - 0.1, 0.);
                        assert!(off.length() < 0.62, "{name}: {off}");
                    }
                    if cover(p) != Cover::Open {
                        // Seen from above no skull comes through it.
                        let high = m.xyz.iter().map(|v| v[1]).fold(0., f32::max);
                        assert!(high > top + 0.012, "{name}: {high} over {top}");
                    }
                }
            }
        }
    }
}
