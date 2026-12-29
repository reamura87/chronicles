//! One mipmapped atlas for the entire flock. Pigment comes from the mesh,
//! relief, fibre direction and the wet/dry specular response from this atlas.
use crate::{ground_art, terrain};
use bevy::{
    prelude::*,
    render::{
        mesh::Indices,
        render_resource::{PrimitiveTopology, TextureFormat},
    },
};
use std::f32::consts::TAU;

#[derive(Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Surface {
    #[default]
    Fur,
    Feather,
    Skin,
    Tiger,
    Eye,
    Shank,
    Face,
    Tabby,
    TigerLeg,
    Mane(u16, u16),
}

const TILE: usize = 256;
const SIDE: usize = TILE * 2;

pub(super) fn material(images: &mut Assets<Image>) -> StandardMaterial {
    let mut relief = vec![0.; SIDE * SIDE];
    let mut color = Vec::with_capacity(SIDE * SIDE * 4);
    let mut packed = Vec::with_capacity(SIDE * SIDE * 4);
    let region = terrain::land();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let u = (x % TILE) as f32 / TILE as f32;
            let v = (y % TILE) as f32 / TILE as f32;
            let noise = |u, v, n, m, seed| ground_art::field(region, u, v, n, m, seed);
            let grain = region.hash(x as i32, y as i32, 5341);
            let mut alpha = 255;
            let (tone, h, rough) = match (x / TILE, y / TILE) {
                (1, 1) if x >= 384 => {
                    // Fur radiating from the nose, with separate forehead
                    // branches, eye rings and curved cheek bars on a tiger.
                    let a = (x as f32 - 401.) / 94.;
                    let b = (y as f32 - 272.) / 224.;
                    let grainline = noise(a - b * 0.46, b, 64, 19, 5460);
                    let broken = 0.013 * grainline + 0.026 * noise(a, b, 7, 9, 5461);
                    let brow = (b - 0.72 - 0.08 * a + broken) * 11.;
                    let bars = (a - 0.52 * b + broken + 0.08 * (b * 14.).sin()) * 5.6;
                    let crown = terrain::smooth((b - 0.65 - a * 0.08) * 16.)
                        * terrain::smooth((0.64 - a) * 7.);
                    let cheek = terrain::smooth((a - 0.56) * 9.) * terrain::smooth((0.93 - b) * 6.);
                    let mark = |q: f32| terrain::smooth((0.20 - (q - q.round()).abs()) * 13.);
                    let stripe = (mark(brow) * crown).max(mark(bars) * cheek);
                    let tone = (0.68 + 0.33 * grainline) * (1. - 0.9 * stripe);
                    (tone, 0.46 * grainline, 0.91 - 0.18 * grainline)
                }
                (0, 0) | (1, 1) => {
                    // Hair clumps swept along the spine, with finer fibres
                    // bending around each clump and staggered guard hairs.
                    let clump = noise(u, v, 19, 7, 5342);
                    let warp = u + 0.021 * clump + 0.011 * noise(u, v, 38, 13, 5343);
                    let guard = noise(warp, v, 181, 32, 5344);
                    let fibre = 0.22 * clump + 0.62 * guard + 0.16 * grain;
                    let mut tone = 0.63 + 0.40 * fibre;
                    if x >= TILE {
                        let u = (x as f32 - 272.) / 96.;
                        // Separate bands with staggered roots. The inner fork
                        // peels off at a different height for each stripe.
                        let z = v * 12.
                            + 0.83 * noise(u, v, 3, 6, 5351)
                            + 0.22 * noise(u, v, 8, 9, 5352)
                            + 0.052 * grain;
                        let id = z.floor() as i32;
                        let a = region.hash(id, 1, 5353);
                        let k = region.hash(id, 2, 5353);
                        let start = 0.14 + 0.40 * a;
                        let taper = terrain::smooth((u - start) * 4.);
                        let edge = z.fract() - 0.29 - 0.28 * k - (u - 0.5) * (a - 0.5) * 0.62;
                        let fork = (0.86 - u).max(0.) * (0.16 + k * 0.49);
                        let gap = edge.abs().min((edge - fork).abs() + 0.08 * a);
                        let w = 0.012 + taper * (0.052 + 0.106 * (1. - a));
                        let mark =
                            terrain::smooth((w - gap) * 25.) * terrain::smooth((u - start) * 12.);
                        tone *= 1. - mark * 0.92;
                    }
                    (tone, 0.31 * fibre, 0.93 - 0.27 * fibre)
                }
                (1, 0) => {
                    // Rows of overlapping vanes. The barbs slant away
                    // from the rachis on opposite sides of each shaft.
                    // Short, irregular overlapping contour feathers.
                    let coord = v * 10. + noise(u, v, 7, 6, 5321) * 0.58;
                    let row = coord.floor();
                    let d = ((u * 15. + 0.5 * row + 0.18 * noise(u, v, 6, 6, 5322)).fract() - 0.5)
                        .abs();
                    let edge = (coord.fract() + d * d * 1.25).fract();
                    let shaft = (1. - d * 14.).max(0.);
                    let barb = (TAU * (v * 93. - d * 3.6 + grain * 0.09)).sin();
                    let ridge = 0.54 + 0.15 * barb + 0.16 * shaft - 0.31 * edge.powi(5);
                    (0.66 + 0.42 * ridge, 0.52 * ridge, 0.77 - 0.32 * ridge)
                }
                (0, 1) if x >= 184 => {
                    // One vane in its own coordinates. Direction follows
                    // the shaft even when the entire wing folds.
                    let d = ((x as f32 - 220.) / 24.).abs();
                    let quill = (-d * 20.).exp();
                    let track = v - d * (0.076 - v * 0.028) - d * d * 0.018;
                    let split = noise(track, v, 87, 3, 5323);
                    let barb = (TAU * (track * 97. + 0.115 * split + 0.05 * grain)).sin();
                    let ridge = 0.58 + 0.18 * barb + 0.22 * quill - 0.20 * d;
                    let edge = 0.75 + 0.35 * split + 0.032 * barb - d;
                    let notch = split - (0.18 + 0.10 * v) * terrain::smooth((d - 0.45) * 3.);
                    alpha = (255. * terrain::smooth(0.5 + 9. * edge.min(notch))) as u8;
                    (0.62 + 0.48 * ridge, 0.54 * ridge, 0.68 - 0.28 * ridge)
                }
                (0, 1) if x >= 112 => {
                    // Each ribbon carries a bundle with individual broken
                    // tips, rather than one solid tapered tuft.
                    let lane = (x as f32 - 148.) / 48.;
                    let line = lane
                        + noise(lane, v, 4, 2, 5325) * 0.046
                        + (v * 6. + lane * 11.).sin() * 0.016;
                    let fiber = noise(line, v, 44, 3, 5328);
                    let tuft = noise(line, v, 9, 2, 5327);
                    let streak = 0.63 * fiber + 0.26 * tuft + 0.11 * grain;
                    // Split into separate, uneven filaments well before
                    // the ends. Preserve a dense root in the lower mips.
                    let tip = 0.30 + fiber * 0.55 + 0.25 * tuft;
                    let edge = 0.49 - line.abs() - (1. - fiber) * (0.08 + 0.27 * v);
                    let split = fiber + tuft * 0.32 - 0.16 - 0.39 * v;
                    let mask = (tip - v)
                        .min(edge * 2.5)
                        .min(split)
                        .min(v + 0.09 * fiber - 0.095);
                    alpha = (255. * terrain::smooth(0.5 + mask * 9.)) as u8;
                    (0.52 + 0.63 * streak, 0.46 * streak, 0.88 - 0.28 * fiber)
                }
                (0, 1) if x >= 64 => {
                    let pore = noise(u, v, 82, 82, 5346) * 0.8 + grain * 0.2;
                    (0.80 + 0.2 * pore, 0.32 * pore, 0.53 - 0.18 * pore)
                }
                (0, 1) if y < 352 => {
                    // A patch of fine, overlapping outer hairs. The
                    // unmasked undercoat behind it carries the silhouette.
                    let a = x as f32 / 64.;
                    let b = (y - 256) as f32 / 96.;
                    let wave =
                        a + 0.09 * noise(a, b, 6, 3, 5490) + 0.025 * (a * 16. + b * 10.).sin();
                    let strand = noise(wave, b, 53, 3, 5491);
                    let bundle = noise(wave, b, 13, 2, 5492);
                    let ridge = strand * 0.75 + bundle * 0.25;
                    let fine = terrain::smooth((ridge - 0.41) * 5.);
                    alpha = (255. * fine * terrain::smooth((0.93 - b) * 7.)) as u8;
                    (0.36 + ridge * 0.84, ridge * 0.67, 0.91 - ridge * 0.26)
                }
                _ => (1., 0., 0.13),
            };
            relief[y * SIDE + x] = h;
            let a = (tone * 255.) as u8;
            color.extend([a, a, a, alpha]);
            packed.extend([(215. + 40. * h) as u8, (255. * rough) as u8, 0, 255]);
        }
    }
    let mut normals = Vec::with_capacity(color.len());
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = |i: usize, j: usize| relief[(j.min(SIDE - 1)) * SIDE + i.min(SIDE - 1)];
            let n = Vec3::new(
                at(x.saturating_sub(1), y) - at(x + 1, y),
                at(x, y.saturating_sub(1)) - at(x, y + 1),
                1.,
            )
            .normalize();
            normals.extend((127.5 * (n + Vec3::ONE)).to_array().map(|c| c as u8));
            normals.push(255);
        }
    }
    let mut map = |data, format| images.add(ground_art::texture(data, format, SIDE, SIDE));
    let orm = map(packed, TextureFormat::Rgba8Unorm);
    StandardMaterial {
        base_color_texture: Some(map(color, TextureFormat::Rgba8UnormSrgb)),
        normal_map_texture: Some(map(normals, TextureFormat::Rgba8Unorm)),
        occlusion_texture: Some(orm.clone()),
        metallic_roughness_texture: Some(orm),
        perceptual_roughness: 1.,
        metallic: 0.,
        alpha_mode: AlphaMode::Mask(0.48),
        ..default()
    }
}

