//! What people wear, cut and sewn as cloth of its own.
//!
//! A garment is cut out of the finished skin along its own hems, is let out
//! from it, drawn taut where a body falls in and laid in folds where it
//! hangs. It keeps the bones of the skin under it, so it moves with it. What
//! lies under it is not drawn at all: dressed people cost no more triangles
//! than bare ones.
use super::*;
use crate::cloth::{Fabric, Motif};
use chronicles_motion::{bone, skin};
use face::ramp;
use std::collections::HashMap;

#[path = "wear/robe.rs"]
mod robe;
use robe::Robe;
#[path = "wear/cloak.rs"]
mod cloak;
#[path = "wear/hat.rs"]
pub(super) mod hat;
#[path = "wear/jewel.rs"]
mod jewel;
pub(super) use cloak::hung;
use jewel::{ahead, disc, stone};

/// A set of clothes. Which one somebody wears is settled at birth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Outfit {
    /// A sleeveless dress to the calf with a sash and a lace hem.
    Dress,
    /// A blouse with short sleeves, braces and a short pleated skirt.
    Pleats,
    /// A top that is tied at the neck and a skirt in three tiers.
    Tiers,
    /// An open shirt with rolled sleeves.
    Shirt,
    /// A knitted top without sleeves.
    Vest,
    /// A patterned tunic with a standing collar.
    Tunic,
    /// A short knitted top that leaves the belly bare, and jeans.
    Short,
    /// An open waistcoat over the bare chest, and jeans.
    Open,
    /// Paleolithic one-shoulder draped animal-hide tunic & hide wrap skirt.
    PeltWrap,
    /// Paleolithic laced deerskin halter-tunic & fringed hide skirt.
    HideTunic,
    /// Paleolithic diagonal beast-fur shoulder shawl & rugged rawhide wrap.
    FurShawl,
    /// Paleolithic sleeveless fur-trimmed rawhide vest & shin-wrapped leggings.
    HunterHide,
    /// A gown or a tunic of the classical or the medieval age.
    Robe(Robe),
}

impl Outfit {
    pub fn of(p: Profile) -> Self {
        let own = Self::cut(p);
        let chosen = |field| p.piece(field).is_some();
        let robe = match own {
            Self::Robe(robe) => robe,
            // Other sleeves or another cloth need another cut of the same.
            _ if chosen(profile::SLEEVES)
                || chosen(profile::PATTERN)
                || matches!(p.piece(profile::OVER), Some(13 | 15))
                || chosen(profile::SKIRT) && !own.falls() =>
            {
                Robe::like(own)
            }
            _ => return own,
        };
        Self::Robe(robe.altered(p))
    }

    /// The set of clothes itself, before anything about it is changed.
    fn cut(p: Profile) -> Self {
        // The studio chooses among all of them.
        let pick = p.set().unwrap_or(usize::from(p.cloth) % 3);
        if pick >= 4 && p.noble == 0 && p.arms == 0 {
            return Self::Robe(Robe::more(p.era, p.broad, pick - 4).adorned(p));
        }
        let pick = pick % 4;
        if p.era == chronicles_mind::era::Era::Paleolithic {
            let all = if p.broad {
                [
                    Self::FurShawl,
                    Self::HunterHide,
                    Self::PeltWrap,
                    Self::HideTunic,
                ]
            } else {
                [
                    Self::PeltWrap,
                    Self::HideTunic,
                    Self::FurShawl,
                    Self::HunterHide,
                ]
            };
            return all[pick];
        }
        if let Some(robe) = Robe::court(p).or_else(|| Robe::arms(p)) {
            return Self::Robe(robe.adorned(p));
        }
        if let Some(robe) = Robe::of(p.era, p.broad, pick) {
            return Self::Robe(robe.adorned(p));
        }
        let all = if p.broad {
            [Self::Shirt, Self::Vest, Self::Tunic, Self::Open]
        } else {
            [Self::Dress, Self::Pleats, Self::Tiers, Self::Short]
        };
        all[pick]
    }

    /// Fraction of one layer of still, dry air protected by the garment.
    pub(super) fn insulation(self, p: Profile) -> f32 {
        if cloak::worn(p) {
            return 1.;
        }
        let base: f32 = match self {
            Self::HunterHide | Self::Tunic | Self::Tiers => 1.,
            Self::HideTunic | Self::PeltWrap | Self::Vest | Self::Dress => 0.5,
            Self::Robe(robe) => return robe.insulation(),
            _ => 0.,
        };
        if p.piece(profile::OVER).is_some() {
            base.max(Robe::like(self).altered(p).insulation())
        } else {
            base
        }
    }

    /// Whether what it consists of hangs from the waist.
    fn falls(self) -> bool {
        matches!(
            self,
            Self::Dress
                | Self::Pleats
                | Self::Tiers
                | Self::PeltWrap
                | Self::HideTunic
                | Self::FurShawl
                | Self::Robe(_)
        )
    }

    /// Jeans that sit on the hips, under a bare belly.
    fn bare(self) -> bool {
        matches!(self, Self::Short | Self::Open)
    }

    fn is_prehistoric(self) -> bool {
        matches!(
            self,
            Self::PeltWrap | Self::HideTunic | Self::FurShawl | Self::HunterHide
        )
    }

    /// Low shoes, held by a thong.
    fn thonged(self) -> bool {
        self.is_prehistoric() || matches!(self, Self::Robe(robe) if !robe.boots())
    }
}

fn falls(p: Profile) -> bool {
    Outfit::of(p).falls()
}

/// Whether anything they wear hangs from the waist, a skirt or a cloak.
pub(super) fn skirted(p: Profile) -> bool {
    falls(p) || cloak::worn(p)
}

/// The lower edge of the short top.
const HEM: f32 = 1.172;

/// How far `at` is inside the opening of the waistcoat, which widens over the
/// belly.
fn opening(at: &At) -> f32 {
    if at.p.z < 0.02 {
        return -1.;
    }
    let half = 0.047 + 0.20 * (1.235 - at.y).max(0.);
    (half - at.x) * 0.95
}

/// A place on the skin at rest.
struct At {
    p: Vec3,
    n: Vec3,
    arm: f32,
    /// Across the body, whichever side it is on.
    x: f32,
    y: f32,
}

fn bell(v: f32) -> f32 {
    (-v * v).exp()
}

/// How far `at` is out of the opening for the neck: `wide` to each side at
/// its top, and down to `front` and `back`.
fn neckline(at: &At, wide: f32, front: f32, back: f32) -> f32 {
    const TOP: f32 = 1.475;
    let low = back + (front - back) * ramp((at.p.z + 0.055) / 0.09);
    let deep = TOP - low;
    let (a, b) = (at.x / wide, (TOP - at.y).max(0.) / deep);
    let q = (a.powf(2.4) + b.powf(2.4)).powf(1. / 2.4);
    (q - 1.) * wide.min(deep)
}

/// How far `at` is inside an armhole that leaves `share` of the shoulder.
fn armhole(at: &At, share: f32) -> f32 {
    (share - at.arm) * 0.105
}

/// Unevenness of cloth, -1 to 1, a hand wide.
fn wave(p: Vec3, seed: f32) -> f32 {
    ((p.x * 31. + 2.1 * (p.y * 17. + seed).sin()).sin()
        + (p.y * 23. + 1.7 * (p.z * 29. + 2. * seed).sin()).sin()
        + (p.z * 37. + 2.3 * (p.x * 19. - seed).sin()).sin())
        / 3.
}

/// Folds round an elbow, a knee or an ankle: `y` in metres along the limb.
fn rings(p: Vec3, y: f32, tight: f32) -> f32 {
    let lean = 0.7 * (p.z * 42. + p.x * 18.).sin() + 0.5 * wave(p, 3.);
    let s = (y * tight + lean).sin();
    s - 0.35 * s * s
}

/// One piece of clothing.
struct Cut<'a> {
    /// Metres inside its edge. It is cloth where this is over nothing.
    on: &'a dyn Fn(&At) -> f32,
    /// How far it lies off the skin.
    ease: &'a dyn Fn(&At) -> f32,
    /// How hard it is drawn over what falls in.
    taut: usize,
    dye: &'a dyn Fn(&At) -> Vec3,
    code: f32,
    /// How far its edge is turned in.
    thick: f32,
}

/// The skin somebody dresses.
struct Skin<'a> {
    m: &'a Paint,
    at: Vec<At>,
    /// The points next to each, one after another, and where those of each
    /// begin.
    near: Vec<u32>,
    begin: Vec<u32>,
    /// The way out for cloth, which does not follow every fold of the skin.
    out: Vec<Vec3>,
    /// How open to the light each of them is.
    open: &'static [f32],
}

impl<'a> Skin<'a> {
    fn new(m: &'a Paint, broad: bool) -> Self {
        let n = m.arm.len();
        let at: Vec<At> = (0..n)
            .map(|i| {
                let p = Vec3::from(m.xyz[i]);
                At {
                    p,
                    n: m.normals[i].into(),
                    arm: m.arm[i],
                    x: p.x.abs(),
                    y: p.y,
                }
            })
            .collect();
        let whole = || {
            let all = m.indices.chunks_exact(3);
            all.filter(|t| t.iter().all(|&i| (i as usize) < n))
        };
        let mut begin = vec![0; n + 1];
        for &i in whole().flatten() {
            begin[i as usize + 1] += 1;
        }
        for i in 0..n {
            begin[i + 1] += begin[i];
        }
        let mut next = begin.clone();
        let mut near = vec![0; begin[n] as usize];
        for t in whole() {
            for k in 0..3 {
                let at = &mut next[t[k] as usize];
                near[*at as usize] = t[(k + 1) % 3];
                *at += 1;
            }
        }
        // No cloth is sewn to the head, the hands or the feet.
        let dressed: Vec<usize> = (0..n)
            .filter(|&i| {
                let low = if m.arm[i] > 0.5 { 0.84 } else { 0.10 };
                (low..1.51).contains(&at[i].y) && begin[i] < begin[i + 1]
            })
            .collect();
        let mut out: Vec<Vec3> = at.iter().map(|a| a.n).collect();
        let mut was = out.clone();
        for _ in 0..14 {
            was.copy_from_slice(&out);
            for &i in &dressed {
                let near = &near[begin[i] as usize..begin[i + 1] as usize];
                let sum = near.iter().map(|&j| was[j as usize]).sum::<Vec3>();
                let mean = sum / near.len() as f32;
                // Where the skin folds, as in the armpit, it stays as it is.
                let same = ramp((mean.dot(at[i].n) - 0.90) / 0.08);
                out[i] = was[i].lerp(mean, 0.7 * same).normalize_or(at[i].n);
            }
        }
        Self {
            m,
            at,
            near,
            begin,
            out,
            open: &face::openness(broad).skin,
        }
    }

