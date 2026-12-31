//! Eye and mouth inserts. Their coordinates and pivots are shared with the skin.
use super::*;
use crate::surface::ATLAS;
use anatomy::{CORNEA, LID};
use rig::world;

#[cfg(test)]
pub(super) fn depth_at(m: &Paint, points: &mut [Vec3]) {
    project(m, &m.indices, points);
}

fn project(m: &Paint, triangles: &[u32], points: &mut [Vec3]) {
    // Front-facing projection onto the skinned forehead. Use the projected
    // strip as the anchor for both the brow body and its fine tapered ends.
    let (from, to) = points
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(from, to), p| {
            (from.min(*p), to.max(*p))
        });
    for ids in triangles.chunks_exact(3) {
        let [a, b, c] = [ids[0], ids[1], ids[2]].map(|i| Vec3::from(m.xyz[i as usize]));
        let lo = a.min(b).min(c);
        let hi = a.max(b).max(c);
        if hi.z < 0.055 || hi.y < from.y || lo.y > to.y || hi.x < from.x || lo.x > to.x {
            continue;
        }
        let (u, v) = (b - a, c - a);
        let det = u.xy().perp_dot(v.xy());
        if det.abs() < 1e-12 {
            continue;
        }
        for p in points.iter_mut() {
            if p.x < lo.x || p.x > hi.x || p.y < lo.y || p.y > hi.y {
                continue;
            }
            let d = p.xy() - a.xy();
            let x = d.perp_dot(v.xy()) / det;
            let y = u.xy().perp_dot(d) / det;
            if x >= 0. && y >= 0. && x + y <= 1. {
                p.z = p.z.max(a.z + x * u.z + y * v.z);
            }
        }
    }
}

fn cornea(radius: f32) -> f32 {
    let r = (radius * 0.5).min(8.);
    let i = (r as usize).min(7);
    blend(CORNEA[i] as f32, CORNEA[i + 1] as f32, r - i as f32) * 0.01
}

/// Sculpt the small tear lake on the medial end of the existing cap.
/// Use lid-relative coordinates, never gaze coordinates. The two outside
/// rows are the shared lid boundary and must stay exactly where they are.
fn caruncle(m: &mut Paint, start: usize, side: f32, blink: f32, iris: usize, sore: f32) {
    let open = ramp((1. - blink) * 1.75);
    let sclera = Surface::iris(iris).iris_uv(iris, Vec2::X * (-side * 1.34));
    for j in 1..8 {
        let v = j as f32 / 8.;
        let h = v - 0.32;
        let edge = 10.3 - 11.8 * h * h - 2.25 * h;
        for i in 1..=12 {
            let k = start + j * 57 + i;
            let x = i as f32;
            let s = x - edge;
            let fade = ramp((1.55 - s) * 0.31);
            let dome = gauss((x - 7.1) / 3.1, h / 0.30);
            let crescent = gauss((s + 0.8) / 1.15, h / 0.39);
            let pad = (0.29 * dome + 0.12 * crescent) * open;
            m.xyz[k][2] += 0.001 * pad;
            let normal = Vec3::from(m.normals[k])
                + Vec3::new(
                    side * ((x - 8.) * 0.087 * dome + 0.26 * (s + 0.8) * crescent),
                    1.05 * h * pad,
                    0.,
                ) * open;
            m.normals[k] = normal.normalize_or_zero().to_array();
            // Keep the caruncle rosy even when the iris turns towards it.
            if s < -0.2 {
                m.uv[k] = sclera;
            }
            let catch = gauss((x - 7.5) / 1.35, (v - 0.42) / 0.091) * open;
            let rose = Vec3::new(0.58, 0.265 - 0.06 * sore, 0.245 - 0.05 * sore)
                * (0.52 + 0.34 * dome + 0.18 * crescent - 0.24 * v)
                + Vec3::new(0.28, 0.22, 0.19) * catch;
            let white = Vec4::from(m.colors[k]);
            m.colors[k] = white.lerp(rose.extend(white.w), fade).to_array();
        }
    }
}

/// Keeps thin ribbons in the middle of their strip of the atlas. A pixel on
/// the edge of one is read a little beside it, and must not find what lies
/// next in the atlas. `wide` in the shader undoes it.
fn inset(uv: &mut [[f32; 2]]) {
    for [_, v] in uv {
        let at = *v * ATLAS.z;
        let middle = at.floor() + 0.5;
        *v = (middle + 0.8 * (at - middle)) / ATLAS.z;
    }
}