// Split only at pigment, normal, swatch and projection seams. The original
// unindexed triangle soup would send the same vertex up to six times.
#[derive(Default)]
pub(super) struct Batch {
    pub surface: Surface,
    points: Vec<(Vec3, Vec3, Vec3, Surface, f32)>,
    strips: Vec<Strip>,
    strands: Vec<(Vec3, Vec3, Vec3, Vec2)>,
}

struct Strip {
    range: std::ops::Range<usize>,
    cols: usize,
    reverse: bool,
    both: bool,
    lever: f32,
    feather: bool,
}
impl Batch {
    pub fn new(surface: Surface) -> Self {
        Self {
            surface,
            ..default()
        }
    }
    pub fn vertex(&mut self, p: Vec3, n: Vec3, c: Vec3) {
        self.points.push((p, n, c, self.surface, 0.));
    }

    pub fn fibre(&mut self, p: Vec3, n: Vec3, c: Vec3, lever: f32) {
        self.points.push((p, n, c, self.surface, lever));
    }

    // Bake motion weights into the spare vertex alpha channel. The shader
    // restores opacity before the PBR fragment and depth passes.
    pub fn start(&self) -> usize {
        self.points.len()
    }
    pub fn weight(&mut self, start: usize, code: impl Fn(Vec3) -> f32) {
        for (p, _, _, _, w) in &mut self.points[start..] {
            *w = code(*p);
        }
    }
    /// Short guard hairs and down follow the pelt by millimetres. Keep
    /// the belly and the narrow ends where other parts join nearly still.
    pub fn torso(mut self, length: f32, guards: usize) -> Mesh {
        for (_, n, _, _, w) in &mut self.points {
            if *w == 0. {
                *w = length * (0.19 + 0.15 * n.y) * (1. - n.z.abs()).max(0.);
            }
        }
        // Sample actual skin triangles so the short guard hairs stay
        // rooted on the correct side of a tucked waist or a sloping chest.
        let triangles = self.points.len() / 3;
        for i in 0..guards {
            let k = 3 * (i * triangles / guards);
            let (a, n, ca, surface, wa) = self.points[k];
            if !matches!(surface, Surface::Fur | Surface::Feather | Surface::Tiger) {
                continue;
            }
            let (b, m, cb, _, wb) = self.points[k + 1];
            let (c, l, cc, _, wc) = self.points[k + 2];
            let normal = (n + m + l).normalize_or(n);
            let p = (a + b + c) / 3.;
            let shade = (ca + cb + cc) / 3.;
            let root = (wa + wb + wc) / 3.;
            let j = (i as f32 * 0.618034).fract();
            let flow = Vec3::new(0., -0.32 - 0.39 * j, -1.);
            let side = flow.cross(normal).normalize_or(Vec3::X);
            let along = normal.cross(side);
            let span = length * (0.71 + 0.68 * j);
            let width = side * (span * 0.066);
            let base = p - normal * (span * 0.055);
            let tip = base + (along + normal * 0.33) * span;
            self.surface = surface;
            self.fibre(base - width, normal, shade, root);
            self.fibre(base + width, normal, shade, root);
            self.fibre(tip, normal, shade * (0.94 + 0.31 * j), root + span);
        }
        self.mesh()
    }
    pub fn limb(mut self, height: f32, kind: u8) -> Mesh {
        self.weight(0, |_| -height - 2. * f32::from(kind));
        self.mesh()
    }
    /// A curved ribbon with its own coordinates. One indexed grid per
    /// lock or feather, stitched into the existing part at build time.
    pub fn strip(
        &mut self,
        rows: usize,
        cols: usize,
        both: bool,
        mut point: impl FnMut(f32, f32) -> (Vec3, Vec3, Vec3),
        feather: bool,
    ) {
        let start = self.strands.len();
        self.strands.reserve(rows * cols);
        for i in 0..rows {
            let v = i as f32 / (rows - 1) as f32;
            for j in 0..cols {
                let edge = 2. * j as f32 / (cols - 1) as f32 - 1.;
                let (p, n, color) = point(v, edge);
                let x = if feather { 220. } else { 148. };
                let uv = Vec2::new(x + edge * 24., 272. + v * 224.) / SIDE as f32;
                self.strands.push((p, n, color, uv));
            }
        }
        let range = start..self.strands.len();
        let vertices = &self.strands[range.clone()];
        let center = |i: usize| (vertices[i].0 + vertices[i + cols - 1].0) * 0.5;
        let length = center(0).distance(center((rows - 1) * cols));
        let lever = length * if feather { 0.56 } else { 1. };
        let p = vertices[0].0;
        let reverse = (vertices[1].0 - p)
            .cross(vertices[cols].0 - p)
            .dot(vertices[0].1)
            < 0.;
        self.strips.push(Strip {
            range,
            cols,
            reverse,
            both,
            lever,
            feather,
        });
    }
    /// Intersect a short segment with the already-built head. Each lid
    /// and tear line follows the actual skull, even on a steep cheek.
    pub fn on_face(&self, at: Vec3, out: Vec3, reach: f32) -> Vec3 {
        let mut best = -reach;
        for tri in self.points.chunks_exact(3) {
            let a = tri[0].0;
            let ab = tri[1].0 - a;
            let ac = tri[2].0 - a;
            let p = out.cross(ac);
            let det = ab.dot(p);
            if det >= -1e-11 {
                continue;
            }
            let rel = at - a;
            let u = rel.dot(p) / det;
            if !(0. ..=1.).contains(&u) {
                continue;
            }
            let q = rel.cross(ab);
            let v = out.dot(q) / det;
            if v < 0. || u + v > 1. {
                continue;
            }
            let dist = ac.dot(q) / det;
            if dist < reach && dist > best {
                best = dist;
            }
        }
        if best > -reach { at + out * best } else { at }
    }

