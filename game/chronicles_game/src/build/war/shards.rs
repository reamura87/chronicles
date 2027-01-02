//! A house in pieces: its mesh cut up along the borders of its parts, with
//! something solid inside of the walls, so that nothing is hollow where it
//! broke. All of this is worked out on another thread.
use super::super::{
    frame::Land,
    kit::Kit,
    mesh,
    surface::Surface::{self, *},
    *,
};
use bevy::{
    asset::RenderAssetUsages,
    render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as Values},
};
use chronicles_build::{
    ruin::{Fall, Ruin, Sort, Stuff},
    storeys::BETWEEN,
};
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, Debug)]
struct Corner {
    p: Vec3,
    n: Vec3,
    uv: Vec2,
    skin: Vec2,
    col: Vec4,
}

impl Corner {
    fn lerp(self, o: Self, t: f32) -> Self {
        Self {
            p: self.p.lerp(o.p, t),
            n: self.n.lerp(o.n, t).normalize_or(self.n),
            uv: self.uv.lerp(o.uv, t),
            skin: self.skin,
            col: self.col.lerp(o.col, t),
        }
    }
}

/// Triangles with all they need to be drawn as part of a house.
#[derive(Clone, Debug, Default)]
pub struct Soup {
    v: Vec<Corner>,
    idx: Vec<u32>,
}

impl Soup {
    fn map_bays(&mut self, ruin: &Ruin, reverse: bool) {
        if let Some(f) = &ruin.frontage {
            for c in &mut self.v {
                c.p = f.map_position(c.p, reverse);
            }
        }
    }