impl Face {
    pub(super) fn brows(&self, m: &mut Paint, c: &Palette, forehead: &[u32]) {
        let shape = self.p.brow_shape();
        // The heaviest brow still ends above the fold of the lid.
        let range = 0.33;
        let weight = 1. + range * self.p.value(profile::BROW_WEIGHT);
        let ink = c.hair * 0.36 + tone(0x2f1710) * if self.p.broad { 0.40 } else { 0.50 };
        // Plucked and dyed, or as fair as the hair of the head and more.
        let shade = self.p.value(profile::BROW_SHADE);
        let ink = if shade < 0. {
            ink.lerp(c.hair * 0.85 + tone(0x5c3c26) * 0.60, -shade)
        } else {
            ink * (1. - 0.72 * shade)
        };
        // The strip stands off the skin enough to clear the ridge.
        let lift = 0.0017;
        for side in [-1., 1.] {
            const COUNT: usize = 24;
            // Every row of the strip lies on the skin: a brow drawn down bends
            // over the ridge, which would come through a flat one.
            const ROWS: usize = 6;
            let mut anchors = Vec::with_capacity((COUNT + 1) * (ROWS + 1));
            for k in 0..=COUNT {
                let t = k as f32 / COUNT as f32;
                let x = self.spacing - 19. + 42. * t;
                let arch = match shape {
                    0 => 1.5 * t + 1.25 * (PI * t).sin() - 1.7 * t.powi(5),
                    1 => 9.8 * t - 17.2 * (t - 0.65 + ((t - 0.65).powi(2) + 0.003).sqrt()) * 0.5,
                    3 => 8.6 * (PI * t * 0.83).sin() - 4.2 * t.powi(6),
                    4 => 6.6 * t + 1.1 * (PI * t).sin() - 2.8 * t.powi(8),
                    _ => 5.6 * (PI * t * 0.81).sin() - 3.9 * t.powi(4),
                };
                let arch =
                    arch + 2.6 * self.p.value(profile::BROW_CURVE) * ((PI * t * 0.92).sin() - 0.62);
                let y = (if self.p.broad { 14.1 } else { 12.9 }) - 0.9
                    + arch
                    + self.p.value(2) * 3.
                    + self.p.value(profile::BROW_HEIGHT) * 4.
                    + self.p.value(12) * (t - 0.5) * 6.5
                    + self.e.brow * 5.8
                    + side * self.e.skew * 3.1
                    + self.e.inner * 6.4 * (1. - t).powi(2);
                // Full as far as the end of the eye, and only then does it thin.
                let tail = if shape == 4 {
                    1.2
                } else {
                    blend(1.8, 2.9, ramp((t - 0.35) / 0.40))
                };
                let w = (if self.p.broad { 6.2 } else { 5.9 })
                    * weight
                    * ramp((t + 0.05) * 8.)
                    * (1. - t.powf(tail));
                // Over the eye it is drawn together before it reaches the fold.
                let floor = blend(0., 10.0, ramp((t - 0.06) / 0.18));
                let below = w.min((y - floor).max(0.35));
                for j in 0..=ROWS {
                    let h = 2. * j as f32 / ROWS as f32 - 1.;
                    let h = h * if h < 0. { below } else { w };
                    anchors.push(world(
                        Vec3::new(side * x, y + h, 0.) + self.brow_detail(side, t),
                    ));
                }
            }
            project(m, forehead, &mut anchors);
            let point = |u: f32, v: f32| {
                let f = u.clamp(0., 1.) * COUNT as f32;
                let k = (f as usize).min(COUNT - 1);
                let g = v * ROWS as f32;
                let j = (g as usize).min(ROWS - 1);
                let sample = |i: usize| {
                    let i = (ROWS + 1) * i;
                    anchors[i + j].lerp(anchors[i + j + 1], g - j as f32)
                };
                let mut p = sample(k).lerp(sample(k + 1), f - k as f32);
                p.z += lift + 0.00045 * (v * PI).sin();
                p
            };

            // The shader draws the hairs of the brow on this bed. The alpha
            // only tells it apart from the few hairs that stand off the skin.
            let bed = m.colors.len();
            patch(m, Surface::Hair, COUNT, ROWS, |u, v| (point(u, v), ink));
            for color in &mut m.colors[bed..] {
                color[3] = 0.25;
            }
            // Comb from the bulb towards the tail. A constant strand count
            // keeps the brow range stable for the welded head update.
            for i in 0..32 {
                let k = i as f32;
                let phase = (k * 2.4).cos();
                let u = 0.024 + 0.89 * (k + 0.29 * phase) / 32.;
                patch(m, Surface::Hair, 1, 2, |s, t| {
                    let sweep = 0.022 + 0.082 * u + 0.014 * phase;
                    let a = u + sweep * t * (0.72 + 0.28 * t) + (s - 0.5) * 0.0034 * (1. - 0.9 * t);
                    let b = 0.27 + 0.13 * phase + (0.55 - 0.34 * u) * (1.55 - 0.55 * t) * t;
                    let p = point(a, b) + Vec3::Z * 0.00016;
                    (p, ink.lerp(c.skin, 0.12 + 0.18 * t * t + 0.08 * phase))
                });
            }
            inset(&mut m.uv[bed..]);
        }
    }