    pub fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut colors = Vec::new();
        let mut tangents = Vec::new();
        let mut uv = Vec::new();
        let mut indices = Vec::with_capacity(self.points.len());
        let mut seen = bevy::platform::collections::HashMap::with_capacity(self.points.len() / 3);
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &(p, ..) in &self.points {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let span = (hi - lo).max(Vec3::splat(0.001));
        for tri in self.points.chunks_exact(3) {
            let n = (tri[0].1 + tri[1].1 + tri[2].1).abs();
            let (u, v, axis) = if n.x >= n.y.max(n.z) {
                (Vec3::Y, Vec3::Z, 0)
            } else if n.y >= n.z {
                (Vec3::X, Vec3::Z, 1)
            } else {
                (Vec3::X, Vec3::Y, 2)
            };
            for &(p, n, c, swatch, motion) in tri {
                let (u, v, axis) = match swatch {
                    Surface::Fur | Surface::Tiger => (Vec3::Y, Vec3::Z, 0),
                    Surface::Mane(..) => (Vec3::Z, Vec3::Y, 1),
                    Surface::Shank | Surface::TigerLeg => (Vec3::Z, Vec3::Y, 1),
                    Surface::Face | Surface::Tabby => (Vec3::X, Vec3::Y, 2),
                    _ => (u, v, axis),
                };
                let key = (
                    [p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z].map(f32::to_bits),
                    swatch,
                    axis,
                    motion.to_bits(),
                );
                let idx = *seen.entry(key).or_insert_with(|| {
                    let pos = (p - lo) / span;
                    let st = Vec2::new(pos.dot(u), pos.dot(v));
                    let tile = match swatch {
                        Surface::Eye => Vec2::new(32., 384.),
                        Surface::Skin => Vec2::new(80., 272.) + st * Vec2::new(16., 224.),
                        Surface::TigerLeg => Vec2::new(272. + st.x * 92., 310. + st.y * 118.),
                        Surface::Tiger => Vec2::splat(272.) + st * Vec2::new(96., 224.),
                        Surface::Feather => Vec2::new(272., 16.) + st * 224.,
                        Surface::Fur => {
                            // Comb from the withers down past the flank. Ease
                            // out the shear near the spine and belly to keep
                            // the swatch inside its mip padding.
                            let flow = st.x * (1. - st.x) * (0.5 - st.y);
                            let across = st.x + 0.72 * flow + 0.062 * (pos.x - 0.5);
                            Vec2::splat(16.) + Vec2::new(across, st.y) * 224.
                        }
                        Surface::Face | Surface::Shank => Vec2::splat(16.) + st * 224.,
                        Surface::Mane(u, v) => Vec2::new(f32::from(u), f32::from(v)),
                        Surface::Tabby => {
                            let u = p.x.abs().atan2(p.z - 0.12) * 0.54;
                            let st =
                                Vec2::new(u, (p.y + 0.174) / 0.427).clamp(Vec2::ZERO, Vec2::ONE);
                            Vec2::new(401., 272.) + st * Vec2::new(94., 224.)
                        }
                    };
                    uv.push((tile / SIDE as f32).to_array());
                    let t = n
                        .cross(u.cross(n))
                        .try_normalize()
                        .unwrap_or_else(|| n.any_orthonormal_vector());
                    let sign = if n.cross(t).dot(v) < 0. { -1. } else { 1. };
                    tangents.push(t.extend(sign).to_array());
                    normals.push(n.to_array());
                    colors.push(c.extend(motion).to_array());
                    positions.push(p.to_array());
                    u16::try_from(positions.len() - 1).expect("bounded fauna mesh")
                });
                indices.push(idx);
            }
        }
        for strip in self.strips {
            let cols = strip.cols;
            let vertices = &self.strands[strip.range];
            for back in [false, true].into_iter().take(1 + usize::from(strip.both)) {
                let base = positions.len();
                for (i, &(p, n, color, st)) in vertices.iter().enumerate() {
                    let n = if back { -n } else { n };
                    let row = i - i % cols;
                    let across = vertices[row + cols - 1].0 - vertices[row].0;
                    let t = n
                        .cross(across.cross(n))
                        .try_normalize()
                        .unwrap_or_else(|| n.any_orthonormal_vector());
                    let flip = strip.reverse ^ back;
                    positions.push(p.to_array());
                    normals.push(n.to_array());
                    let arc = (i / cols) as f32 / (vertices.len() / cols - 1) as f32;
                    let bend = strip.lever * arc * arc;
                    let code = if strip.feather && i >= cols {
                        5. + bend
                    } else {
                        bend
                    };
                    colors.push(color.extend(code).to_array());
                    tangents.push(t.extend(if flip { -1. } else { 1. }).to_array());
                    uv.push(st.to_array());
                    if i >= cols && i % cols != 0 {
                        let d = base + i;
                        let (a, b, c) = (d - cols - 1, d - cols, d - 1);
                        let pair = if flip {
                            [a, c, b, b, c, d]
                        } else {
                            [a, b, c, b, d, c]
                        };
                        indices
                            .extend(pair.map(|j| u16::try_from(j).expect("bounded fauna strip")));
                    }
                }
            }
        }
        mesh.insert_indices(Indices::U16(indices));
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh
    }
}