    fn beside(&self, i: usize) -> &[u32] {
        &self.near[self.begin[i] as usize..self.begin[i + 1] as usize]
    }

    fn sew(&self, out: &mut Paint, cut: &Cut) {
        const FAR: f32 = -1.;
        let n = self.at.len();
        let on: Vec<f32> = self
            .at
            .iter()
            .map(|a| if a.y > 1.50 { FAR } else { (cut.on)(a) })
            .collect();
        // What is cloth, and a border of what is not for the cloth to hold
        // on to while it is drawn taut.
        let used: Vec<bool> = (0..n).map(|i| on[i] > -0.05).collect();
        let ease: Vec<f32> = (0..n)
            .map(|i| if used[i] { (cut.ease)(&self.at[i]) } else { 0. })
            .collect();
        // It is drawn taut across the skin and never along it: sideways the
        // points would crowd where they are close and leave a crease there.
        // It starts close to the skin and only ever comes off it, over what
        // is hollow, so that it does not matter how fine the skin is.
        let least: Vec<f32> = ease.iter().map(|e| 0.8 * e).collect();
        let mut off = least.clone();
        let lay = |i: usize, off: f32| self.at[i].p + self.out[i] * off;
        let mut lies: Vec<Vec3> = (0..n).map(|i| lay(i, off[i])).collect();
        let held: Vec<usize> = (0..n)
            .filter(|&i| used[i] && !self.beside(i).is_empty())
            .collect();
        for _ in 0..cut.taut {
            for &i in &held {
                let near = self.beside(i);
                let mean = near.iter().map(|&j| lies[j as usize]).sum::<Vec3>() / near.len() as f32;
                let out = (mean - lies[i]).dot(self.out[i]);
                off[i] = (off[i] + 0.62 * out).max(least[i]);
            }
            for &i in &held {
                lies[i] = lay(i, off[i]);
            }
        }
        // Along its edge it is cut clean through the triangles.
        let first = out.xyz.len();
        let mut kept: HashMap<(u32, u32), u32> = HashMap::new();
        let mut from: Vec<(u32, f32)> = Vec::new();
        let mut rim: Vec<(u32, u32)> = Vec::new();
        let mut corners: Vec<u32> = Vec::new();
        let mut add = |out: &mut Paint, a: u32, b: u32| -> u32 {
            let key = (a.min(b), a.max(b));
            *kept.entry(key).or_insert_with(|| {
                let (i, j) = (key.0 as usize, key.1 as usize);
                let t = if i == j { 0. } else { on[i] / (on[i] - on[j]) };
                let nearer = if t < 0.5 { i } else { j };
                out.xyz.push(lies[i].lerp(lies[j], t).to_array());
                out.normals
                    .push(self.at[i].n.lerp(self.at[j].n, t).normalize().to_array());
                out.blend.push(self.m.blend[nearer]);
                let (a, b) = (&self.at[i], &self.at[j]);
                let place = At {
                    p: a.p.lerp(b.p, t),
                    n: a.n.lerp(b.n, t).normalize(),
                    arm: a.arm + (b.arm - a.arm) * t,
                    x: a.x + (b.x - a.x) * t,
                    y: a.y + (b.y - a.y) * t,
                };
                let open = self.open[i] + (self.open[j] - self.open[i]) * t;
                out.colors
                    .push(face::tint((cut.dye)(&place), open).extend(1.).to_array());
                let [uv, plain] = threads(place.p, place.n, cut.code);
                out.uv.push(uv);
                out.plain.push(plain);
                from.push((nearer as u32, if i == j { on[i] } else { 0. }));
                (out.xyz.len() - 1) as u32
            })
        };
        for t in self.m.indices.chunks_exact(3) {
            if t.iter().any(|&i| i as usize >= n) {
                continue;
            }
            let inside = [0, 1, 2].map(|k| on[t[k] as usize] > 0.);
            if !inside.contains(&true) {
                continue;
            }
            let mut ring = Vec::with_capacity(4);
            let mut edge = Vec::with_capacity(2);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if inside[k] {
                    ring.push(add(out, a, a));
                }
                if inside[k] != inside[(k + 1) % 3] {
                    let i = add(out, a, b);
                    ring.push(i);
                    edge.push((i, inside[k]));
                }
            }
            for k in 1..ring.len() - 1 {
                corners.extend([ring[0], ring[k], ring[k + 1]]);
            }
            if let [(a, leaves), (b, _)] = edge[..] {
                rim.push(if leaves { (a, b) } else { (b, a) });
            }
        }
        // How far each point is from the hem, along the cloth.
        let edge: Vec<Vec3> = {
            let mut all: Vec<u32> = rim.iter().flat_map(|&(a, b)| [a, b]).collect();
            all.sort_unstable();
            all.dedup();
            all.iter()
                .map(|&i| Vec3::from(out.xyz[i as usize]))
                .collect()
        };
        for (k, &(_, on)) in from.iter().enumerate() {
            let i = first + k;
            let far = if on > 0.06 {
                on
            } else {
                let p = Vec3::from(out.xyz[i]);
                edge.iter()
                    .map(|e| e.distance_squared(p))
                    .fold(1., f32::min)
                    .sqrt()
            };
            out.colors[i][3] = far;
        }
        // The light on it is that of the cloth and not of the skin.
        let mut sums = vec![Vec3::ZERO; out.xyz.len() - first];
        for t in corners.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(out.xyz[i as usize]));
            let area = (b - a).cross(c - a);
            for &i in t {
                sums[i as usize - first] += area;
            }
        }
        for (k, s) in sums.into_iter().enumerate() {
            if let Some(n) = s.try_normalize() {
                out.normals[first + k] = n.to_array();
            }
        }
        out.indices.extend(corners);
        // Turned in at the edge, down to the skin, so that nobody looks in
        // under it.
        let mut turned: HashMap<u32, u32> = HashMap::new();
        for (a, b) in rim {
            let [c, d] = [a, b].map(|i| {
                *turned.entry(i).or_insert_with(|| {
                    let k = i as usize;
                    let skin = &self.at[from[k - first].0 as usize];
                    let p = Vec3::from(out.xyz[k]);
                    let off = (p - skin.p).dot(skin.n).max(0.);
                    let deep = (off + 0.001).min(cut.thick);
                    out.xyz.push((p - skin.n * deep).to_array());
                    out.normals.push(out.normals[k]);
                    out.blend.push(out.blend[k]);
                    let [r, g, b, _] = out.colors[k];
                    out.colors.push([0.62 * r, 0.62 * g, 0.62 * b, 0.]);
                    out.uv.push(out.uv[k]);
                    out.plain.push(out.plain[k]);
                    (out.xyz.len() - 1) as u32
                })
            });
            out.indices.extend([a, d, b, a, c, d]);
        }
    }

    /// Where the edge of an opening for the neck lies, seen from the axis at
    /// `(0, z)` in the direction `a`: 0 is ahead, a quarter turn is `+X`. How
    /// far out it is, and how high. `inside` is how far down the cloth.
    fn edge(&self, z: f32, neck: [f32; 3], inside: f32) -> impl Fn(f32) -> (f32, f32) + use<> {
        let near: Vec<(f32, Vec3)> = self
            .at
            .iter()
            .filter(|v| v.y > 1.36 && v.y < 1.475)
            .filter_map(|v| {
                let off = neckline(v, neck[0], neck[1], neck[2]) - inside;
                let (x, z) = (v.p.x, v.p.z - z);
                (off.abs() <= 0.02).then(|| {
                    (
                        x.atan2(z),
                        Vec3::new(x.hypot(z), v.y, 1.) * bell(off / 0.005),
                    )
                })
            })
            .collect();
        move |a| {
            let mut sum = Vec3::ZERO;
            for &(turn, at) in &near {
                sum += at * bell(chronicles_motion::math::turn(a, turn) / 0.14);
            }
            (sum.x / sum.z.max(1e-6), sum.y / sum.z.max(1e-6))
        }
    }
}

/// Where the threads of a point lie: its place at rest, which way the skin
/// faces there and what it is cut from.
pub(super) fn threads(p: Vec3, n: Vec3, code: f32) -> [[f32; 2]; 2] {
    let side = n.x.abs() / (n.x.abs() + n.z.abs()).max(1e-4);
    // With room on both sides: where a triangle is smaller than a pixel what
    // the shader gets lies a little outside of it.
    [[p.x, p.y], [p.z, code + 0.2 + 0.6 * side]]
}

/// A sheet of cloth sewn by itself. `sample` gives a point `(u, v)` of it,
/// its colour and how far it is from the hem.
pub(super) fn sheet(
    m: &mut Paint,
    [nx, ny]: [usize; 2],
    code: f32,
    sample: impl Fn(f32, f32) -> (Vec3, Vec3, f32),
) {
    let first = m.xyz.len();
    face::patch(m, Surface::Linen, nx, ny, |u, v| {
        let (p, c, _) = sample(u, v);
        (p, c)
    });
    for i in first..m.xyz.len() {
        let k = i - first;
        let (u, v) = (
            (k % (nx + 1)) as f32 / nx as f32,
            (k / (nx + 1)) as f32 / ny as f32,
        );
        m.colors[i][3] = sample(u, v).2;
        let [uv, plain] = threads(m.xyz[i].into(), m.normals[i].into(), code);
        m.uv[i] = uv;
        m.plain.push(plain);
    }
}

/// Colours that go together, by what somebody was born to like.
struct Dyes {
    main: Vec3,
    light: Vec3,
    dark: Vec3,
    leather: Vec3,
}

/// The colour that is seen most of what they wear.
pub(super) fn cloth(p: Profile) -> Vec3 {
    Dyes::of(p).main
}

impl Dyes {
    fn of(p: Profile) -> Self {
        let mut all = Self::born(p);
        if let Some(mix) = p.dyed(profile::Dye::Clothes) {
            all.main = mixed(p, profile::Dye::Clothes, mix);
        }
        all
    }