    /// Same boundary stencil as the skin's Catmull-Clark pass, with
    /// corresponding upper and lower samples all the way to both corners.
    pub(super) fn rim(&self, side: f32, blink: f32) -> [[Vec3; 29]; 2] {
        let raw = LID.map(|id| {
            let i = id as usize;
            let mut v = self.rest(i);
            v.x *= side;
            self.deform(v, i, blink)
        });
        [false, true].map(|lower| {
            std::array::from_fn(|k| {
                let i = if lower { (56 - k) % 56 } else { k };
                let j = i / 2;
                let mid = raw[j];
                let next = raw[(j + 1) % 28];
                if i % 2 == 1 {
                    (mid + next) * 0.5
                } else {
                    mid * 0.75 + (next + raw[(j + 27) % 28]) * 0.125
                }
            })
        })
    }

    pub(in super::super) fn eyes(&self, m: &mut Paint, c: &Palette, blink: f32) {
        let iris = self.p.iris_tint();
        let surface = Surface::iris(iris);
        let density = self.p.value(profile::LASHES);
        let length = 1. + 0.44 * self.p.value(profile::LASH_LENGTH);
        for side in [-1., 1.] {
            // Insert only the half steps of a Catmull-Rom curve. Every
            // original rim sample stays on the subdivided skin boundary.
            let [top, bottom]: [[Vec3; 57]; 2] = self.rim(side, blink).map(|r| {
                std::array::from_fn(|j| {
                    let k = j / 2;
                    if j % 2 == 0 {
                        return r[k];
                    }
                    ((r[k] + r[k + 1]) * 9. - r[k.saturating_sub(1)] - r[(k + 2).min(28)]) / 16.
                })
            });
            let first = m.xyz.len();
            let eye = self.eyes[usize::from(side > 0.)];
            let radius = self.size * (5.45 + 1.10 * self.p.value(profile::IRIS_SIZE));
            let at = |row: &[Vec3; 57], u: f32| {
                let k = (u * 56.).min(56.);
                let i = (k as usize).min(55);
                row[i].lerp(row[i + 1], k - i as f32)
            };
            // Crying reddens the white, most of all in the corners.
            let sore = self.e.sore;
            if blink < 1. {
                let begin = m.xyz.len();
                // One pass over the visible cap. Its normals are analytic,
                // so avoid building and then replacing patch normals and UVs.
                let inverse = eye.rotation.inverse();
                // Vertex alpha on the cap encodes distance from the moving
                // lower lid. Water accumulates at the inner end and wells up
                // during a pout, but drains away as the lids meet. Tears lift
                // its brim, highest in the middle of the lid, and leave the
                // line of light along it as fine as it is.
                let film = (1. + 1.18 * self.e.pout) * (1. - 0.55 * blink);
                let stand = self.e.wet * (1. - blink);
                let columns: [_; 57] = std::array::from_fn(|i| {
                    let a = bottom[i] - eye.pivot;
                    let b = top[i] - eye.pivot;
                    let edge = a.xy().length_squared().max(b.xy().length_squared()).sqrt();
                    let u = i as f32 / 56.;
                    let arch = ramp(u * 10.) * ramp((1. - u) * 10.);
                    let out = (u * 2. - 1.).powi(2);
                    let tint = Vec3::ONE.lerp(Vec3::new(0.84, 0.39, 0.36), 1. - ramp(u * 6.));
                    let raw = sore * (0.26 + 0.40 * out);
                    let tint = tint * (Vec3::ONE - Vec3::new(0.02, 0.62, 0.60) * raw);
                    let depth = film * (1.18 - 0.37 * u) * (0.78 + 0.22 * arch);
                    let gap = (b.y - a.y).max(0.);
                    let wet = (gap / (5. * depth)).max(0.65);
                    let level = (stand * ramp(u * 4.6) * ramp((1. - u) * 4.)).min(0.11 * gap);
                    (cornea(edge / self.size), arch, tint, wet, level)
                });
                let above = |i: usize, v: f32| {
                    let (.., wet, level) = columns[i];
                    let brim = 1.45 * level / (top[i].y - bottom[i].y).max(1.);
                    ((v - brim) * wet).clamp(0., 1.)
                };
                // A point of the cap in column `i`, and what is seen there.
                let globe = |i: usize, v: f32| {
                    let mut p = bottom[i].lerp(top[i], v);
                    let r = (p - eye.pivot).xy().length() / self.size;
                    let (edge, arch, ..) = columns[i];
                    p.z += 4.
                        * v
                        * (1. - v)
                        * (1. - blink)
                        * arch
                        * (0.45 + (edge - cornea(r)).max(0.) * 0.42);
                    p
                };
                let seen = |p: Vec3| {
                    let offset = ((inverse * (p - eye.pivot)).xy() - Vec2::Y * 0.75) / radius;
                    surface.iris_uv(iris, offset)
                };
                m.xyz.reserve(57 * 9);
                m.colors.reserve(57 * 9);
                m.uv.reserve(57 * 9);
                m.normals.reserve(57 * 9);
                m.indices.reserve(56 * 8 * 6);
                for j in 0..=8 {
                    let v = j as f32 / 8.;
                    // The warm waterline moves with the lids through a blink.
                    let lower = ramp(1. - v * 3.8);
                    let wash = Vec3::new(1., 1. - 0.12 * lower, 1. - 0.10 * lower);
                    for (i, &(_, _, tint, ..)) in columns.iter().enumerate() {
                        let p = globe(i, v);
                        let local = p - eye.pivot;
                        // Steeper than the opaque sclera. A shallow cap with
                        // globe normals misses overhead lights under the brow.
                        let n = Vec3::new(local.x * 1.63, local.y * 2.5, local.z);
                        m.xyz.push(world(p).to_array());
                        // The ball lies deep between the lids: it is dark under
                        // the upper one with its lashes, a little above the
                        // lower one, and where it turns into the corners.
                        let roof = ramp((top[i].y - p.y) / (3.4 * self.size));
                        let floor = ramp((p.y - bottom[i].y) / (1.5 * self.size));
                        let aside = ramp((local.x.abs() / (13.5 * self.size) - 0.28) / 0.66);
                        let shade = 0.36
                            * (0.06 + 0.94 * roof)
                            * (0.62 + 0.38 * floor)
                            * (1. - 0.80 * aside);
                        let warm = Vec3::new(1., 0.93, 0.82).lerp(Vec3::new(1., 0.66, 0.54), aside);
                        let tint = wash * tint * warm * shade;
                        m.colors.push(tint.extend(above(i, v)).to_array());
                        m.uv.push(seen(p));
                        m.normals.push(n.normalize_or_zero().to_array());
                        if i < 56 && j < 8 {
                            let a = (begin + j * 57 + i) as u32;
                            let b = a + 57;
                            let indices = if side < 0. {
                                [a + 1, a, b, a + 1, b, b + 1]
                            } else {
                                [a, a + 1, b, b, a + 1, b + 1]
                            };
                            m.indices.extend(indices);
                        }
                    }
                }
                caruncle(m, begin, side, blink, iris, sore);
                if stand > 0. {
                    // Tears stand on the lower lid and round over where they
                    // meet the eye. Their brim is where the film has its light.
                    let (first, index) = (m.xyz.len(), m.indices.len());
                    let place = |u: f32, v: f32| {
                        let i = (u * 56.).round() as usize;
                        let open = (top[i] - bottom[i]).length().max(1.);
                        (i, (v * (0.35 + 2.2 * columns[i].4) / open).min(1.))
                    };
                    patch(m, surface, 28, 4, |u, v| {
                        let (i, up) = place(u, v);
                        let mut p = globe(i, up);
                        p.z += 0.07 + (0.12 + 0.70 * columns[i].4) * (PI * (0.12 + 0.88 * v)).sin();
                        let raw = Vec3::ONE - Vec3::new(0.02, 0.22, 0.20) * sore;
                        (world(p), raw * (0.62 + 0.20 * v))
                    });
                    for (k, vertex) in (first..m.xyz.len()).enumerate() {
                        let (i, up) = place((k % 29) as f32 / 28., (k / 29) as f32 / 4.);
                        m.colors[vertex][3] = above(i, up);
                        m.uv[vertex] = seen(globe(i, up));
                        if side < 0. {
                            m.normals[vertex] = m.normals[vertex].map(|x| -x);
                        }
                    }
                    if side < 0. {
                        // The mirrored patch must still present its front face
                        // to Bevy's double-sided PBR shader.
                        for tri in m.indices[index..].chunks_exact_mut(3) {
                            tri.swap(0, 1);
                        }
                    }
                }
            }
            let ink = c.hair * 0.055 + tone(0x291620);
            // How far the ridge of the lower lid stands before its edge.
            let shelf = |u: f32| 0.55 * self.ridge(2. * u - 1., 1.1, blink);
            for (upper, row) in [(true, &top), (false, &bottom)] {
                let sign = if upper { 1. } else { -1. };
                // Round the moist inner rim into the lash roots. Taper the
                // edge into the two corners instead of extruding a flat wing.
                patch(m, Surface::Skin, 56, 5, |u, v| {
                    let p = at(row, u);
                    let arch = ramp(u * 4.5) * ramp((1. - u) * 10.);
                    let thickness = if upper {
                        (1.28 + 0.50 * density) * if self.p.broad { 0.72 } else { 1. }
                    } else {
                        0.74 + 0.12 * density
                    };
                    let width = thickness * (0.12 + 0.88 * arch) * (0.64 + 0.73 * u);
                    // The lower lid is as thick as a coin, and what is seen of
                    // that is a moist shelf from the eye up to the lashes.
                    let width = if upper {
                        width
                    } else {
                        (width + 0.14 * arch) * (0.22 + 0.78 * ramp((1. - u) * 3.4))
                    };
                    let roll = (PI * v).sin();
                    let feather = ramp((v - 0.54) / 0.46);
                    let rise = if upper {
                        0.
                    } else {
                        shelf(u) * (width * (v - 0.26) / 1.1).clamp(0., 1.)
                    };
                    let offset = Vec3::new(
                        side * 0.64 * arch * u.powi(3) * v,
                        sign * width * (v - 0.26),
                        0.15 + (if upper { 0.32 } else { 0.15 }) * roll * arch + 0.25 * v
                            - 0.20 * feather
                            + rise,
                    );
                    let line = ink.lerp(c.skin, if upper { 0.014 } else { 0.29 });
                    let water = c.skin * Vec3::new(0.78, 0.54 - 0.15 * sore, 0.53 - 0.13 * sore);
                    // Bare flesh under a film of water: pink, whatever the skin,
                    // and paler where it rounds over into the lashes.
                    let flesh = (Vec3::new(0.80, 0.44 - 0.12 * sore, 0.43 - 0.10 * sore)
                        * (0.30 + 0.70 * c.skin.x))
                        .lerp(c.skin * Vec3::new(0.78, 0.33, 0.31), 0.72);
                    let water = if upper {
                        water
                    } else {
                        flesh * (0.50 + 0.20 * roll)
                    };
                    let mut tint = line.lerp(
                        water,
                        if upper {
                            0.055 + 0.19 * (1. - ramp(v * 3.))
                        } else {
                            0.94 - 0.16 * ramp((v - 0.45) * 2.6)
                        },
                    );
                    let skin = c.skin
                        * if upper {
                            Vec3::new(0.51, 0.35, 0.34)
                        } else {
                            Vec3::new(0.93, 0.80, 0.79)
                        };
                    tint = tint.lerp(skin, feather);
                    tint = tint.lerp(water, 0.64 * (1. - arch));
                    (world(p + offset), tint)
                });
                // Each ribbon carries a tuft of three lashes, drawn by the
                // shader, whose tips lean together.
                let count = if upper {
                    42. + 16. * density
                } else {
                    22. + 8. * density
                };
                let count = count.round() as usize;
                for k in 0..count {
                    // Clustered, tapered lashes root directly into the changing
                    // lid margin. Rotate the upper fan forwards as it closes.
                    let phase = k as f32 * 2.39;
                    let (jitter, variation) = phase.sin_cos();
                    let u = 0.18 + 0.79 * (k as f32 + 0.34 * jitter) / count as f32;
                    let root = at(row, u)
                        + Vec3::Z * (0.465 + if upper { 0. } else { 0.9 * shelf(u) })
                        + Vec3::Y * sign * if upper { 0.57 } else { 0.95 };
                    let len = if upper { 7.0 } else { 2.9 } * if self.p.broad { 0.62 } else { 1. };
                    let len = len
                        * length
                        * (0.24 + 0.77 * ramp((u - 0.18) * 2.2))
                        * (0.96 + 0.22 * variation)
                        * (1. - 0.47 * ramp((u - 0.81) * 6.));
                    let width = if upper { 1.45 } else { 0.80 };
                    let tuft = m.colors.len();
                    let spread = (u - 0.29) * 1.12 + 0.14 * jitter;
                    // A flat strip supplies strand coordinates to the shader.
                    // Keep a small ribbon at the tip for subpixel coverage.
                    patch(m, Surface::Glass, 1, 5, |s, t| {
                        let curl = if upper {
                            0.02 + (1.10 + 0.14 * jitter) * t - 1.45 * blink
                        } else {
                            -0.92 + 0.21 * t
                        };
                        let sweep = spread * (0.56 + 0.52 * t) + 0.12 * variation * (1. - t);
                        let ahead = 1.05 - if upper { 0.50 } else { 0.32 } * t;
                        let offset = Vec3::new(side * sweep, curl, ahead) * len * t;
                        let taper = (s - 0.5) * width * (1. + 0.30 * density) * (1. - 0.25 * t);
                        let tint =
                            ink.lerp(c.skin, if upper { 0.07 * t * t } else { 0.11 + 0.19 * t });
                        (world(root + offset + Vec3::X * taper), tint)
                    });
                    inset(&mut m.uv[tuft..]);
                    for color in &mut m.colors[tuft..] {
                        color[3] = 0.05 + 0.9 * (0.5 + 0.5 * variation);
                    }
                }
            }
            // From these and the normal the shader knows how the eye is
            // turned, and looks through the cornea at the iris behind it.
            let (right, up) = (eye.rotation * Vec3::X, eye.rotation * Vec3::Y);
            let leans = m.normals[first..].iter();
            let turned = leans.map(|&n| right.extend(up.dot(n.into())).to_array());
            m.across.extend(turned);
        }
    }

