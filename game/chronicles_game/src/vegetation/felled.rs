//! A tree that has been cut down: the very tree that stood there, taken
//! apart at the cut. The stump keeps its roots, the trunk its bark and
//! boughs, and both show the wood where the axe went through.
use super::*;

/// Where the last fibres hold, across the trunk from -1 to 1. The axe comes
/// from the near side and goes most of the way.
const HINGE: f32 = 0.36;
const SIDES: usize = 20;

pub(crate) struct Bough {
    pub wood: Mesh,
    pub leaves: Option<Mesh>,
}

pub(crate) struct Felled {
    pub stump: Mesh,
    pub stump_cut: Mesh,
    /// Trunk and boughs, relative to the hinge they turn about.
    pub trunk: Mesh,
    pub trunk_cut: Mesh,
    /// Taken off one after the other when the trunk is cleared.
    pub boughs: Vec<Bough>,
    /// From the foot of the tree.
    pub hinge: Vec3,
    pub height: f32,
    pub radius: f32,
    pub bark: Vec3,
    pub wood: Vec3,
    /// One of its leaves, to come down after it.
    pub leaf: Option<Mesh>,
}

/// The two faces an axe leaves: each falls away from the hinge, where the
/// fibres tore.
struct Cut {
    dir: Vec3,
    height: f32,
    r: f32,
    seed: u64,
}

impl Cut {
    fn hash(&self, a: f32, b: f32, salt: u64) -> f32 {
        land().hash(a.floor() as i32, b.floor() as i32, self.seed ^ salt)
    }
    /// How far a face has moved away from the hinge, at a place on the
    /// trunk's section. The strokes leave shallow steps.
    fn slope(&self, q: Vec2, salt: u64) -> f32 {
        let d = q.x - HINGE;
        let fall = if d < 0. { -0.62 * d } else { 0.45 * d };
        let stroke = self.hash(q.y * 2.6 + 9., d * 3.1 + 9., salt) - 0.5;
        self.r * (fall + 0.11 * stroke * (d.abs() * 5.).min(1.))
    }
    fn splinter(&self, q: Vec2, salt: u64) -> f32 {
        let near = 1. - (q.x - HINGE).abs() / 0.17;
        if near <= 0. {
            return 0.;
        }
        let torn = self.hash(q.y * 8. + 40., 3., salt);
        self.r * near * (0.08 + 0.95 * torn * torn * torn)
    }
    fn below(&self, q: Vec2) -> f32 {
        self.height - self.slope(q, 71) + self.splinter(q, 72)
    }
    fn above(&self, q: Vec2) -> f32 {
        self.height + 0.012 + self.slope(q, 73) - 0.5 * self.splinter(q, 74)
    }
    /// A place on the section: along the fall, and across it.
    fn section(&self, p: Vec3) -> Vec2 {
        Vec2::new(p.dot(self.dir), p.dot(self.dir.cross(Vec3::Y))) / self.r
    }
}

/// How the cut wood is tinted.
fn flesh(kind: Species) -> Vec3 {
    Vec3::from_array(match kind {
        Oak | Olive => [0.84, 0.76, 0.68],
        Birch | Maple => [1.08, 1.04, 0.98],
        Pine | Spruce | Cypress => [1.04, 0.93, 0.74],
        Sakura => [1.02, 0.80, 0.70],
        Banyan | Fern | Palm => [0.88, 0.84, 0.70],
        Cactus => [0.52, 0.86, 0.38],
        Snag => [0.68, 0.62, 0.55],
        _ => [0.96, 0.88, 0.76],
    })
}

/// The tree as it stands in the world, from what is known of its place.
fn standing(prop: terrain::Prop, root: Vec3, zone: biome::Zone) -> Tree {
    Tree::grow(prop, root, Species::habitat(zone))
}

fn height_of_cut(tree: &Tree) -> f32 {
    (tree.height * 0.13)
        .clamp(0.42, 0.90)
        .max(1.25 * tree.radius + 0.12)
        .min(tree.height * 0.4)
}

type Rim = [Vec3; SIDES];

impl Tree {
    fn cut(&self, dir: Vec3) -> Cut {
        let height = height_of_cut(self);
        let t = height / self.height;
        let middle = self.spine(t);
        let ring = self.ring(t, false);
        let r = ring
            .iter()
            .map(|(p, ..)| p.xz().distance(middle.xz()))
            .sum::<f32>()
            / SIDES as f32;
        Cut {
            dir,
            height,
            r,
            seed: (self.random(9100) * 65536.) as u64,
        }
    }