    fn born(p: Profile) -> Self {
        if p.era == chronicles_mind::era::Era::Paleolithic {
            let [main, light, dark] = [
                // Buckskin/rawhide, burnt ochre, wolf grey-brown, dark mammoth fur, pale tanned hide.
                [0x9c7248, 0xd1b38a, 0x4b321e],
                [0x8f4e2a, 0xc79564, 0x3f2416],
                [0x6f6253, 0xb8a894, 0x2f2923],
                [0x594230, 0xa88a6a, 0x2a1d14],
                [0xb28b5e, 0xdcc6a3, 0x563d28],
            ][p.dye_lot()]
            .map(tone);
            let leather = Palette::new(p).leather * Vec3::new(0.76, 0.68, 0.56);
            return Self {
                main,
                light,
                dark,
                leather,
            };
        }
        let modern = [
            // Rose, ivory and plum; sage; wine; dusk blue; honey.
            [0xd9a3a0, 0xefe4d8, 0x5a3c46],
            [0xa9b79b, 0xf0ead9, 0x3a463c],
            [0xb0575c, 0xf1e6da, 0x33272d],
            [0x8fa6c4, 0xeceae6, 0x2c3344],
            [0xd4b07c, 0xf3e9d6, 0x4a382a],
        ];
        let robed = robe::aged(p.era);
        let all = match p.noble {
            1.. if robed => robe::COURT,
            _ if robed => Robe::dyes(p.era),
            _ => modern,
        };
        // Purple is for the crown alone.
        let which = if p.noble > 1 && robed { 0 } else { p.dye_lot() };
        let [main, light, dark] = if robed && p.arms > 0 && p.noble == 0 {
            // One colour for all of them, so that everybody knows whose they are.
            {
                let [dye, linen, mail] = robe::ARMS[usize::from(p.arms > 4)];
                // In the Middle Ages the colour goes over the mail.
                if p.era == chronicles_mind::era::Era::Medieval {
                    [mail, linen, dye]
                } else {
                    [dye, linen, mail]
                }
                .map(tone)
            }
        } else {
            all[which].map(tone)
        };
        // Men wear the same colours deeper.
        let main = if p.broad && !robed {
            [0x6d3a40, 0x55634a, 0x742c33, 0x3d5575, 0x8f6a38].map(tone)[p.dye_lot()]
        } else {
            main
        };
        let leather = Palette::new(p).leather;
        Self {
            main,
            light,
            dark,
            leather,
        }
    }
}

/// Everything that is cut to the body, and the boots.
pub(super) fn dress(p: Profile, skin: &Paint) -> Paint {
    let mut m = Paint::default();
    let s = Skin::new(skin, p.broad);
    let d = Dyes::of(p);
    let outfit = Outfit::of(p);
    // Just under what is tied round the waist.
    let low = tie(p) - 0.006;
    let snug = |_: &At| 0.0035;
    let one = |c: Vec3| move |_: &At| c;
    let code = |f: Fabric| f.code(f, 0.);
    match outfit {
        Outfit::Robe(robe) => robe.sew(&s, &mut m, p, &d, low),
        Outfit::Dress => {
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        neckline(a, 0.079, 1.318, 1.385)
                            .min(armhole(a, 0.26))
                            .min(a.y - low)
                    },
                    ease: &|a| 0.0038 + 0.0022 * bell((a.y - 1.13) / 0.05) * wave(a.p, 1.).max(0.),
                    taut: 26,
                    dye: &|a| {
                        // Gathered under the bust and at the waist.
                        let tuck = (a.p.x * 330. + 1.2 * wave(a.p, 5.)).sin();
                        let at = bell((a.y - 1.205) / 0.022) + bell((a.y - 1.082) / 0.030);
                        d.main * (1. - 0.05 * at.min(1.) * (1. + tuck))
                    },
                    code: Fabric::Satin.code(Fabric::Lace, 0.008),
                    thick: 0.004,
                },
            );
            shorts(&s, &mut m, d.light * 0.7);
            // Buttons down the front.
            for i in 0..7 {
                let y = 1.292 - (1.262 - low) / 6. * i as f32;
                button(&s, &mut m, y, 0.0052, 0.0060, d.light);
            }
        }
        Outfit::Pleats => {
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let hem = if a.arm > 0.5 {
                            a.y - 1.232 + 0.05 * (a.x - 0.18)
                        } else {
                            a.y - low
                        };
                        neckline(a, 0.071, 1.372, 1.424).min(hem)
                    },
                    ease: &|a| {
                        // A sleeve gathered at the shoulder and at its band.
                        let sleeve = ramp((a.arm - 0.25) / 0.5);
                        let full = ramp((a.y - 1.236) / 0.030) * ramp((1.405 - a.y) / 0.03);
                        let gather = 1. + 0.22 * (a.p.z * 210. + a.p.x * 90.).sin() * full;
                        let blouse = bell((a.y - low - 0.065) / 0.030) * (1. - sleeve);
                        0.0045
                            + 0.0105 * sleeve * full * gather
                            + blouse * (0.0050 + 0.0035 * wave(a.p, 2.))
                    },
                    taut: 26,
                    dye: &|a| {
                        let placket = bell(a.x / 0.0009) * ramp(a.p.z / 0.04);
                        d.light * (1. - 0.16 * placket)
                    },
                    code: code(Fabric::Cotton),
                    thick: 0.007,
                },
            );
            for i in 0..5 {
                button(&s, &mut m, 1.345 - 0.041 * i as f32, 0.0042, 0.0062, d.dark);
            }
            // Braces, crossed behind.
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let up = ramp((a.y - 1.05) / 0.36);
                        let way = if a.p.z > -0.01 {
                            0.060 + 0.018 * up
                        } else {
                            0.012 + 0.068 * ramp((a.y - 1.10) / 0.30)
                        };
                        (0.0125 - (a.x - way).abs())
                            .min(a.y - low)
                            .min(armhole(a, 0.5))
                    },
                    ease: &|a| 0.0095 + 0.004 * bell((a.y - low - 0.065) / 0.035),
                    taut: 24,
                    dye: &one(d.dark),
                    code: code(Fabric::Leather),
                    thick: 0.003,
                },
            );
            shorts(&s, &mut m, d.dark);
            socks(&s, &mut m, 0.560, d.dark * 0.8);
        }
        Outfit::Tiers => {
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let up = ((a.y - 1.262) / 0.150).clamp(0., 1.);
                        let front = (0.142 - 0.098 * up.powf(0.80) - a.x) * 0.8;
                        // It ends under the band round the neck.
                        let front = front.min(neckline(a, 0.066, 1.400, 1.440) - 0.004);
                        let back = 1.236 - a.y;
                        let t = ramp((a.p.z + 0.030) / 0.045);
                        (back + (front - back) * t)
                            .min(armhole(a, 0.30))
                            .min(a.y - low)
                    },
                    ease: &snug,
                    taut: 26,
                    dye: &|a| d.main * (1. - 0.10 * bell((a.y - 1.205) / 0.012)),
                    code: Fabric::Knit.code(Fabric::Cotton, 0.012),
                    thick: 0.004,
                },
            );
            // The band it is tied with.
            band(&s, &mut m, d.main * 0.85, code(Fabric::Satin));
            shorts(&s, &mut m, d.dark);
        }
        Outfit::Shirt | Outfit::Tunic => {
            let open = outfit == Outfit::Shirt;
            let sleeve = if open { 1.020 } else { 0.872 };
            let (dye, fabric) = if open {
                (d.light, Fabric::Cotton)
            } else {
                (Palette::new(p).coat, Fabric::Brocade)
            };
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let hem = if a.arm > 0.5 {
                            a.y - sleeve
                        } else {
                            a.y - 1.043
                        };
                        let neck = if open {
                            // Two buttons undone.
                            let v = (a.x - (a.y - 1.262) * 0.42) * 0.92;
                            let v = if a.p.z > 0.02 { v } else { 1. };
                            neckline(a, 0.070, 1.392, 1.432).min(v)
                        } else {
                            neckline(a, 0.062, 1.408, 1.440)
                        };
                        neck.min(hem)
                    },
                    ease: &|a| loose(a, sleeve),
                    taut: 9,
                    dye: &|a| {
                        let placket = bell((a.x - 0.013) / 0.0011) * ramp(a.p.z / 0.04);
                        dye * (1. - 0.13 * placket * (1. - ramp(a.arm / 0.2)))
                    },
                    code: code(fabric),
                    thick: 0.009,
                },
            );
            if open {
                // The sleeves are rolled up.
                s.sew(
                    &mut m,
                    &Cut {
                        on: &|a| {
                            if a.arm > 0.5 {
                                0.021 - (a.y - sleeve - 0.016).abs()
                            } else {
                                -1.
                            }
                        },
                        ease: &|a| 0.0135 + 0.002 * bell((a.y - sleeve - 0.016) / 0.008),
                        taut: 4,
                        dye: &one(dye * 0.95),
                        code: code(fabric),
                        thick: 0.013,
                    },
                );
            }
            collar(&s, &mut m, open, dye, code(fabric));
            for i in 0..if open { 5 } else { 8 } {
                let top = if open { 1.250 } else { 1.385 };
                button(&s, &mut m, top - 0.043 * i as f32, 0.0046, 0.0095, d.dark);
            }
            trousers(&s, &mut m, p, d.dark, Fabric::Wool);
        }
        Outfit::Vest => {
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        neckline(a, 0.092, 1.338, 1.405)
                            .min(armhole(a, 0.31))
                            .min(a.y - 1.043)
                    },
                    ease: &|a| 0.0036 + 0.004 * bell((a.y - 1.10) / 0.035) * wave(a.p, 4.).max(0.),
                    taut: 14,
                    dye: &one(d.dark),
                    code: code(Fabric::Knit),
                    thick: 0.004,
                },
            );
            trousers(&s, &mut m, p, d.leather * 1.15, Fabric::Cotton);
        }
        Outfit::Short => {
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let hem = if a.arm > 0.5 {
                            a.y - 1.262
                        } else {
                            // A little shorter in front.
                            a.y - HEM - 0.010 * ramp(a.p.z / 0.06)
                        };
                        neckline(a, 0.092, 1.334, 1.392).min(hem)
                    },
                    ease: &|a| {
                        // Drawn together under the bust.
                        let tuck = (a.p.x * 160. + 1.4 * wave(a.p, 5.)).sin();
                        0.0036 + 0.0013 * bell((a.y - 1.198) / 0.016) * tuck.max(0.)
                    },
                    taut: 26,
                    dye: &|a| d.light * (1. - 0.07 * bell((a.y - HEM - 0.020) / 0.003)),
                    code: Fabric::Cotton.code(Fabric::Knit, 0.012),
                    thick: 0.004,
                },
            );
            trousers(&s, &mut m, p, tone(DENIM), Fabric::Cotton);
        }
        Outfit::Open => {
            let dye = Palette::new(p).coat;
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        neckline(a, 0.074, 1.395, 1.424)
                            .min(armhole(a, 0.30))
                            .min(a.y - 1.082)
                            .min(-opening(a))
                    },
                    ease: &|a| 0.0085 + 0.0025 * wave(a.p, 2.) + 0.004 * bell((a.y - 1.09) / 0.03),
                    taut: 16,
                    dye: &|a| dye * (1. - 0.30 * bell((opening(a) + 0.007) / 0.0016)),
                    code: Fabric::Wool.code(Fabric::Leather, 0.008),
                    thick: 0.008,
                },
            );
            trousers(&s, &mut m, p, tone(DENIM), Fabric::Cotton);
        }
        Outfit::PeltWrap => {
            // Diagonal one-shoulder draped animal-hide tunic with raw organic edge & sinew stitching.
            // A man wears it as a band over the shoulder; a woman's goes all
            // the way down from there to the belt.
            let diag = |a: &At| {
                if p.broad {
                    a.y - (1.335 - 0.62 * a.p.x)
                } else {
                    1.385 - 0.42 * a.p.x - a.y
                }
            };
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let edge = diag(a).min(armhole(a, 0.25)).min(a.y - low);
                        edge - 0.008 * wave(a.p, 11.)
                    },
                    ease: &|a| {
                        0.0065 + 0.0045 * wave(a.p, 3.).max(0.) + 0.004 * bell(diag(a) / 0.032)
                    },
                    taut: 18,
                    dye: &|a| {
                        let rim = bell(diag(a) / 0.022);
                        let mottle = 0.88 + 0.20 * wave(a.p * 1.8, 4.0);
                        d.main.lerp(d.dark, rim * 0.65) * mottle
                    },
                    code: Fabric::Leather.code(Fabric::Wool, 0.022),
                    thick: 0.007,
                },
            );
            shorts(&s, &mut m, d.dark);
        }
        Outfit::HideTunic => {
            // Sleeveless deerskin halter-tunic with cross-laced chest & rawhide neck/shoulder trim.
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        neckline(a, 0.088, 1.320, 1.390)
                            .min(armhole(a, 0.24))
                            .min(a.y - low)
                    },
                    ease: &|a| 0.0055 + 0.0032 * wave(a.p, 6.).max(0.),
                    taut: 20,
                    dye: &|a| {
                        let lace = bell(a.x / 0.005)
                            * ramp(a.p.z / 0.03)
                            * ramp((a.y - 1.24) / 0.03)
                            * ((a.y * 140.0).sin().abs());
                        let patch = 0.90 + 0.16 * wave(a.p * 2.1, 8.0);
                        d.main
                            .lerp(d.light, 0.25 * (1. - a.y.min(1.38) + 1.04))
                            .lerp(d.dark, lace * 0.55)
                            * patch
                    },
                    code: Fabric::Leather.code(Fabric::Leather, 0.0),
                    thick: 0.006,
                },
            );
            shorts(&s, &mut m, d.dark);
        }
        Outfit::FurShawl => {
            // Iconic Paleolithic hunter diagonal beast-fur shoulder pelt slung across chest & back.
            let strap_line = |a: &At| {
                if p.broad {
                    a.y - (1.350 + 0.68 * a.p.x)
                } else {
                    1.385 + 0.42 * a.p.x - a.y
                }
            };
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let body = strap_line(a).min(armhole(a, 0.26)).min(a.y - low);
                        body - 0.010 * wave(a.p, 13.)
                    },
                    ease: &|a| {
                        let fur = bell(strap_line(a) / 0.055);
                        0.0085 + 0.010 * fur + 0.004 * wave(a.p, 7.).max(0.)
                    },
                    taut: 16,
                    dye: &|a| {
                        let ruff = bell(strap_line(a) / 0.050);
                        let pelt = 0.84 + 0.26 * wave(a.p * 2.2, 5.5);
                        d.main.lerp(d.dark, ruff * 0.72) * pelt
                    },
                    code: Fabric::Wool.code(Fabric::Leather, 0.045),
                    thick: 0.010,
                },
            );
            shorts(&s, &mut m, d.dark);
        }
        Outfit::HunterHide => {
            // Rugged sleeveless V-laced rawhide vest with thick fur shoulder collar & calf hide leggings.
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| {
                        let v_open = if a.p.z > 0.02 && a.y > 1.24 {
                            (a.x - (a.y - 1.24) * 0.36) * 0.90
                        } else {
                            1.0
                        };
                        neckline(a, 0.082, 1.355, 1.405)
                            .min(armhole(a, 0.28))
                            .min(a.y - 1.035)
                            .min(v_open)
                    },
                    ease: &|a| {
                        let fur = ramp((a.y - 1.34) / 0.05);
                        0.0068 + 0.0085 * fur + 0.003 * wave(a.p, 9.).max(0.)
                    },
                    taut: 16,
                    dye: &|a| {
                        let fur = ramp((a.y - 1.34) / 0.05);
                        let mottle = 0.86 + 0.22 * wave(a.p * 2.0, 2.2);
                        d.main.lerp(d.dark, fur * 0.75) * mottle
                    },
                    code: Fabric::Leather.code(Fabric::Wool, 0.032),
                    thick: 0.008,
                },
            );
            // Primitive calf-length wrapped rawhide leggings with horizontal sinew ties.
            s.sew(
                &mut m,
                &Cut {
                    on: &|a| (tie(p) + 0.030 - a.y).min(a.y - 0.280).min(armhole(a, 0.3)),
                    ease: &|a| {
                        0.0052 + 0.0028 * wave(a.p, 6.).max(0.) + 0.002 * rings(a.p, a.y, 130.)
                    },
                    taut: 12,
                    dye: &|a| {
                        let tie_band = if a.y < 0.56 {
                            ((a.y * 55.0).sin() > 0.82) as u8 as f32
                        } else {
                            0.0
                        };
                        d.dark
                            .lerp(d.light, 0.22)
                            .lerp(d.leather * 0.7, tie_band * 0.65)
                    },
                    code: Fabric::Leather.code(Fabric::Leather, 0.0),
                    thick: 0.005,
                },
            );
        }
    }
    if !matches!(outfit, Outfit::Robe(_)) && p.piece(profile::OVER).is_some() {
        Robe::like(outfit).altered(p).cover(&s, &mut m, &d, low);
    }
    cloak::sew(&s, &mut m, p, &d);
    boots(&mut m, p, &d);
    jewel::sew(&s, &mut m, p);
    hat::put(&s, &mut m, p, &d);
    m
}