    pub(in super::super) fn lips(&self, m: &mut Paint, _: &Palette) {
        self.arches(m);
        self.tongue(m, Tongue::default());
    }

    pub(super) fn arches(&self, m: &mut Paint) {
        // Dark oral vault behind both rings, upper incisors anchored to
        // the skull and the lower arch and tongue parented to the mandible.
        let vault = tone(0x290e18);
        patch(m, Surface::Skin, 24, 6, |u, v| {
            let x = 2. * u - 1.;
            let a = Vec3::new(x * 29., -54., 2. - x * x * 7.);
            let b = self.jaw.apply(Vec3::new(x * 29., -75., 2. - x * x * 7.));
            (world(a.lerp(b, v)), vault * (0.6 + 0.4 * v))
        });
        for lower in [false, true] {
            for k in -4..4 {
                patch(m, Surface::Skin, 5, 4, |u, v| {
                    let x = (k as f32 + u) * 5.3;
                    let y = if lower { -71. + v * 4. } else { -65.4 + v * 6. };
                    let bevel = (u * 2. - 1.).powi(4);
                    let mut p = Vec3::new(
                        x,
                        y + if lower { -0.46 } else { 0.46 } * bevel,
                        19.7 - 0.023 * x * x - 0.43 * bevel - 0.35 * (2. * v - 1.).powi(2),
                    );
                    if lower {
                        p = self.jaw.apply(p - Vec3::Z * 1.7);
                    }
                    let light = if lower {
                        0.27 * v + 0.07
                    } else {
                        0.56 - 0.32 * v
                    };
                    (
                        world(p),
                        tone(0xffe9d5) * light * (1. - 0.35 * bevel) * (1. - x.abs() / 32.),
                    )
                });
            }
        }
    }
}