    /// The bark where it meets the cut.
    fn rim(&self, cut: &Cut, face: impl Fn(Vec2) -> f32) -> Rim {
        let t = cut.height / self.height;
        let middle = self.spine(t);
        let ring = self.ring(t, false);
        std::array::from_fn(|j| {
            let y = face(cut.section(ring[j].0 - middle));
            self.ring(y / self.height, false)[j].0
        })
    }

    /// The end of the wood, with its rings.
    fn face(&self, cut: &Cut, rim: &Rim, up: bool, tint: Vec3) -> Cards {
        const STEPS: [f32; 10] = [0., 0.13, 0.25, 0.37, 0.49, 0.61, 0.73, 0.84, 0.93, 1.];
        let mut out = Cards::default();
        let middle = self.spine(cut.height / self.height);
        let edge: Vec<Vec3> = (0..2 * SIDES)
            .map(|j| {
                let (a, b) = (rim[j / 2], rim[(j / 2 + 1) % SIDES]);
                a.lerp(b, 0.5 * (j % 2) as f32)
            })
            .collect();
        let point = |j: usize, k: usize| {
            let f = STEPS[k];
            let e = edge[j % edge.len()];
            let mut p = middle.lerp(e, f);
            let q = cut.section((p - middle).with_y(0.));
            let y = self.base.y + if up { cut.below(q) } else { cut.above(q) };
            // Meet the bark exactly.
            p.y = y + (e.y - y) * terrain::smooth((f - 0.84) / 0.16);
            let a = TAU * j as f32 / edge.len() as f32;
            (p, [0.25 + 0.246 * f * a.cos(), 0.5 + 0.492 * f * a.sin()])
        };
        for k in 1..STEPS.len() {
            for j in 0..edge.len() {
                let corners = [
                    point(j, k - 1),
                    point(j, k),
                    point(j + 1, k),
                    point(j + 1, k - 1),
                ];
                for tri in [[0, 2, 1], [0, 3, 2]] {
                    if k == 1 && tri == [0, 3, 2] {
                        continue;
                    }
                    let mut t = tri.map(|i| corners[i]);
                    if !up {
                        t.swap(1, 2);
                    }
                    let n = (t[1].0 - t[0].0).cross(t[2].0 - t[0].0);
                    let n = n.normalize_or(if up { Vec3::Y } else { Vec3::NEG_Y });
                    let n = if (n.y > 0.) == up { n } else { -n };
                    for (p, uv) in t {
                        out.batch.vertex(p, n, tint);
                        out.uv.push(uv);
                        out.tangents.push([1., 0., 0., if up { -1. } else { 1. }]);
                    }
                }
            }
        }
        out
    }

    /// Bark from the ground up to the cut.
    fn stub(&self, out: &mut Batch, rim: &Rim) {
        let start = out.begin_patch();
        const ROWS: usize = 6;
        for i in 0..=ROWS {
            let f = i as f32 / ROWS as f32;
            for j in 0..=SIDES {
                let top = rim[j % SIDES];
                let t = (top.y - self.base.y) * f / self.height;
                let (p, n, c) = self.ring(t, i == 0)[j % SIDES];
                let p = if i == ROWS { top } else { p };
                out.bark(
                    p,
                    n,
                    self.weathered(n, c, t, j, 1.),
                    j as f32 / SIDES as f32,
                    f,
                );
            }
            if i > 0 {
                out.bark_strip(start + ((i - 1) * (SIDES + 1)) as u32, SIDES as u32);
            }
        }
    }
}