/// The blue of the jeans.
const DENIM: u32 = 0x4a5c7c;

/// How far a shirt stands off, with the folds of its body and its sleeves.
fn loose(a: &At, sleeve: f32) -> f32 {
    let on = ramp((a.arm - 0.35) / 0.4);
    // It hangs over the belt a little.
    let blouse = bell((a.y - 1.098) / 0.036);
    let upright = (a.p.x * 118. + a.p.z * 74. + 1.6 * wave(a.p, 1.)).sin();
    let trunk = 0.0075
        + blouse * (0.0085 + 0.0038 * upright)
        + 0.0022 * ramp((1.30 - a.y) / 0.1) * upright * (1. - blouse);
    let elbow = bell((a.y - 1.074) / 0.055);
    let cuff = bell((a.y - sleeve - 0.040) / 0.030);
    let arm = 0.0085
        + 0.0030 * bell((a.y - 1.18) / 0.10)
        + 0.0034 * rings(a.p, a.y, 210.) * (elbow + 0.8 * cuff + 0.25)
        - 0.0040 * ramp((sleeve + 0.012 - a.y) / 0.012);
    // Where the arm is lowered it lies in folds before the armpit.
    let pit = bell((a.arm - 0.45) / 0.28) * bell((a.y - 1.315) / 0.045);
    let pulled = (a.p.x * 95. + a.y * 150.).sin();
    (trunk + (arm - trunk) * on + 0.0030 * pit * pulled).max(0.003)
}

fn shorts(s: &Skin, m: &mut Paint, dye: Vec3) {
    s.sew(
        m,
        &Cut {
            on: &|a| (1.048 - a.y).min(a.y - 0.745).min(armhole(a, 0.3)),
            ease: &|_| 0.0030,
            taut: 14,
            dye: &|_| dye,
            code: Fabric::Knit.code(Fabric::Knit, 0.),
            thick: 0.003,
        },
    );
}

fn socks(s: &Skin, m: &mut Paint, top: f32, dye: Vec3) {
    s.sew(
        m,
        &Cut {
            on: &|a| (top - a.y).min(a.y - 0.120),
            ease: &|a| 0.0022 + 0.0012 * bell((a.y - top + 0.012) / 0.008),
            taut: 2,
            dye: &|_| dye,
            code: Fabric::Knit.code(Fabric::Knit, 0.),
            thick: 0.003,
        },
    );
}

