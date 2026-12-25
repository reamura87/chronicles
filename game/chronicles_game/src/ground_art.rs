//! Terrain and bark swatches. Gutters repeat the opposite edge so
//! bilinear filtering and the first four mip levels stay inside a swatch.
use super::terrain::{land, smooth};
use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
const TILE: usize = 512;
const PAD: usize = 16;
const PERIOD: usize = TILE - 2 * PAD;
const WIDTH: usize = TILE * 2;
const HEIGHT: usize = TILE * 3;
pub const NEUTRAL: [f32; 2] = [0.75, 5. / 6.];
#[derive(Clone, Copy)]
pub enum Finish {
    Meadow,
    Earth,
    Crag,
    Setts,
    Bark,
}
const FINISHES: [Finish; 5] = [
    Finish::Meadow,
    Finish::Earth,
    Finish::Crag,
    Finish::Setts,
    Finish::Bark,
];

pub fn uv(kind: Finish, x: i32, z: i32, p: Vec3) -> [f32; 2] {
    let axis = |tile: usize, i: i32, v: f32| {
        ((tile * TILE + PAD) as f32
            + (i.rem_euclid(4) as f32 + (v - i as f32)) * PERIOD as f32 / 4.)
            / WIDTH as f32
    };
    [
        axis(kind as usize % 2, x, p.x),
        axis(kind as usize / 2, z, p.z) * WIDTH as f32 / HEIGHT as f32,
    ]
}

fn field(x: f32, y: f32, n: i32, m: i32, s: u64) -> f32 {
    let (x, y) = (x * n as f32, y * m as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (a, b) = (smooth(x - i as f32), smooth(y - j as f32));
    let h = |u: i32, v: i32| land().hash(u.rem_euclid(n), v.rem_euclid(m), s);
    let row = |k| h(i, k) * (1. - a) + h(i + 1, k) * a;
    row(j) * (1. - b) + row(j + 1) * b
}

// Return sRGB tint, relief and cavity exposure from the same features.
fn sample(kind: Finish, i: usize, j: usize) -> (Vec3, f32, f32) {
    let x = i as f32 / PERIOD as f32;
    let y = j as f32 / PERIOD as f32;
    let a = field(x, y, 7, 7, 101);
    let b = field(x, y, 27, 27, 102);
    let c = field(x, y, 104, 104, 103);
    let grain = land().hash(i as i32, j as i32, 104);
    let base = 0.65 + 0.19 * a + 0.14 * b + 0.10 * c + 0.06 * grain;
    let h = 0.42 * b + 0.19 * c + 0.054 * grain;
    match kind {
        Finish::Bark => {
            // Wind the fissures around knots, then split the larger plates
            // into narrow fibres. All three maps follow the same grain.
            let u = x + 0.041 * a + 0.012 * b + 0.004 * c;
            let fissure = field(u, y, 26, 4, 110);
            let ridge = smooth((fissure - 0.24) * 3.7);
            let fibre = field(u, y, 119, 9, 111);
            let plate = field(u, y, 62, 19, 112);
            let flake = smooth((plate + 0.23 * c - 0.73) * 6.);
            let albedo = 0.38 + 0.31 * ridge + 0.19 * fibre + 0.11 * flake + 0.08 * grain;
            let tint = Vec3::new(1., 0.94, 0.89).lerp(Vec3::new(0.92, 0.99, 1.), flake);
            (
                tint * albedo,
                0.42 * ridge + 0.24 * fibre + 0.13 * flake + 0.08 * grain,
                0.48 + 0.52 * ridge,
            )
        }
        Finish::Meadow => {
            let blade = field(x + 0.013 * b + 0.005 * c, y, 192, 35, 105);
            let litter = field(x + y + 0.014 * a, y + 0.006 * b, 208, 51, 117);
            let fleck = smooth((litter + 0.17 * c - 0.71) * 5.);
            let tip = smooth((blade - 0.48) * 3.);
            let straw = Vec3::new(1., 0.96, 0.69);
            let tint = Vec3::new(0.77, 0.94, 1.).lerp(straw, smooth(a + 0.46 * tip - 0.13));
            (
                tint * (base - 0.04 + 0.12 * tip + 0.13 * fleck),
                h + 0.09 * blade + 0.09 * fleck,
                0.71 + 0.19 * blade + 0.1 * litter,
            )
        }
        Finish::Earth => {
            let grit = smooth((field(x, y, 62, 62, 106) + 0.16 * c - 0.76) * 8.);
            (
                Vec3::splat(base).lerp(Vec3::new(1., 0.97, 0.93), grit),
                h + 0.18 * grit,
                0.8 + 0.2 * c,
            )
        }
        Finish::Crag => {
            let seam = field(x + 0.036 * b, y + 0.082 * a + 0.013 * c, 11, 32, 107);
            let fissure = (1. - smooth((seam - 0.52).abs() * 17.)) * smooth((b - 0.28) * 3.);
            let mineral = field(x + 0.013 * a, y + 0.004 * b, 123, 91, 118);
            let speck = smooth((mineral + 0.19 * grain - 0.78) * 6.);
            let tint = Vec3::new(0.88, 0.94, 0.99).lerp(Vec3::new(1., 0.96, 0.84), a);
            (
                tint * (base + 0.15 * mineral - 0.26 * fissure + 0.16 * speck),
                0.74 * h + 0.21 * mineral - 0.15 * fissure + 0.09 * speck,
                0.79 + 0.21 * mineral - 0.29 * fissure,
            )
        }
        Finish::Setts => {
            let v = y * 16. + 0.13 * (b - 0.5) + 0.044 * c;
            let row = v.floor() as i32;
            let u = x * 10. + 0.5 * (row % 2) as f32 + 0.18 * (a - 0.5) + 0.052 * c;
            let block = land().hash((u.floor() as i32).rem_euclid(10), row.rem_euclid(16), 108);
            let d =
                ((0.5 - (u - u.floor() - 0.5).abs()) * 1.6).min(0.5 - (v - v.floor() - 0.5).abs());
            let bevel = smooth((d - 0.015) * 9.);
            let tint = Vec3::new(0.86 + 0.14 * block, 0.9, 1. - 0.19 * block);
            (
                tint * (base + 0.2 * block - 0.26 * (1. - bevel)),
                h * 0.63 + bevel * 0.63,
                0.42 + 0.58 * bevel,
            )
        }
    }
}

pub(super) fn texture(
    mut bytes: Vec<u8>,
    format: TextureFormat,
    width: usize,
    height: usize,
) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; width * height * 4],
        format,
        default(),
    );
    let mut offset = 0;
    let (mut w, mut h) = (width, height);
    for _ in 0..4 {
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                for k in 0..4 {
                    let idx = offset + (y * w + x) * 4 + k;
                    let sum: u16 = [0, 4, w * 4, w * 4 + 4]
                        .into_iter()
                        .map(|d| bytes[idx + d] as u16)
                        .sum();
                    bytes.push(((sum + 2) / 4) as u8);
                }
            }
        }
        offset += w * h * 4;
        w /= 2;
        h /= 2;
    }
    image.texture_descriptor.mip_level_count = 5;
    image.data = Some(bytes);
    image
}