    pub fn of(mesh: &Mesh) -> Self {
        let get = |a| mesh.attribute(a);
        let (
            Some(Values::Float32x3(pos)),
            Some(Values::Float32x3(nor)),
            Some(Values::Float32x2(uv)),
            Some(Values::Float32x2(skin)),
            Some(Values::Float32x4(col)),
            Some(Indices::U32(idx)),
        ) = (
            get(Mesh::ATTRIBUTE_POSITION),
            get(Mesh::ATTRIBUTE_NORMAL),
            get(Mesh::ATTRIBUTE_UV_0),
            get(Mesh::ATTRIBUTE_UV_1),
            get(Mesh::ATTRIBUTE_COLOR),
            mesh.indices(),
        )
        else {
            return Self::default();
        };
        let v = (0..pos.len())
            .map(|i| Corner {
                p: pos[i].into(),
                n: nor[i].into(),
                uv: uv[i].into(),
                skin: skin[i].into(),
                col: col[i].into(),
            })
            .collect();
        Self {
            v,
            idx: idx.clone(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    fn fan(&mut self, all: &[Corner]) {
        if all.len() < 3 {
            return;
        }
        let first = self.v.len() as u32;
        self.v.extend_from_slice(all);
        for i in 1..all.len() as u32 - 1 {
            self.idx.extend([first, first + i, first + i + 1]);
        }
    }

    /// Put another one into it, somewhere else.
    pub fn add(&mut self, o: &Soup, at: &Transform) {
        let first = self.v.len() as u32;
        if *at == Transform::IDENTITY {
            self.v.extend_from_slice(&o.v);
        } else {
            self.v.extend(o.v.iter().map(|c| Corner {
                p: at.transform_point(c.p),
                n: at.rotation * c.n,
                ..*c
            }));
        }
        self.idx.extend(o.idx.iter().map(|i| i + first));
    }

    /// Black with soot, and glowing where it still burns.
    /// `burnt` tells for places round about how black it is there and how high
    /// the flames are; between them one goes over into the other.
    fn sear(&mut self, from: usize, burnt: &[(Vec3, f32, f32)]) {
        if burnt.iter().all(|b| b.1 <= 0. && b.2 <= 0.) {
            return;
        }
        for c in &mut self.v[from..] {
            let mut sum = Vec3::ZERO;
            for (at, char, flame) in burnt {
                let w = (at.distance_squared(c.p) + 0.08).powi(-2);
                sum += Vec3::new(*char, *flame, 1.) * w;
            }
            let (char, flame) = (sum.x / sum.z, sum.y / sum.z);
            let dark = 1. - 0.93 * (char * 1.6).min(1.);
            c.col *= Vec4::new(dark, dark, dark, 1.);
            c.skin.y = c.skin.y.max(0.10 * flame * (1. - dark));
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.v.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(a, b), c| (a.min(c.p), b.max(c.p)),
        )
    }

    pub fn mesh(self) -> Mesh {
        if self.idx.is_empty() {
            return Kit::new(1., false, false).mesh();
        }
        // Each corner of a scorched house used to be read in five passes.
        let n = self.v.len();
        let [mut pos, mut nor] = [(); 2].map(|_| Vec::with_capacity(n));
        let [mut uv, mut skin] = [(); 2].map(|_| Vec::with_capacity(n));
        let mut col = Vec::with_capacity(n);
        for c in &self.v {
            pos.push(c.p.to_array());
            nor.push(c.n.to_array());
            uv.push(c.uv.to_array());
            skin.push(c.skin.to_array());
            col.push(c.col.to_array());
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, skin)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// A block of wall or floor without holes.
#[derive(Clone, Debug)]
struct Solid {
    /// Its faces, anticlockwise as seen, and which cut each came from.
    faces: Vec<(Option<usize>, Vec<Vec3>)>,
    skin: Surface,
    tint: Vec3,
}

impl Solid {
    fn block(mid: Vec3, half: Vec3, skin: Surface, tint: Vec3) -> Self {
        let p = |x: f32, y: f32, z: f32| mid + half * Vec3::new(x, y, z);
        let (a, b) = (-1., 1.);
        let faces = [
            [p(a, a, b), p(b, a, b), p(b, b, b), p(a, b, b)],
            [p(b, a, a), p(a, a, a), p(a, b, a), p(b, b, a)],
            [p(b, a, b), p(b, a, a), p(b, b, a), p(b, b, b)],
            [p(a, a, a), p(a, a, b), p(a, b, b), p(a, b, a)],
            [p(a, b, b), p(b, b, b), p(b, b, a), p(a, b, a)],
            [p(a, a, a), p(b, a, a), p(b, a, b), p(a, a, b)],
        ];
        Self {
            faces: faces.into_iter().map(|f| (None, f.to_vec())).collect(),
            skin,
            tint,
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        self.faces.iter().flat_map(|f| &f.1).fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(a, b), p| (a.min(*p), b.max(*p)),
        )
    }

    /// What of it lies where `n` · p is less than `d`.
    fn clip(&self, n: Vec3, d: f32, by: usize) -> Option<Self> {
        let far = |p: Vec3| p.dot(n) - d;
        let points = || self.faces.iter().flat_map(|f| &f.1);
        if points().all(|p| far(*p) <= 1e-5) {
            return Some(self.clone());
        }
        if points().all(|p| far(*p) >= -1e-5) {
            return None;
        }
        let mut rim: Vec<Vec3> = Vec::new();
        let mut faces = Vec::with_capacity(self.faces.len() + 1);
        for (cut, f) in &self.faces {
            let mut out = Vec::with_capacity(f.len() + 1);
            for (i, &a) in f.iter().enumerate() {
                let b = f[(i + 1) % f.len()];
                let (u, v) = (far(a), far(b));
                if u <= 0. {
                    out.push(a);
                }
                if (u < 0.) != (v < 0.) && u != v {
                    let p = a.lerp(b, u / (u - v));
                    out.push(p);
                    if rim.iter().all(|q| q.distance_squared(p) > 1e-8) {
                        rim.push(p);
                    }
                }
            }
            if out.len() >= 3 {
                faces.push((*cut, out));
            }
        }
        if rim.len() >= 3 {
            let mid = rim.iter().sum::<Vec3>() / rim.len() as f32;
            let u = n.any_orthonormal_vector();
            let v = n.cross(u);
            let turn = |p: &Vec3| (*p - mid).dot(v).atan2((*p - mid).dot(u));
            rim.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
            faces.push((Some(by), rim));
        }
        Some(Self { faces, ..*self })
    }

    /// Draw the faces it was broken along, if `open` says they are seen.
    fn show(&self, out: &mut Soup, open: impl Fn(usize) -> bool) {
        for (cut, f) in &self.faces {
            if !cut.is_some_and(&open) {
                continue;
            }
            let n = (f[1] - f[0]).cross(f[2] - f[0]).normalize_or(Vec3::Y);
            let u = n.any_orthonormal_vector();
            let v = n.cross(u);
            let all: Vec<Corner> = f
                .iter()
                .map(|&p| Corner {
                    p,
                    // Broken edges are rough and catch the light unevenly.
                    n: (n + 0.35 * (p * 37.).to_array().map(f32::sin).into_vec()).normalize(),
                    uv: Vec2::new(p.dot(u), p.dot(v)) / self.skin.span(),
                    skin: Vec2::new(self.skin as u8 as f32, 0.),
                    col: self.tint.extend(0.8),
                })
                .collect();
            out.fan(&all);
        }
    }
}

trait IntoVec {
    fn into_vec(self) -> Vec3;
}
impl IntoVec for [f32; 3] {
    fn into_vec(self) -> Vec3 {
        self.into()
    }
}

/// One part of a house, or one piece of that.
#[derive(Clone, Debug, Default)]
pub struct Shard {
    soup: Soup,
    solids: Vec<Solid>,
}

fn between(a: Vec3, b: Vec3) -> (Vec3, f32) {
    let n = b - a;
    (n, n.dot((a + b) * 0.5))
}

/// Give every triangle and every block to the seed that is nearest, and cut
/// those that lie on a border.
fn carve(
    soup: &Soup,
    solids: &[Solid],
    seeds: &[Vec3],
    nearest: impl Fn(Vec3) -> usize,
) -> Vec<Shard> {
    let mut out = vec![Shard::default(); seeds.len()];
    let mut new: Vec<HashMap<u32, u32>> = vec![HashMap::new(); seeds.len()];
    let own: Vec<usize> = soup.v.iter().map(|c| nearest(c.p)).collect();
    /// Nothing narrower than this is looked for.
    const FINE: f32 = 0.45;
    for t in soup.idx.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]];
        let who = own[a as usize];
        if own[b as usize] == who && own[c as usize] == who {
            let s = &mut out[who].soup;
            for i in [a, b, c] {
                let k = *new[who].entry(i).or_insert_with(|| {
                    s.v.push(soup.v[i as usize]);
                    s.v.len() as u32 - 1
                });
                s.idx.push(k);
            }
            continue;
        }
        let tri = [a, b, c].map(|i| soup.v[i as usize]);
        let long = (tri[0].p.distance(tri[1].p))
            .max(tri[1].p.distance(tri[2].p))
            .max(tri[2].p.distance(tri[0].p));
        let n = (long / FINE).ceil().clamp(1., 24.) as i32;
        let mut all: BTreeSet<usize> = [a, b, c].map(|i| own[i as usize]).into();
        for i in 0..=n {
            for j in 0..=n - i {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let p = tri[0].p + (tri[1].p - tri[0].p) * u + (tri[2].p - tri[0].p) * v;
                all.insert(nearest(p));
            }
        }
        for &i in &all {
            let mut poly = tri.to_vec();
            for &j in all.iter().filter(|j| **j != i) {
                let (n, d) = between(seeds[i], seeds[j]);
                let mut next = Vec::with_capacity(poly.len() + 1);
                for (k, &p) in poly.iter().enumerate() {
                    let q = poly[(k + 1) % poly.len()];
                    let (u, v) = (p.p.dot(n) - d, q.p.dot(n) - d);
                    if u <= 0. {
                        next.push(p);
                    }
                    if (u < 0.) != (v < 0.) && u != v {
                        next.push(p.lerp(q, u / (u - v)));
                    }
                }
                poly = next;
                if poly.len() < 3 {
                    break;
                }
            }
            out[i].soup.fan(&poly);
        }
    }
    for s in solids {
        let (low, high) = s.bounds();
        let size = high - low;
        let steps = (size / FINE).ceil().max(Vec3::ONE).as_ivec3();
        let mut all = BTreeSet::new();
        for i in 0..=steps.x {
            for j in 0..=steps.y {
                for k in 0..=steps.z {
                    let t = Vec3::new(i as f32, j as f32, k as f32) / steps.as_vec3();
                    all.insert(nearest(low + size * t));
                }
            }
        }
        for &i in &all {
            let piece = all
                .iter()
                .filter(|j| **j != i)
                .try_fold(s.clone(), |p, &j| {
                    let (n, d) = between(seeds[i], seeds[j]);
                    p.clip(n, d, j)
                });
            out[i].solids.extend(piece);
        }
    }
    out
}

/// What the inside of its walls looks like, and of its floors.
pub fn inside(stuff: Stuff) -> (Surface, Vec3) {
    match stuff {
        Stuff::Hide => (Pole, Vec3::splat(0.9)),
        Stuff::Timber => (Daub, Vec3::new(0.86, 0.82, 0.76)),
        Stuff::Masonry => (Brick, Vec3::new(1., 0.94, 0.88)),
        Stuff::Ashlar => (Rubble, Vec3::splat(1.02)),
    }
}

/// Cut a whole house into its parts.
pub fn split(bp: &Blueprint, land: &Land, ruin: &Ruin, fine: bool) -> Vec<Shard> {
    let made = mesh::raise(bp, land, 1., false, fine);
    let mut all = Soup::of(&made.shell);
    all.add(&Soup::of(&made.roof), &Transform::IDENTITY);
    // Cut and scorch beside the logical wall blocks. Place each fragment
    // back on the frontage before measuring its physical bounds.
    all.map_bays(ruin, true);
    let mut solids = Vec::new();
    if ruin.stuff != Stuff::Hide {
        let (skin, tint) = inside(ruin.stuff);
        solids.extend(
            ruin.blocks()
                .into_iter()
                .map(|(mid, half)| Solid::block(mid, half, skin, tint)),
        );
    }
    for p in &ruin.parts {
        // The boards between two storeys.
        if p.band == 0 || p.band % 2 == 1 || p.sort == Sort::Roof || bp.purpose.sacred() {
            continue;
        }
        let y = ruin.floor + f32::from(p.band) * ruin.half_rise - BETWEEN * 0.5;
        let mid = Vec3::new(f32::from(p.cell.0) + 0.5, y, f32::from(p.cell.1) + 0.5);
        let half = Vec3::new(0.5, (BETWEEN * 0.5 - 0.02).max(0.02), 0.5);
        solids.push(Solid::block(mid, half, Timber, Vec3::splat(0.8)));
    }
    let hearts: Vec<Vec3> = ruin.parts.iter().map(|p| p.heart).collect();
    carve(&all, &solids, &hearts, |p| ruin.nearest(p))
}

/// Something that has come loose, about its own middle.
pub struct Loose {
    pub soup: Soup,
    pub at: Vec3,
    pub half: Vec3,
    pub mass: f32,
    pub part: usize,
    pub after: u8,
    pub push: Vec3,
}

pub struct Look {
    pub stands: Mesh,
    pub loose: Vec<Loose>,
    /// Parts there was no room for as pieces: they are rubble at once.
    pub dust: Vec<Fall>,
    pub changed: u32,
}

/// What of the house stands, and what of it falls, in no more than `most`
/// pieces.
pub fn look(shards: &[Shard], ruin: &Ruin, falls: Vec<Fall>, most: usize, seed: u64) -> Look {
    let mut stands = Soup::default();
    // Only reserve the visible exterior. Solids may expose extra faces
    // where neighbouring sections have already collapsed.
    let (vertices, indices) = shards
        .iter()
        .zip(&ruin.parts)
        .filter(|(_, part)| part.stands())
        .fold((0, 0), |(v, i), (shard, _)| {
            (v + shard.soup.v.len(), i + shard.soup.idx.len())
        });
    stands.v.reserve(vertices);
    stands.idx.reserve(indices);
    let mut burnt = Vec::new();
    for (i, p) in ruin.parts.iter().enumerate() {
        if !p.stands() {
            continue;
        }
        let from = stands.v.len();
        stands.add(&shards[i].soup, &Transform::IDENTITY);
        for s in &shards[i].solids {
            s.show(&mut stands, |j| !ruin.parts[j].stands());
        }
        let own = |p: &chronicles_build::ruin::Part| (p.heart, p.char(), p.flame());
        burnt.clear();
        burnt.push(own(p));
        burnt.extend(ruin.neighbours(i).map(|n| own(&ruin.parts[n])));
        stands.sear(from, &burnt);
    }
    stands.map_bays(ruin, false);
    let mut out = Look {
        stands: stands.mesh(),
        loose: Vec::new(),
        dust: Vec::new(),
        changed: ruin.changed,
    };
    let each = (most / falls.len().max(1)).clamp(1, 4);
    for f in falls {
        let shard = &shards[f.part];
        let p = &ruin.parts[f.part];
        if out.loose.len() + each > most || p.mass < 4. {
            out.dust.push(f);
            continue;
        }
        let own = seed ^ (f.part as u64) << 17;
        let mut pieces = if each == 1 || p.mass < 60. {
            vec![shard.clone()]
        } else {
            let r = |k: i32, c: i32| super::super::kit::roll(own, k, c) - 0.5;
            let seeds: Vec<Vec3> = (0..each as i32)
                .map(|k| p.heart + Vec3::new(r(k, 1), 0.9 * r(k, 2), r(k, 3)))
                .collect();
            let near = |q: Vec3| {
                let far = |i: &usize| seeds[*i].distance_squared(q);
                (0..seeds.len())
                    .min_by(|a, b| far(a).total_cmp(&far(b)))
                    .unwrap_or(0)
            };
            carve(&shard.soup, &shard.solids, &seeds, near)
        };
        pieces.retain(|s| !s.soup.is_empty() || !s.solids.is_empty());
        let n = pieces.len().max(1) as f32;
        for s in pieces {
            let mut soup = s.soup;
            for b in &s.solids {
                b.show(&mut soup, |_| true);
            }
            if soup.is_empty() {
                continue;
            }
            soup.sear(0, &[(p.heart, p.char(), 0.)]);
            soup.map_bays(ruin, false);
            let (low, high) = soup.bounds();
            let mid = (low + high) * 0.5;
            for c in &mut soup.v {
                c.p -= mid;
            }
            out.loose.push(Loose {
                soup,
                at: mid,
                // It is no full box.
                half: (high - low) * 0.42,
                mass: p.mass / n,
                part: f.part,
                after: f.after,
                push: f.push,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(s: &Soup) -> f32 {
        s.idx
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| s.v[i as usize].p);
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    }

    #[test]
    fn pieces_return_to_their_curved_frontage() {
        use chronicles_build::district::{District, Land as Use, Sketch};
        let mut street = Sketch::default();
        for (z, left) in [0, 1, 2, 2, 1, 0].into_iter().enumerate() {
            for x in left..left + 4 {
                street.put((x, z as i32), Use::House);
            }
        }
        let plan = street
            .compose(
                &District::default(),
                Era::Medieval,
                CultureKey::RiverCurrent,
                12,
            )
            .unwrap();
        let bp = &plan.buildings[0];
        let ruin = Ruin::new(bp);
        assert!(ruin.frontage.is_some());
        let flat = Land::flat();
        let original = mesh::raise(bp, &flat, 1., false, false);
        let mut all = Soup::of(&original.shell);
        all.add(&Soup::of(&original.roof), &Transform::IDENTITY);
        let pieces = split(bp, &flat, &ruin, false);
        let rebuilt = Soup::of(&look(&pieces, &ruin, Vec::new(), 0, 12).stands);
        let (lo, hi) = all.bounds();
        let (a, b) = rebuilt.bounds();
        assert!(lo.distance(a) < 0.01 && hi.distance(b) < 0.01);
    }

    #[test]
    fn a_house_in_pieces_is_still_the_whole_house() {
        let bp = generate_house(
            11,
            Era::Medieval,
            CultureKey::RiverCurrent,
            GroundPoint { x: 0, z: 0 },
            HousePreset::FamilyHome,
        );
        let land = Land::new(|_, _| 0.);
        let mut ruin = Ruin::new(&bp);
        let made = mesh::raise(&bp, &land, 1., false, false);
        let whole = area(&Soup::of(&made.shell)) + area(&Soup::of(&made.roof));
        let t = std::time::Instant::now();
        let shards = split(&bp, &land, &ruin, false);
        println!("split in {:?}, {} parts", t.elapsed(), shards.len());
        let parts: f32 = shards.iter().map(|s| area(&s.soup)).sum();
        assert!((parts / whole - 1.).abs() < 0.002, "{parts} of {whole}");
        // Broken faces look out of what they belong to.
        for s in shards.iter().flat_map(|s| &s.solids) {
            let (low, high) = s.bounds();
            let mid = (low + high) * 0.5;
            let holds: f32 = s
                .faces
                .iter()
                .flat_map(|(_, f)| (1..f.len() - 1).map(move |i| [f[0], f[i], f[i + 1]]))
                .map(|[a, b, c]| (a - mid).dot((b - mid).cross(c - mid)) / 6.)
                .sum();
            assert!(holds > -1e-6, "inside out: {holds}");
        }
        // A stone through the middle: what falls and what stands make a house.
        let from = Vec3::new(-3., ruin.floor + ruin.half_rise * 1.5, 2.5);
        let blow = ruin.strike(from, Vec3::X * 28., 110.);
        assert!(!blow.falls.is_empty());
        let n = blow.falls.len();
        let look = look(&shards, &ruin, blow.falls, 160, 5);
        assert!(!look.loose.is_empty() && look.loose.len() <= 160);
        println!("{n} parts fall as {} pieces", look.loose.len());
        assert!(look.stands.count_vertices() > 100);
        assert!(look.loose.iter().all(|l| l.half.max_element() < 2.6));
    }
}