/// Trousers that go into the boots.
fn trousers(s: &Skin, m: &mut Paint, p: Profile, dye: Vec3, cloth: Fabric) {
    // Up to under the belt. Jeans lie closer than what goes with a tunic.
    let (top, jeans) = (tie(p) + 0.037, Outfit::of(p).bare());
    let hose = matches!(Outfit::of(p), Outfit::Robe(_));
    let full = if jeans || hose { 0.42 } else { 1. };
    s.sew(
        m,
        &Cut {
            on: &|a| (top - a.y).min(a.y - 0.130).min(armhole(a, 0.3)),
            ease: &|a| {
                let (h, z) = (a.y, a.p.z);
                let leg = ramp((0.90 - h) / 0.10);
                let knee = bell((h - 0.470) / 0.060) * (0.45 + 0.55 * ramp(-z / 0.04));
                let shaft = bell((h - 0.235) / 0.050);
                // Creases that run out from the crotch.
                let way = Vec2::new(a.x - 0.012, h - 0.838);
                let round = way.x.atan2(-way.y);
                let crotch = bell((way.length() - 0.075) / 0.055) * (round * 13.).sin();
                // They lie closer where they are held.
                0.0050 - if jeans { 0.0014 } else { 0. }
                    + full * leg * (0.0105 + 0.0040 * bell((h - 0.33) / 0.10))
                    + 0.0042 * full.sqrt() * rings(a.p, h, 165.) * (knee + 0.9 * shaft)
                    + 0.0024 * crotch * leg.max(0.4)
                    + 0.0016 * leg * wave(a.p, 7.)
                    - 0.0070 * full * ramp((0.200 - h) / 0.03)
            },
            taut: 12,
            dye: &|a| {
                // Sewn at the side and down the front.
                let front = bell(a.x / 0.0012) * ramp(a.p.z / 0.03) * ramp((a.y - 0.90) / 0.02);
                let side = bell(a.p.z / 0.0012) * ramp((a.n.x.abs() - 0.7) / 0.2);
                // Jeans are worn pale over the thighs and the knees.
                let worn = if jeans {
                    let over = ramp((a.n.z - 0.2) / 0.6);
                    0.42 * over
                        * (bell((a.y - 0.74) / 0.12) + bell((a.y - 0.50) / 0.05)).min(1.)
                        * (0.8 + 0.3 * wave(a.p, 9.))
                } else {
                    0.
                };
                dye * (1. - 0.22 * front.max(side) + worn)
            },
            code: cloth.code(cloth, 0.),
            thick: 0.004,
        },
    );
}

/// A small domed button in the middle of the front, `off` metres above the
/// skin.
fn button(s: &Skin, m: &mut Paint, y: f32, r: f32, off: f32, dye: Vec3) {
    // Cloth bridges what lies between two breasts.
    let z =
        s.at.iter()
            .filter(|a| a.x < 0.02 && (a.y - y).abs() < 0.012 && a.p.z > 0.)
            .map(|a| a.p.z)
            .fold(0., f32::max);
    let first = m.xyz.len();
    sheet(m, [12, 3], Fabric::Metal.code(Fabric::Metal, 0.), |u, v| {
        let (s, c) = (TAU * u).sin_cos();
        let round = r * (1. - v).max(0.02);
        let up = 0.0022 * (1. - (1. - v).powi(4));
        (Vec3::new(round * s, y + round * c, z + off + up), dye, 1.)
    });
    let skin = s.at.iter().zip(&s.m.blend).map(|(a, b)| (a.p, *b));
    let blend = skin::under(skin, Vec3::new(0., y, z), 0.016);
    m.blend.resize(first + 13 * 4, blend);
}