// Short curved fibres below the scale of the 3D blades. Rasterize into
// the periodic height field before computing normals and mip levels.
fn meadow_fibres(data: &mut [(Vec3, f32, f32)]) {
    let period = PERIOD as i32;
    for patch in 0..2700 {
        let rand = |i| land().hash(patch, i, 570);
        let center = Vec2::new(rand(0), rand(1)) * PERIOD as f32;
        let bearing = rand(2) * std::f32::consts::TAU;
        for j in 0..5 {
            let key = 3 + j * 6;
            let (s, c) = (bearing + 2.3 * (rand(key) - 0.5)).sin_cos();
            let axis = Vec2::new(c, s);
            let root = center + axis.perp() * (rand(key + 1) - 0.5) * 8.;
            let reach = 4. + 10. * rand(key + 2);
            let bend = reach * (rand(key + 3) - 0.5) * 0.73;
            let sun = rand(key + 4);
            let straw = Vec3::new(0.97, 1., 0.88).lerp(Vec3::new(0.81, 0.96, 1.), rand(key + 5));
            for i in 0..reach.ceil() as i32 {
                let t = i as f32 / reach;
                let p = root + axis * i as f32 + axis.perp() * (bend * t * t);
                let origin = p.floor().as_ivec2();
                let f = p - p.floor();
                for (dx, wx) in [(0, 1. - f.x), (1, f.x)] {
                    for (dy, wy) in [(0, 1. - f.y), (1, f.y)] {
                        let x = (origin.x + dx).rem_euclid(period);
                        let y = (origin.y + dy).rem_euclid(period);
                        let (color, height, light) = &mut data[(y * period + x) as usize];
                        let weight = wx * wy * (0.92 - 0.41 * t);
                        *color = color.lerp(straw * (0.54 + 0.36 * t + 0.31 * sun), weight);
                        *height += weight * (0.12 * sun + 0.08 * t);
                        *light += (0.56 + 0.42 * t - *light) * weight;
                    }
                }
            }
        }
    }
}