/// Take a standing tree apart into `sets` of boughs and the rest. `dir` is
/// where it falls.
pub(crate) fn fell(
    prop: terrain::Prop,
    root: Vec3,
    dir: Vec2,
    zone: biome::Zone,
    control: &direct::Control,
    sets: usize,
) -> Felled {
    let tree = standing(prop, root, zone);
    let dir = Vec3::new(dir.x, 0., dir.y).normalize_or(Vec3::X);
    let cut = tree.cut(dir);
    let middle = tree.spine(cut.height / tree.height);
    let hinge = middle.with_y(root.y + cut.height) + dir * (HINGE * cut.r);
    let tint = flesh(tree.kind);

    let rim = tree.rim(&cut, |q| cut.below(q));
    let mut stump = Batch::default();
    tree.stub(&mut stump, &rim);
    let earth = control
        .is_home_tile(terrain::chunk(root.x, root.z))
        .then_some(&control.earth);
    // Nothing may stick out of the cut.
    let lowest = rim.iter().map(|p| p.y - root.y).fold(f32::MAX, f32::min);
    tree.roots(
        &mut stump,
        earth,
        (lowest - 0.6 * cut.r).max(0.02) / tree.height,
    );
    let mut stump_cut = tree.face(&cut, &rim, true, tint);
    stump.shift(-root);
    stump_cut.batch.shift(-root);

    let rim = tree.rim(&cut, |q| cut.above(q));
    let mut trunk = Batch::default();
    tree.bole(&mut trunk, Some(&rim));
    trunk.lever(root, tree.height);
    let mut trunk_cut = tree.face(&cut, &rim, false, tint);
    trunk.shift(-hinge);
    trunk_cut.batch.shift(-hinge);

    // Every bough goes with the leaves that are nearest to it.
    let forks: Vec<_> = (0..tree.count).map(|i| tree.fork(i)).collect();
    let owner = |p: Vec3| {
        let p = p + hinge;
        let far = |&(a, b, _): &(Vec3, Vec3, Vec3)| {
            let along = b - a;
            let t = (p - a).dot(along) / along.length_squared().max(1e-4);
            p.distance_squared(a + along * t.clamp(0., 1.))
        };
        let near = forks
            .iter()
            .enumerate()
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map_or(0, |(i, _)| i);
        near * sets / forks.len().max(1)
    };
    let mut wood = Batch::default();
    tree.boughs(&mut wood);
    wood.lever(root, tree.height);
    wood.shift(-hinge);
    let mut leaves = Cards::default();
    tree.shade(&mut leaves, true, control.water.desert);
    leaves.batch.lever(root, tree.height);
    leaves.batch.shift(-hinge);
    leaves.tangents.resize(leaves.uv.len(), [1., 0., 0., 1.]);
    let crowns = leaves.batch.sorted(sets, owner);
    let boughs = wood
        .sorted(sets, owner)
        .into_iter()
        .zip(crowns)
        .map(|((wood, _), (batch, from))| {
            let pick = |i: &u32| *i as usize;
            let crown = Cards {
                batch,
                uv: from.iter().map(|i| leaves.uv[pick(i)]).collect(),
                tangents: from.iter().map(|i| leaves.tangents[pick(i)]).collect(),
                lean: false,
            };
            Bough {
                wood: wood.mesh(),
                leaves: (!crown.uv.is_empty()).then(|| crown.mesh()),
            }
        })
        .collect();
    let leafy = !matches!(tree.kind, Snag | Cactus);
    Felled {
        stump: stump.mesh(),
        stump_cut: stump_cut.mesh(),
        trunk: trunk.mesh(),
        trunk_cut: trunk_cut.mesh(),
        boughs,
        hinge: hinge - root,
        height: tree.height,
        radius: tree.radius,
        bark: tree.bark,
        wood: tint,
        leaf: leafy.then(|| {
            let mut one = Cards::default();
            let tile = foliage::leaf_tile(tree.kind);
            one.card(
                tile,
                Vec3::Z * -0.07,
                Vec3::Z * 0.14,
                Vec3::X * 0.04,
                tree.leaves * 1.2,
            );
            one.mesh()
        }),
    }
}