/// A collar round the neck: folded down with two points, or standing.
fn collar(s: &Skin, m: &mut Paint, open: bool, dye: Vec3, code: f32) {
    let axis = -0.012;
    // From the left end over the back to the right one.
    let gap = if open { 0.62 } else { 0.13 };
    let turn = |u: f32| gap + (TAU - 2. * gap) * (1. - u);
    const STEPS: usize = 44;
    let neck = if open {
        [0.070, 1.392, 1.432]
    } else {
        [0.062, 1.408, 1.440]
    };
    let edge = s.edge(axis, neck, 0.);
    let foot: Vec<(f32, f32)> = (0..=STEPS)
        .map(|i| edge(turn(i as f32 / STEPS as f32)))
        .collect();
    let at = |u: f32| {
        let t = u * STEPS as f32;
        let i = (t as usize).min(STEPS - 1);
        let (a, b) = (foot[i], foot[i + 1]);
        let f = t - i as f32;
        (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
    };
    let first = m.xyz.len();
    sheet(m, [STEPS, 11], code, |u, v| {
        let a = turn(u);
        let (r, y) = at(u);
        let ahead = ramp((a.cos() + 0.35) / 1.2);
        // Up round the neck, over, and down again on the outside.
        let stand = if open {
            0.022 - 0.008 * ahead
        } else {
            0.034 - 0.006 * ahead
        };
        let long = if open {
            0.036 + 0.026 * ahead.powi(3)
        } else {
            0.034
        };
        let (off, up) = if v < 0.40 {
            let t = v / 0.40;
            (0.0065 + 0.0015 * t, stand * t)
        } else {
            let t = (v - 0.40) / 0.60;
            let over = (PI * t.min(0.25) * 2.).sin();
            let down = (t - 0.12).max(0.) / 0.88;
            let spread = if open { 0.021 - 0.005 * ahead } else { 0.004 };
            (
                0.008 + 0.0045 * over + spread * down,
                stand + 0.003 * over - long * down,
            )
        };
        let r = r + off;
        // The points reach forward over the chest.
        let slide = if open {
            0.020 * ahead.powi(2) * ((v - 0.5) / 0.5).max(0.)
        } else {
            0.
        };
        let p = Vec3::new(r * a.sin(), y + up, axis + r * a.cos() + slide);
        let edge = (1. - v) * 0.060;
        let side = u.min(1. - u) * 0.36;
        (p, dye * (0.93 + 0.07 * v), edge.min(side))
    });
    lie(s, m, first);
}

/// The band a halter hangs by. It is no wider than the skin's own cells, so
/// it is sewn by itself and not cut out of them.
fn band(s: &Skin, m: &mut Paint, dye: Vec3, code: f32) {
    const AXIS: f32 = -0.012;
    const STEPS: usize = 48;
    const WIDE: f32 = 0.0135;
    let turn = |i: usize| PI + TAU * (1. - i as f32 / STEPS as f32);
    let edges = [0., WIDE].map(|d| s.edge(AXIS, [0.066, 1.400, 1.440], d));
    let rims: Vec<[Vec2; 2]> = (0..=STEPS)
        .map(|i| [0, 1].map(|k: usize| edges[k](turn(i)).into()))
        .collect();
    let first = m.xyz.len();
    sheet(m, [STEPS, 6], code, |u, v| {
        let i = (u * STEPS as f32).round() as usize;
        let [top, low] = rims[i];
        let off = (low - top).perp().normalize_or(Vec2::Y);
        // Rounded over at both edges and down to the skin.
        let high = 0.0062 * (1. - (2. * v - 1.).abs().powi(4)) - 0.0008;
        let q = top.lerp(low, v) + off * high;
        let p = Vec3::new(q.x * turn(i).sin(), q.y, AXIS + q.x * turn(i).cos());
        (p, dye, v.min(1. - v) * WIDE)
    });
    lie(s, m, first);
}

/// Hangs what was sewn round the neck since `first` on the bones under it.
fn lie(s: &Skin, m: &mut Paint, first: usize) {
    let skin: Vec<_> =
        s.at.iter()
            .zip(&s.m.blend)
            .filter(|(a, _)| a.y > 1.30 && a.y < 1.52 && a.arm < 0.4)
            .map(|(a, b)| (a.p, *b))
            .collect();
    for i in first..m.xyz.len() {
        let p = Vec3::from(m.xyz[i]);
        let foot = p.with_y(p.y.min(1.448));
        m.blend.push(skin::under(skin.iter().copied(), foot, 0.024));
    }
}

/// What nobody sees of the skin is left out of what is drawn.
pub(super) fn hide(skin: &mut Paint, p: Profile) {
    let outfit = Outfit::of(p);
    let waist = if outfit.bare() { tie(p) + 0.005 } else { 1.04 };
    // Well inside every hem, as far as cloth lets no light through.
    const IN: f32 = 0.014;
    let covered = |a: &At| -> bool {
        let y = a.y;
        let limb = a.arm > 0.5;
        let boots = !limb && y < if outfit.thonged() { 0.112 } else { 0.155 };
        // No collar comes up to the ears, though they lie further out than it.
        let top = y < 1.52
            && match outfit {
                Outfit::Robe(robe) => robe.top(a) > IN + 0.010 && (limb || y > 1.0),
                Outfit::Dress => {
                    neckline(a, 0.079, 1.318, 1.385).min(armhole(a, 0.26)) > IN + 0.012 && y > 1.0
                }
                Outfit::Pleats => {
                    neckline(a, 0.071, 1.372, 1.424) > IN
                        && if limb { y > 1.232 + IN } else { y > 1.0 }
                }
                Outfit::Tiers => {
                    let up = ((y - 1.262) / 0.150).clamp(0., 1.);
                    let front = (0.142 - 0.098 * up.powf(0.80) - a.x) * 0.8;
                    let front = front.min(neckline(a, 0.066, 1.400, 1.440));
                    let back = 1.236 - y;
                    armhole(a, 0.30).min(if a.p.z > 0.02 { front } else { back }) > IN && y > 1.0
                }
                Outfit::Shirt => {
                    let v = (a.x - (y - 1.262) * 0.42) * 0.92;
                    neckline(a, 0.070, 1.392, 1.432) > IN
                        && (v > IN || a.p.z < 0.)
                        && if limb { y > 1.020 + IN } else { y > 1.0 }
                }
                Outfit::Tunic => {
                    neckline(a, 0.062, 1.408, 1.440) > IN
                        && if limb { y > 0.872 + IN } else { y > 1.0 }
                }
                Outfit::Short => {
                    neckline(a, 0.092, 1.334, 1.392) > IN
                        && y > if limb { 1.262 } else { HEM + 0.010 } + IN
                }
                Outfit::Open => {
                    neckline(a, 0.074, 1.395, 1.424)
                        .min(armhole(a, 0.30))
                        .min(-opening(a))
                        > IN + 0.006
                        && y > 1.082 + IN
                }
                Outfit::Vest => {
                    neckline(a, 0.092, 1.338, 1.405).min(armhole(a, 0.31)) > IN && y > 1.0
                }
                Outfit::PeltWrap => {
                    (y - (1.335 - 0.62 * a.p.x)).min(armhole(a, 0.25)) > IN + 0.014 && y > 1.0
                }
                Outfit::HideTunic => {
                    neckline(a, 0.088, 1.320, 1.390).min(armhole(a, 0.24)) > IN + 0.012 && y > 1.0
                }
                Outfit::FurShawl => {
                    (y - (1.350 + 0.68 * a.p.x)).min(armhole(a, 0.26)) > IN + 0.014 && y > 1.0
                }
                Outfit::HunterHide => {
                    let v_open = if a.p.z > 0.02 && y > 1.24 {
                        (a.x - (y - 1.24) * 0.36) * 0.90
                    } else {
                        1.0
                    };
                    neckline(a, 0.082, 1.355, 1.405)
                        .min(armhole(a, 0.28))
                        .min(v_open)
                        > IN + 0.010
                        && y > 1.035 + IN
                }
            };
        let seat = !limb && a.arm < 0.2 && y < waist && y > 0.745 + IN;
        let legs = !limb
            && match outfit {
                Outfit::Pleats => y < 0.560 - IN,
                Outfit::Robe(robe) => robe.hose() && y < waist,
                Outfit::Dress
                | Outfit::Tiers
                | Outfit::PeltWrap
                | Outfit::HideTunic
                | Outfit::FurShawl => false,
                Outfit::HunterHide => y > 0.280 + IN && y < waist,
                _ => y < waist,
            };
        boots || top || seat || legs
    };
    let n = skin.arm.len();
    let under: Vec<bool> = (0..n)
        .map(|i| {
            let p = Vec3::from(skin.xyz[i]);
            covered(&At {
                p,
                n: skin.normals[i].into(),
                arm: skin.arm[i],
                x: p.x.abs(),
                y: p.y,
            })
        })
        .collect();
    let mut kept = Vec::with_capacity(skin.indices.len());
    for t in skin.indices.chunks_exact(3) {
        if !t
            .iter()
            .all(|&i| under.get(i as usize).copied().unwrap_or(false))
        {
            kept.extend_from_slice(t);
        }
    }
    skin.indices = kept;
}

/// How the skirt of each outfit falls.
#[derive(Clone, Copy)]
pub(super) struct Fall {
    /// Where it ends, and how much wider it is there than the hips.
    pub hem: f32,
    pub flare: f32,
    kind: Outfit,
}

impl Fall {
    pub fn of(p: Profile) -> Self {
        let kind = Outfit::of(p);
        let (hem, flare) = match kind {
            Outfit::Robe(robe) => robe.hem().into(),
            Outfit::Dress => (0.395, 0.082),
            Outfit::Pleats => (0.735, 0.046),
            Outfit::PeltWrap => (0.605, 0.052),
            Outfit::HideTunic => (0.640, 0.048),
            Outfit::FurShawl => (0.665, 0.040),
            _ => (0.590, 0.064),
        };
        let hem = match kind {
            Outfit::Robe(_) => hem,
            _ => robe::length(p).unwrap_or(hem),
        };
        // To the same place on a child's legs, which are shorter.
        let belt = tie(p) + 0.034;
        let hem = belt - (p.level(belt) - p.level(hem));
        Self { hem, flare, kind }
    }

    fn code(self) -> f32 {
        match self.kind {
            Outfit::Robe(robe) => robe.code(),
            Outfit::Dress => Fabric::Satin.code(Fabric::Lace, 0.060),
            Outfit::Pleats => Fabric::Leather.code(Fabric::Leather, 0.),
            Outfit::PeltWrap | Outfit::HideTunic | Outfit::FurShawl => {
                Fabric::Leather.code(Fabric::Wool, 0.045)
            }
            _ => Fabric::Cotton.code(Fabric::Cotton, 0.),
        }
    }

    /// How far the cloth stands out at `(u, v)` over the way it hangs, `v` up.
    pub fn fold(self, u: f32, v: f32) -> f32 {
        let down = 1. - v;
        let a = TAU * u;
        // It lies flat where it is held.
        let free = 0.16 + 0.84 * ramp(down * (1.1 - self.hem) / 0.11);
        free * match self.kind {
            Outfit::Robe(robe) => robe.fold(a, down),
            Outfit::Dress => {
                // Gathers that open into wide folds, and a frill at the hem.
                let wide = (a * 11. + 1.1 * (a * 3.).sin() + 0.8 * v).sin();
                let small = (a * 26. + 1.3 * (a * 5.).cos()).sin();
                let frill = ramp((down - 0.875) / 0.05);
                let ruffle = (a * 44. + 0.8 * (a * 7.).sin()).sin();
                0.0110 * down.powf(0.7) * wide
                    + 0.0028 * (1. - 0.6 * down) * small
                    + frill * (0.006 + 0.0062 * ruffle * ramp((down - 0.88) / 0.1))
            }
            Outfit::Pleats => {
                // Each pleat lies flat and turns under at its edge.
                let t = (u * 26.).rem_euclid(1.);
                let ridge = if t < 0.80 { t / 0.80 } else { (1. - t) / 0.20 };
                let open = 0.45 + 0.55 * down;
                0.0125 * open * (ridge - 0.45)
            }
            Outfit::PeltWrap | Outfit::HideTunic | Outfit::FurShawl => {
                // Rugged overlapping hide panels with jagged raw edges near the hem.
                let overlap = (a * 5. + 0.8 * (a * 2.).sin()).sin();
                let rough = (a * 17. + 1.4 * v).sin();
                let fringe = ramp((down - 0.84) / 0.16) * (a * 34.).sin().abs();
                0.0135 * down.powf(0.8) * overlap + 0.0042 * rough + 0.0055 * fringe
            }
            _ => {
                let tier = (down * 3.).min(2.999);
                let t = tier.fract();
                let k = tier.floor();
                let waves = a * (22. + 7. * k) + 1.1 * (a * (3. + k)).sin() + 2. * k;
                let small = (a * 9. + k).sin();
                0.0125 * t.powf(0.75) * (0.62 + 0.55 * waves.sin())
                    + 0.004 * t * small
                    + 0.0022 * waves.cos() * (1. - t)
            }
        }
    }
}

/// How high the lower edge of what is tied round the waist lies: at the hips
/// over trousers, and at the waist itself over a skirt.
pub(super) fn tie(p: Profile) -> f32 {
    match Outfit::of(p) {
        // Jeans sit on the hips.
        Outfit::Short | Outfit::Open => 0.988,
        _ if p.broad => 1.035,
        _ => 1.074,
    }
}

/// The skin that carries it.
pub(super) fn middle(p: Profile) -> Vec<(Vec3, body::Blend)> {
    let y = tie(p);
    body::trunk(p, y - 0.045..y + 0.095)
}

/// How finely a skirt is sewn: round the body, and from hem to belt.
pub(super) const PLEATS: [usize; 2] = [168, 27];

/// The way the cloth of the skirt hangs without its folds, `u` round and `v`
/// up from the hem: over the hips, and from there down.
pub(super) fn skirt(p: Profile) -> impl Fn(f32, f32) -> Vec3 {
    skirt_to(p, cloak::reach(p))
}

/// The same down to another height.
fn skirt_to(p: Profile, hem: f32) -> impl Fn(f32, f32) -> Vec3 {
    const LEVELS: usize = 9;
    let top = tie(p) + 0.034;
    let fall = Fall::of(p);
    let trunk = body::trunk(p, 0.80..1.17);
    let step = (top - 0.84) / (LEVELS - 1) as f32;
    let mut rings: Vec<[f32; PULLS]> = Vec::with_capacity(LEVELS);
    for k in 0..LEVELS {
        let h = top - step * k as f32;
        let mut ring = hull(&trunk, h - 0.020..h + 0.020);
        if let Some(above) = rings.last() {
            for (r, a) in ring.iter_mut().zip(above) {
                *r = r.max(*a);
            }
        }
        rings.push(ring);
    }
    move |u, v| {
        let (a, y) = (TAU * u, hem + (top - hem) * v);
        let t = ((top - y) / step).clamp(0., LEVELS as f32 - 1.001);
        let k = t as usize;
        let (r, s) = (round(&rings[k], a), round(&rings[k + 1], a));
        let down = (top - y).max(0.);
        let r = r
            + (s - r) * (t - k as f32)
            + 0.0075
            + fall.flare
                * (down / 0.33)
                    .powf(1.15)
                    .min(1. + 0.55 * (down - 0.33).max(0.));
        Vec3::new(r * a.sin(), y, r * a.cos())
    }
}

pub(super) const PULLS: usize = 72;

/// How far the trunk reaches in each direction between two heights.
pub(super) fn hull(trunk: &[(Vec3, body::Blend)], level: std::ops::Range<f32>) -> [f32; PULLS] {
    std::array::from_fn(|i| {
        let (x, z) = (TAU * i as f32 / PULLS as f32).sin_cos();
        trunk
            .iter()
            .filter(|(v, _)| level.contains(&v.y))
            .map(|(v, _)| v.x * x + v.z * z)
            .fold(0., f32::max)
    })
}

/// How far out a band lies in the direction `a` that is drawn taut round
/// that.
pub(super) fn round(far: &[f32; PULLS], a: f32) -> f32 {
    far.iter()
        .enumerate()
        .filter_map(|(i, far)| {
            let c = (a - TAU * i as f32 / PULLS as f32).cos();
            (c > 0.3).then_some(far / c)
        })
        .fold(f32::MAX, f32::min)
}

/// The skirt with its folds. It is written anew whenever it moves.
pub(super) fn hang(m: &mut Paint, p: Profile) {
    let (d, fall) = (Dyes::of(p), Fall::of(p));
    if falls(p) {
        pleat(m, p, &d, fall);
    }
    cloak::hang(m, p, &d);
    m.blend.resize(m.xyz.len(), body::LOOSE);
}

fn pleat(m: &mut Paint, p: Profile, d: &Dyes, fall: Fall) {
    let lies = skirt_to(p, fall.hem);
    let long = tie(p) + 0.034 - fall.hem;
    let dye = match fall.kind {
        Outfit::Pleats => d.dark,
        _ => d.main,
    };
    sheet(m, PLEATS, fall.code(), |u, v| {
        let at = lies(u, v);
        let out = (at - Vec3::new(0., at.y, 0.)).normalize_or(Vec3::Z);
        let fold = fall.fold(u, v);
        // It is dark between the folds and just under a frill.
        let shade = match fall.kind {
            Outfit::Pleats => 0.80 + 21. * fold,
            Outfit::Dress => {
                let under = bell((1. - v - 0.880) / 0.012);
                0.94 + 9. * fold - 0.20 * under - 0.16 * ramp((v - 0.90) / 0.1)
            }
            _ => 0.84 + 13. * fold,
        };
        let dye = match fall.kind {
            Outfit::Robe(robe) => robe.hang(d, TAU * u, v * long, 1. - v),
            _ => dye,
        };
        (at + out * fold, dye * shade.clamp(0.45, 1.12), v * long)
    });
}

/// Boots (or low sinew-lashed rawhide moccasins in the Paleolithic era).
fn boots(m: &mut Paint, p: Profile, d: &Dyes) {
    let start = m.xyz.len();
    let leather = Fabric::Leather.code(Fabric::Leather, 0.);
    let brass = Fabric::Metal.code(Fabric::Metal, 0.);
    let prehistoric = Outfit::of(p).thonged();
    let (width, length) = if p.broad { (0.90, 1.0) } else { (0.83, 0.93) };
    let tall = match Outfit::of(p) {
        Outfit::Dress => 0.175,
        Outfit::Pleats => 0.215,
        Outfit::Tiers => 0.160,
        o if o.thonged() => 0.125,
        _ => 0.245,
    };
    let [_, _, _, calf] = body::build(p).limbs();
    for side in [-1., 1.] {
        let last = |u: f32, h: f32, w: f32, back: f32, tip: f32| {
            let a = TAU * u;
            let (x, z) = a.sin_cos();
            // The toe springs off the ground, the inside is straighter.
            let rise = 0.010 * ramp((z - 0.60) / 0.40) * ramp((0.066 - h) / 0.052);
            let taper = 1. + 0.12 * z * ramp((0.10 - h) / 0.05);
            let inner = if x * side < 0. { 0.90 } else { 1.04 };
            Vec3::new(
                0.092 * side + width * w * taper * inner * x.signum() * x.abs().powf(0.93),
                h + rise,
                (0.5 * (tip + back) + 0.5 * (tip - back) * z.signum() * z.abs().powf(0.94))
                    * length,
            )
        };
        // The sole with its heel.
        sheet(m, [36, 6], leather, |u, v| {
            let t = ramp(v * 4.);
            let r = t * (1. + 0.02 * (v * PI).sin());
            let p = last(
                u,
                0.022 * ramp((v - 0.25) / 0.75),
                0.052 * r,
                -0.071 * r,
                0.200 * r,
            );
            (p, tone(0x1b1719) * (0.68 + 0.45 * v), 1.)
        });
        let top = |t: f32| 0.108 + (tall - 0.108) * t;
        let shaft = 0.0405 + 0.012 * ramp((tall - 0.15) / 0.10);
        let shaft = shaft * (1. + 0.6 * (calf - 1.) * ramp((tall - 0.17) / 0.08));
        let sections = [
            (0.021, 0.050, -0.068, 0.197),
            (0.030, 0.051, -0.069, 0.198),
            (0.046, 0.050, -0.068, 0.190),
            (0.058, 0.047, -0.066, 0.170),
            (0.068, 0.045, -0.065, 0.128),
            (0.082, 0.043, -0.063, 0.088),
            (0.108, 0.0400, -0.058, 0.054),
            (top(0.35), 0.0385, -0.053, 0.042),
            (top(0.70), shaft - 0.001, -0.015 - shaft, shaft + 0.002),
            (top(0.96), shaft + 0.002, -0.018 - shaft, shaft + 0.004),
            (top(1.00), shaft + 0.003, -0.019 - shaft, shaft + 0.005),
            (top(0.99), shaft - 0.003, -0.012 - shaft, shaft - 0.002),
            (top(0.80), shaft - 0.007, -0.008 - shaft, shaft - 0.006),
        ];
        sheet(m, [40, 36], leather, |u, v| {
            let s = v * (sections.len() - 1) as f32;
            let i = (s as usize).min(sections.len() - 2);
            let (h, w, b, f) = sections[i];
            let (hh, ww, bb, ff) = sections[i + 1];
            let mut at = last(u, h, w, b, f).lerp(last(u, hh, ww, bb, ff), s - i as f32);
            // The leather creases over the ankle, where a foot bends.
            let ankle = bell((at.y - 0.118) / 0.026);
            let crease = (at.y * 330. + 1.6 * (TAU * u).cos() + 0.8 * (TAU * 2. * u).sin()).sin();
            let away = Vec3::new(at.x - 0.092 * side, 0., at.z - 0.01).normalize_or(Vec3::Z);
            at += away * 0.0017 * ankle * crease;
            // The welt and the turned edge catch the light, the toe is worn.
            let welt = bell((s - 0.9) / 0.35);
            let toe = ramp((at.z - 0.13) / 0.05) * ramp((0.07 - at.y) / 0.03);
            let shade = 0.88 + 0.10 * crease * ankle + 0.28 * welt + 0.16 * toe;
            (at, d.leather * shade, (tall - at.y).max(0.0))
        });
        if prehistoric {
            // Simple sinew wrap tie over instep (no brass buckle).
            let y = 0.118;
            sheet(m, [36, 4], leather, |u, v| {
                let p = last(
                    u,
                    y + (v - 0.5) * 0.014,
                    0.043 + 0.0020 * (PI * v).sin(),
                    -0.0565,
                    0.0475,
                );
                (p, d.dark * 0.92, 0.008 * (1. - (2. * v - 1.).abs()) + 0.002)
            });
        } else {
            // A strap over the instep with its buckle.
            let y = 0.128;
            sheet(m, [36, 4], leather, |u, v| {
                let p = last(
                    u,
                    y + (v - 0.5) * 0.016,
                    0.0425 + 0.0022 * (PI * v).sin(),
                    -0.0565,
                    0.0475,
                );
                (
                    p,
                    d.leather * 1.25,
                    0.008 * (1. - (2. * v - 1.).abs()) + 0.002,
                )
            });
            let hold = last(
                0.25 * side.max(0.) + 0.75 * (-side).max(0.),
                y,
                0.0465,
                -0.0565,
                0.0475,
            );
            sheet(m, [16, 3], brass, |u, v| {
                let (s, c) = (TAU * u).sin_cos();
                let r = 0.0055 + 0.0032 * v;
                let p = hold + Vec3::new(side * (0.0014 + 0.0012 * (PI * v).sin()), r * c, r * s);
                (p, tone(0xe6c27a), 1.)
            });
        }
    }
    let ball = if p.broad { 0.132 } else { 0.119 };
    for i in start..m.xyz.len() {
        let mut b = skin::boot(Vec3::from(m.xyz[i]), ball);
        // The top of a tall shaft goes with the shin alone.
        if m.xyz[i][1] > 0.20 {
            let side = usize::from(m.xyz[i][0] > 0.);
            b = body::Blend::one(bone::of(side, bone::SHIN));
        }
        m.blend.push(b);
    }
}

/// The belt, the sash or the chain round the waist.
pub(super) fn girdle(m: &mut Paint, p: Profile) {
    let (d, outfit) = (Dyes::of(p), Outfit::of(p));
    let first = m.xyz.len();
    let lies = strap(p);
    let brass = Fabric::Metal.code(Fabric::Metal, 0.);
    let robe = match outfit {
        Outfit::Robe(r) => Some(r),
        _ => None,
    };
    let kind = p.piece(profile::BELT).unwrap_or(match robe {
        _ if outfit.is_prehistoric() => 1,
        Some(r) if !r.belt() => usize::from(r.hide()),
        Some(r) if r.studs() => 4,
        None if outfit == Outfit::Dress => 2,
        _ => 3,
    });
    if kind < 2 {
        // Thick twisted rawhide/hemp waist cord strung with carved pale bone beads.
        let leather = Fabric::Leather.code(Fabric::Leather, 0.);
        let cord = d.dark * 0.85;
        sheet(m, [72, 8], leather, |u, v| {
            let at = lies(u, v);
            let twist = ((u * 26.0 + v * 1.8) * TAU).sin();
            let out = at.with_y(0.).normalize_or(Vec3::Z);
            (
                at + out * (0.0025 * twist.max(-0.4)),
                cord * (0.85 + 0.22 * twist),
                0.046 * v.min(1. - v),
            )
        });
        let bone = tone(0xe8dec6);
        let beads = 7 * kind;
        for k in 0..beads {
            let u = 0.90 + k as f32 * 0.032;
            let center = lies(u.rem_euclid(1.0), 0.5);
            let out = center.with_y(0.).normalize_or(Vec3::Z);
            let bead = center + out * 0.009;
            sheet(m, [8, 4], leather, |bu, bv| {
                let (s, c) = (TAU * bu).sin_cos();
                let r = 0.0075 * (bv * PI).sin().max(0.2);
                (
                    bead + Vec3::new(r * s, 0.011 * (bv - 0.5) * 2.0, r * c),
                    bone * (0.86 + 0.14 * bv),
                    1.,
                )
            });
        }
    } else if kind == 2 {
        // A sash with soft creases, tied in front with a bow.
        let satin = Fabric::Satin.code(Fabric::Satin, 0.);
        let dye = d.main * 0.80;
        sheet(m, [72, 8], satin, |u, v| {
            let at = lies(u, v);
            let out = at.with_y(0.).normalize_or(Vec3::Z);
            let crease = (v * 19. + 1.5 * (TAU * 3. * u).sin()).sin();
            let edge = 0.046 * v.min(1. - v);
            (
                at + out * (0.0018 * crease),
                dye * (0.95 + 0.07 * crease),
                edge + 0.012,
            )
        });
        bow(m, lies(0.965, 0.5), dye, satin, !p.broad);
    } else {
        let leather = Fabric::Leather.code(Fabric::Leather, 0.);
        let (studded, plates) = (kind == 4, kind == 5);
        let strap = if studded {
            Fabric::Leather.woven(Motif::Studs, 0.)
        } else {
            leather
        };
        if plates {
            // Square plates of gold with a stone in every other one.
            let shine = Fabric::Satin.code(Fabric::Satin, 0.);
            let gem = [tone(0xa3142a), tone(0x1d3f9e), tone(0x17704a)][(p.seed % 3) as usize];
            sheet(m, [264, 12], shine, |u, v| {
                let t = u * 24.;
                let (x, y) = ((t.fract() - 0.5).abs() * 2., (2. * v - 1.).abs());
                let edge = ramp((0.90 - x) / 0.10);
                let stone = t as usize % 2 == 0 && x.hypot(y) < 0.44;
                let rim = x.max(y) > 0.70;
                let dye = if stone {
                    gem
                } else {
                    tone(if rim { 0xf0c866 } else { 0xb98a34 })
                };
                let at = lies(u, v);
                let up = 0.0045 * edge + if stone { 0.003 } else { 0. };
                let out = at.with_y(0.).normalize_or(Vec3::Z);
                (at + out * up, d.leather.lerp(dye, edge), 1.)
            });
        } else {
            sheet(m, [72, 8], strap, |u, v| {
                (lies(u, v), d.leather * 1.1, 0.046 * v.min(1. - v))
            });
        }
        if studded {
            // What is left of the strap hangs down beside the buckle.
            let from = lies(0.035, 0.45);
            sheet(m, [6, 16], leather, |u, v| {
                let down = 1. - v;
                let point = (1. - ramp((down - 0.90) / 0.10)).max(0.15);
                let wide = (u - 0.5) * 0.030 * point;
                let p = Vec3::new(
                    from.x + 0.010 * down + wide,
                    from.y - 0.135 * down,
                    from.z + 0.006 + 0.010 * (1. - (1. - down).powi(3)),
                );
                let stud = bell((u - 0.5) / 0.16) * bell(((v * 6.).fract() - 0.5) / 0.16);
                let dye = d.leather * 1.1;
                (p, dye.lerp(tone(0xd8ab52), stud), 0.030 * u.min(1. - u))
            });
        }
        let [low, mid, high] = [0., 0.5, 1.].map(|v| lies(0., v));
        sheet(m, [36, 6], brass, |u, v| {
            // A frame with rounded corners.
            let (s, c) = (TAU * u).sin_cos();
            let square = |t: f32| t.signum() * t.abs().powf(0.55);
            let r = 0.78 + 0.22 * v;
            let y = 0.0255 * r * square(c);
            let z = mid.z + (high.z - low.z) * y / 0.046 + 0.0015 + 0.0034 * (v * PI).sin();
            (
                Vec3::new(0.0300 * r * square(s), mid.y + y, z),
                tone(0xe6c27a),
                1.,
            )
        });
        sheet(m, [8, 6], brass, |u, v| {
            let (s, c) = (TAU * u).sin_cos();
            let p = mid + Vec3::new(-0.026 + 0.052 * v, 0.0022 * c, 0.0046 + 0.0022 * s);
            (p, tone(0xe6c27a), 1.)
        });
        if outfit == Outfit::Tiers {
            chain(m, &lies, brass);
        }
    }
    let (trunk, y) = (middle(p), tie(p) + 0.021);
    m.blend.extend(
        m.xyz[first..]
            .iter()
            .map(|&v| body::worn(&trunk, v.into(), y)),
    );
}

/// Two loops, two ends and a knot.
fn bow(m: &mut Paint, at: Vec3, dye: Vec3, code: f32, loops: bool) {
    for side in [-1., 1.] {
        // Tied in a plain knot there are only the two ends.
        let open = if loops { 1. } else { 0.05 };
        sheet(m, [18, 5], code, |u, v| {
            let t = PI * u;
            let wide = (v - 0.5) * (0.010 + 0.034 * t.sin());
            let p = Vec3::new(
                side * 0.062 * open * t.sin() * (1. - 0.25 * (2. * u - 1.).abs()),
                0.013 * (2. * t).sin() - 0.012 * t.sin() + wide,
                0.009 + 0.017 * t.sin() * (0.35 + 0.65 * u) - 0.10 * wide * wide.signum(),
            );
            let crease = (v * 17. + 3. * u).sin();
            (at + p, dye * (0.93 + 0.08 * crease), 0.03)
        });
        sheet(m, [5, 12], code, |u, v| {
            let down = 1. - v;
            let wide = (u - 0.5) * (0.012 + 0.022 * down);
            let p = Vec3::new(
                side * (0.006 + 0.026 * down) + wide,
                -0.004 - 0.150 * down - 0.012 * (u - 0.5) * down * side,
                0.012 + 0.016 * down + 0.0035 * (6. * down + 7. * u).sin() * down,
            );
            (at + p, dye * (0.94 + 0.06 * (u * 9.).sin()), 0.150 * v)
        });
    }
    sheet(m, [12, 6], code, |u, v| {
        let (s, c) = (TAU * u).sin_cos();
        let r = 0.0085 + 0.003 * (PI * v).sin();
        let p = Vec3::new(r * s, 0.013 * (v - 0.5) * 2., 0.010 + 0.9 * r * c);
        (at + p, dye * 0.92, 0.03)
    });
}

/// Links that hang in a curve from the belt on one side.
fn chain(m: &mut Paint, lies: &impl Fn(f32, f32) -> Vec3, code: f32) {
    const LINKS: usize = 17;
    let at = |t: f32| {
        let u = 0.035 + 0.165 * t;
        let p = lies(u, 0.1);
        let sag = 0.040 * (1. - (2. * t - 1.).powi(2));
        p + p.with_y(0.).normalize_or(Vec3::Z) * (0.007 + 0.12 * sag) - Vec3::Y * sag
    };
    for i in 0..LINKS {
        let t = (i as f32 + 0.5) / LINKS as f32;
        let (mid, along) = (at(t), (at(t + 0.02) - at(t - 0.02)).normalize());
        let out = mid.with_y(0.).normalize_or(Vec3::Z);
        // Each link stands across the one before it.
        let wide = if i % 2 == 0 { along.cross(out) } else { out };
        let other = along.cross(wide);
        sheet(m, [10, 5], code, |u, v| {
            let ((s, c), (q, r)) = ((TAU * u).sin_cos(), (TAU * v).sin_cos());
            let ring = along * 0.0078 * c + wide * 0.0046 * s;
            let away = (along * c + wide * s).normalize_or(along);
            (
                mid + ring + (away * r + other * q) * 0.0011,
                tone(0xd9c9a0),
                1.,
            )
        });
    }
}

/// Where the strap of the belt lies, `u` round and `v` up: taut, from one
/// bulge of the body to the next, over the shirt and the skirt.
pub(super) fn strap(p: Profile) -> impl Fn(f32, f32) -> Vec3 {
    let build = body::build(p);
    let (trunk, tie) = (middle(p), tie(p));
    let [low, high] = [-0.025, 0.017].map(|h| hull(&trunk, tie + h..tie + h + 0.050));
    let off = match Outfit::of(p) {
        Outfit::Dress | Outfit::Tiers => 0.0125,
        Outfit::Pleats => 0.0165,
        Outfit::Robe(_) => 0.0190,
        _ => 0.0150,
    };
    move |u, v| {
        let (a, y) = (TAU * u, tie + 0.046 * v);
        let r = round(&low, a) + (round(&high, a) - round(&low, a)) * v;
        let r = r + off + 0.002 * (v * PI).sin();
        let at = Vec3::new(r * a.sin(), y, r * a.cos());
        // Under a belly it goes down in front.
        at.with_y(build.trunk(at).y)
    }
}

#[test]
fn hides_cover_the_trunk_of_every_woman() {
    let engine = preview_engine(true);
    let mut p = profile::generate(engine.world(), profile::SEED)[&direct::actor(1)];
    p.broad = false;
    p.era = chronicles_mind::era::Era::Paleolithic;
    for set in 0..profile::SETS {
        p.sliders[profile::OUTFIT] = profile::set_slot(set);
        let skin = Part::Face.geometry(p);
        let cloth = dress(p, &skin);
        for x in [-0.08_f32, 0.08] {
            for y in [1.16_f32, 1.21, 1.26, 1.29] {
                let near =
                    |v: &[f32; 3]| v[2] > 0.02 && Vec2::new(v[0] - x, v[1] - y).length() < 0.022;
                assert!(cloth.xyz.iter().any(near), "{:?} at {x} {y}", Outfit::of(p));
            }
        }
    }
}

/// Every ready set of every age and every piece that can be changed about it
/// is whole, is bound to the body and looks like nothing else that is there.
#[test]
fn everything_that_can_be_worn_is_whole() {
    use chronicles_mind::era::Era;
    let engine = preview_engine(true);
    let all = profile::generate(engine.world(), profile::SEED);
    let look = |p: Profile, what: &str| {
        let mut sum = 0_u64;
        for part in [Part::Wear, Part::Waist] {
            let m = part.geometry(p);
            assert!(!m.indices.is_empty(), "{what}");
            assert_eq!(m.xyz.len(), m.normals.len(), "{what}");
            assert_eq!(m.xyz.len(), m.colors.len(), "{what}");
            assert!(m.indices.iter().all(|&i| (i as usize) < m.xyz.len()));
            for (v, c) in m.xyz.iter().zip(&m.colors) {
                assert!(v.iter().chain(c).all(|x| x.is_finite()), "{what}");
                assert!(
                    v[0].abs() < 1.2 && v[2].abs() < 0.6 && (-0.02..2.3).contains(&v[1]),
                    "{what}: {v:?}"
                );
                let code = |x: f32| (x * 2000.) as i64 as u64;
                for x in [v[0], v[1], v[2], c[0], c[1]] {
                    sum = sum.wrapping_mul(0x0100_0000_01b3) ^ code(x);
                }
            }
            for x in &m.plain {
                // What it is woven of.
                sum = sum.wrapping_mul(0x0100_0000_01b3) ^ u64::from(x[1].to_bits());
            }
            if matches!(part, Part::Waist) && skirted(p) {
                // Whoever swings it knows a place for each point of it.
                let on = hung(p);
                assert!(on.len() <= m.xyz.len(), "{what}");
                assert!(on.iter().flatten().all(|x| (-1e-4..1.0001).contains(x)));
            }
        }
        sum
    };
    // Two sexes and three ages at a time, each on a thread of its own.
    std::thread::scope(|threads| {
        for who in [0, 1] {
            for era in [Era::Paleolithic, Era::Classical, Era::Medieval, Era::Modern] {
                let (look, mut p) = (&look, all[&direct::actor(who)]);
                threads.spawn(move || {
                    p.era = era;
                    p.sliders[profile::HEADWEAR] = 0;
                    for at in profile::SLEEVES..profile::DRESS_COUNT {
                        p.sliders[at] = 50;
                    }
                    let mut seen = std::collections::BTreeMap::new();
                    for (set, name) in profile::set_names(era, p.broad).into_iter().enumerate() {
                        p.sliders[profile::OUTFIT] = profile::set_slot(set);
                        let sum = look(p, name);
                        if let Some(same) = seen.insert(sum, name) {
                            panic!("{era:?}: {name} is the same as {same}");
                        }
                    }
                    for set in [0, 3] {
                        p.sliders[profile::OUTFIT] = profile::set_slot(set);
                        for field in profile::SLEEVES..profile::DRESS_COUNT {
                            let names = profile::pieces(field).unwrap_or_default();
                            let mut seen = std::collections::BTreeSet::new();
                            for (k, name) in names.iter().enumerate() {
                                let mut q = p;
                                q.sliders[field] = profile::slot(k, names.len());
                                seen.insert(look(q, name));
                            }
                            // One of them may be what is worn already.
                            assert!(seen.len() + 2 > names.len(), "{era:?} {field}: {seen:?}");
                        }
                    }
                });
            }
        }
    });
}