pub fn material(images: &mut Assets<Image>) -> StandardMaterial {
    let mut maps: [Vec<u8>; 3] = std::array::from_fn(|_| vec![255; WIDTH * HEIGHT * 4]);
    // The last swatch is reserved for untextured vertex-coloured geometry.
    for j in 2 * TILE..HEIGHT {
        for i in TILE..WIDTH {
            let idx = (j * WIDTH + i) * 4;
            maps[1][idx..idx + 3].copy_from_slice(&[128, 128, 255]);
            maps[2][idx..idx + 3].copy_from_slice(&[255, 232, 0]);
        }
    }
    let byte = |x: f32| (x * 255. + 0.5) as u8;
    for kind in FINISHES {
        let mut data: Vec<_> = (0..PERIOD * PERIOD)
            .map(|i| sample(kind, i % PERIOD, i / PERIOD))
            .collect();
        if matches!(kind, Finish::Meadow) {
            meadow_fibres(&mut data);
        }
        for j in 0..TILE {
            for i in 0..TILE {
                let at = |x: usize, y: usize| {
                    data[((y + PERIOD - PAD) % PERIOD) * PERIOD + (x + PERIOD - PAD) % PERIOD]
                };
                let (rgb, _, ao) = at(i, j);
                let dx = at(i + PERIOD - 1, j).1 - at(i + 1, j).1;
                let dy = at(i, j + PERIOD - 1).1 - at(i, j + 1).1;
                let normal = Vec3::new(dx, -dy, 0.72).normalize() * 0.5 + Vec3::splat(0.5);
                let idx =
                    ((j + kind as usize / 2 * TILE) * WIDTH + i + kind as usize % 2 * TILE) * 4;
                maps[0][idx..idx + 3].copy_from_slice(&rgb.to_array().map(byte));
                maps[1][idx..idx + 3].copy_from_slice(&normal.to_array().map(byte));
                maps[2][idx..idx + 3].copy_from_slice(&[byte(ao), byte(0.97 - 0.17 * ao), 0]);
            }
        }
    }
    let [albedo, normal, orm] = maps;
    let packed = images.add(texture(orm, TextureFormat::Rgba8Unorm, WIDTH, HEIGHT));
    StandardMaterial {
        base_color_texture: Some(images.add(texture(
            albedo,
            TextureFormat::Rgba8UnormSrgb,
            WIDTH,
            HEIGHT,
        ))),
        normal_map_texture: Some(images.add(texture(
            normal,
            TextureFormat::Rgba8Unorm,
            WIDTH,
            HEIGHT,
        ))),
        occlusion_texture: Some(packed.clone()),
        metallic_roughness_texture: Some(packed),
        perceptual_roughness: 1.,
        // Thin blades use upward normals on both faces.
        double_sided: false,
        cull_mode: None,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_metre_tiles_repeat_across_negative_chunks() {
        for kind in FINISHES {
            for x in -17..17 {
                let p = Vec3::new(x as f32, 0., -3.);
                let a = uv(kind, x, -3, p);
                assert_eq!(a, uv(kind, x + 4, -3, p + Vec3::X * 4.));
                if x % 4 != 0 {
                    assert_eq!(a, uv(kind, x - 1, -3, p));
                }
                assert!(a.iter().all(|n| (0.0..1.0).contains(n)));
            }
        }
    }

    #[test]
    fn rectangular_atlas_keeps_all_mips_and_separates_bark_from_neutral() {
        let image = texture(vec![127; 32 * 48 * 4], TextureFormat::Rgba8Unorm, 32, 48);
        let expected: usize = (0..5)
            .map(|level| (32usize >> level) * (48usize >> level) * 4usize)
            .sum();
        let data = image.data.unwrap();
        assert_eq!(data.len(), expected);
        assert!(data.iter().all(|&v| v == 127));
        for p in [Vec3::ZERO, Vec3::splat(4.)] {
            let [u, v] = uv(Finish::Bark, 0, 0, p);
            assert!(u < 0.5 && v > 2. / 3. && v < 1.);
        }
        const { assert!(NEUTRAL[0] > 0.5 && NEUTRAL[1] > 2. / 3.) };
    }

    #[test]
    fn meadow_fibres_are_seeded_and_affect_all_three_maps() {
        let blank = (Vec3::splat(0.8), 0.3, 0.85);
        let mut a = vec![blank; PERIOD * PERIOD];
        let mut b = a.clone();
        meadow_fibres(&mut a);
        meadow_fibres(&mut b);
        assert!(a == b);
        assert!(
            a.iter()
                .all(|(c, h, ao)| c.is_finite() && h.is_finite() && (0.0..=1.0).contains(ao))
        );
        let changed = a
            .iter()
            .filter(|&&(c, h, ao)| c != blank.0 && h > blank.1 && ao != blank.2)
            .count();
        assert!(changed > PERIOD * PERIOD / 4);
    }

    #[test]
    fn each_finish_has_colour_relief_and_cavity_variation() {
        for kind in FINISHES {
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = Vec3::splat(f32::MIN);
            for i in 0..PERIOD {
                let (rgb, h, ao) = sample(kind, i, (i * 13) % PERIOD);
                let v = Vec3::new(rgb.x, h, ao);
                assert!(v.is_finite() && (0.0..=1.).contains(&ao));
                lo = lo.min(v);
                hi = hi.max(v);
            }
            assert!((hi - lo).min_element() > 0.08);
        }
    }
}