/// The open cut in a tree that still stands, relative to its root. `side`
/// points to who swings the axe.
pub(crate) fn wound(
    prop: terrain::Prop,
    root: Vec3,
    side: Vec2,
    zone: biome::Zone,
    depth: f32,
) -> Mesh {
    let tree = standing(prop, root, zone);
    let height = height_of_cut(&tree);
    let middle = tree.spine(height / tree.height);
    let toward = side.y.atan2(side.x);
    let tint = flesh(tree.kind);
    // The trunk as it is drawn: straight between its fifteen rings.
    let rings: Vec<_> = (0..5).map(|i| tree.ring(i as f32 / 14., i == 0)).collect();
    // On the bark, at an angle around the trunk.
    let on = |angle: f32, y: f32| {
        let t = (y / tree.height).max(0.) * 14.;
        let i = (t as usize).min(3);
        let a = (angle - tree.prop.tint - 0.63 * t / 14.).rem_euclid(TAU) / TAU * SIDES as f32;
        let (j, k) = (a as usize % SIDES, (a as usize + 1) % SIDES);
        let on = |i: usize| rings[i][j].0.lerp(rings[i][k].0, a.fract());
        let p = on(i).lerp(on(i + 1), (t - i as f32).min(1.));
        let out = (p - middle).with_y(0.).normalize_or_zero();
        (p + out * 0.018, out)
    };
    let mut out = Cards::default();
    const ACROSS: usize = 14;
    let wide = 0.45 + 0.75 * depth;
    let tall = tree.radius * (0.42 + 0.75 * depth);
    // Rim, face, crease, face, rim. The crease lies in the dark.
    let rows = [
        (-1., 0.55, 0.9),
        (-0.42, 0.75, 1.),
        (0., 0.0, 0.33),
        (0.42, -0.75, 0.62),
        (1., -0.55, 0.52),
    ];
    let mut grid = Vec::new();
    for i in 0..=ACROSS {
        let u = 2. * i as f32 / ACROSS as f32 - 1.;
        let open = (1. - u * u).sqrt() * (0.86 + 0.14 * (i as f32 * 2.7).sin());
        for (v, lean, light) in rows {
            let (p, n) = on(
                toward + u * wide,
                root.y - tree.base.y + height + v * tall * open,
            );
            let n = (n * 0.62 + Vec3::Y * lean).normalize();
            let uv = [0.52 + 0.46 * (0.5 + 0.5 * u), 0.5 + 0.21 * v];
            grid.push((p - root, n, tint * light, uv));
        }
    }
    for i in 0..ACROSS {
        for k in 0..rows.len() - 1 {
            let at = |i: usize, k: usize| grid[i * rows.len() + k];
            let (a, b, c, d) = (at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1));
            for (p, n, tint, uv) in [a, c, b, a, d, c] {
                out.batch.vertex(p, n, tint);
                out.uv.push(uv);
                out.tangents
                    .push(n.cross(Vec3::Y).normalize_or(Vec3::X).extend(1.).to_array());
            }
        }
    }
    out.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(m: &Mesh) -> (usize, Vec3, Vec3) {
        let at = m
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(at.iter().flatten().all(|v| v.is_finite()));
        let (lo, hi) = at.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| {
            (lo.min(p.into()), hi.max(p.into()))
        });
        (m.indices().map_or(at.len(), |i| i.len()), lo, hi)
    }

    #[test]
    fn a_felled_tree_is_the_tree_that_stood_there() {
        let control = direct::Control::default();
        let props = (-2..=2).flat_map(|i| land().props(i, 1));
        let mut seen = 0;
        for prop in props.filter(|p| !p.rock).take(12) {
            let tree = Tree::living(prop, &control);
            let Some(tree) = tree else { continue };
            let zone = control.water.ecology.zone(
                control.zone(),
                scene_units(prop.x),
                scene_units(prop.z),
            );
            let grown = control.water.ecology.tree(prop);
            let down = fell(grown, tree.base, Vec2::X, zone, &control, 2);
            assert_eq!((down.height, down.radius), (tree.height, tree.radius));
            // Every bough and every leaf is still there, folded as it was.
            let mut leaves = Cards::default();
            tree.shade(&mut leaves, true, control.water.desert);
            let whole = if leaves.uv.is_empty() {
                0
            } else {
                sizes(&leaves.mesh()).0
            };
            let parts: usize = down
                .boughs
                .iter()
                .filter_map(|b| b.leaves.as_ref())
                .map(|m| sizes(m).0)
                .sum();
            assert_eq!(parts, whole);
            // The stump stays below the trunk and both show their wood.
            let (_, _, top) = sizes(&down.stump_cut);
            let (_, low, _) = sizes(&down.trunk);
            assert!(top.y > 0.15 && top.y < 2.2, "{top}");
            assert!(low.y + down.hinge.y > 0.15, "{low}");
            assert!(sizes(&down.trunk_cut).0 > 600);
            let mesh = wound(grown, tree.base, Vec2::Y, zone, 0.5);
            assert!(sizes(&mesh).0 > 100);
            seen += 1;
        }
        assert!(seen > 3);
    }
}
