//! Triangles, and what belongs to every corner of them.
use glam::Vec3;

/// What a surface is. The shader tells them apart by this number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// Short hair that lies along the body.
    Coat = 0,
    /// Nearly bare skin: nostrils, lips and eyelids.
    Skin = 1,
    Horn = 2,
    Eye = 3,
    /// Mane and tail.
    Hair = 4,
    Leather = 5,
    Metal = 6,
    Cloth = 7,
}

/// The bones that carry a point, and each one's share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carried {
    pub bones: [u16; 4],
    pub shares: [f32; 4],
}

impl Carried {
    pub const fn by(b: usize) -> Self {
        Self {
            bones: [b as u16, 0, 0, 0],
            shares: [1., 0., 0., 0.],
        }
    }
    /// The four that matter most of many.
    pub fn most(all: &mut Vec<(usize, f32)>) -> Self {
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        all.truncate(4);
        let whole: f32 = all.iter().map(|a| a.1).sum();
        let mut out = Self::by(all.first().map_or(0, |a| a.0));
        if whole > 0. {
            for (i, (b, w)) in all.iter().enumerate() {
                out.bones[i] = *b as u16;
                out.shares[i] = w / whole;
            }
        }
        out
    }
    pub fn mix(a: Self, b: Self, t: f32) -> Self {
        let mut all: Vec<(usize, f32)> = Vec::with_capacity(8);
        for (c, k) in [(a, 1. - t), (b, t)] {
            for i in 0..4 {
                let (bone, w) = (c.bones[i] as usize, c.shares[i] * k);
                match all.iter_mut().find(|x| x.0 == bone) {
                    Some(x) => x.1 += w,
                    None => all.push((bone, w)),
                }
            }
        }
        Self::most(&mut all)
    }
}

/// One corner before it is packed.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub at: Vec3,
    pub normal: Vec3,
    /// Where it lies on its material in metres. A coat has its place at rest
    /// here, so that the hair keeps still on a horse that moves.
    pub on: Vec3,
    pub kind: Kind,
    pub tint: Vec3,
    /// How deep in a fold it lies: 1 in the open.
    pub open: f32,
    pub carried: Carried,
}

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub at: Vec<[f32; 3]>,
    pub normal: Vec<[f32; 3]>,
    pub on: Vec<[f32; 2]>,
    /// The rest of the place on the material, and its [`Kind`].
    pub kind: Vec<[f32; 2]>,
    pub tint: Vec<[f32; 4]>,
    pub bones: Vec<[u16; 4]>,
    pub shares: Vec<[f32; 4]>,
    pub faces: Vec<u32>,
}

impl Shape {
    pub fn push(&mut self, c: Corner) -> u32 {
        self.at.push(c.at.into());
        self.normal.push(c.normal.normalize_or(Vec3::Y).into());
        self.on.push([c.on.z, c.on.y]);
        self.kind.push([c.on.x, c.kind as u8 as f32]);
        self.tint.push([c.tint.x, c.tint.y, c.tint.z, c.open]);
        self.bones.push(c.carried.bones);
        self.shares.push(c.carried.shares);
        self.at.len() as u32 - 1
    }

    pub fn quad(&mut self, v: [u32; 4]) {
        self.faces.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }

    pub fn join(&mut self, o: &Self) {
        let n = self.at.len() as u32;
        self.at.extend(&o.at);
        self.normal.extend(&o.normal);
        self.on.extend(&o.on);
        self.kind.extend(&o.kind);
        self.tint.extend(&o.tint);
        self.bones.extend(&o.bones);
        self.shares.extend(&o.shares);
        self.faces.extend(o.faces.iter().map(|i| i + n));
    }

    /// A closed skin over rings of as many corners each, every ring going
    /// anticlockwise as seen from where the next ones are.
    pub fn rings(&mut self, rings: &[Vec<Corner>], closed: [bool; 2]) {
        let Some(n) = rings.first().map(|r| r.len() as u32) else {
            return;
        };
        let first = self.at.len() as u32;
        for c in rings.iter().flatten() {
            self.push(*c);
        }
        for k in 0..rings.len() as u32 - 1 {
            for j in 0..n {
                let (a, b) = (first + k * n + j, first + k * n + (j + 1) % n);
                self.quad([a, b, b + n, a + n]);
            }
        }
        for (end, shut) in closed.into_iter().enumerate() {
            if !shut {
                continue;
            }
            let k = if end == 0 { 0 } else { rings.len() - 1 };
            let ring = &rings[k];
            let mid = ring.iter().map(|c| c.at).sum::<Vec3>() / n as f32;
            let next = &rings[if end == 0 { 1 } else { k - 1 }];
            let away = mid - next.iter().map(|c| c.at).sum::<Vec3>() / n as f32;
            let start = self.at.len() as u32;
            for c in ring {
                self.push(Corner { normal: away, ..*c });
            }
            let c = self.push(Corner {
                at: mid,
                normal: away,
                ..ring[0]
            });
            for j in 0..n {
                let (a, b) = (start + j, start + (j + 1) % n);
                self.faces
                    .extend(if end == 0 { [c, b, a] } else { [c, a, b] });
            }
        }
    }
}
