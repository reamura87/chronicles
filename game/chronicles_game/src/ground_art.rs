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
const HEIGHT: usize = TILE * 4;
pub const NEUTRAL: [f32; 2] = [0.75, 0.625];
#[derive(Clone, Copy)]
pub enum Finish {
    Meadow,
    Earth,
    Crag,
    Setts,
    Bark,
    // Tile five holds the plant strips and neutral texel.
    Snow = 6,
    Scree,
}
const FINISHES: [Finish; 7] = [
    Finish::Meadow,
    Finish::Earth,
    Finish::Crag,
    Finish::Setts,
    Finish::Bark,
    Finish::Snow,
    Finish::Scree,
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

pub(super) fn field(region: super::terrain::Region, x: f32, y: f32, n: i32, m: i32, s: u64) -> f32 {
    let (x, y) = (x * n as f32, y * m as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (a, b) = (smooth(x - i as f32), smooth(y - j as f32));
    let h = |u: i32, v: i32| region.hash(u.rem_euclid(n), v.rem_euclid(m), s);
    let row = |k| h(i, k) * (1. - a) + h(i + 1, k) * a;
    row(j) * (1. - b) + row(j + 1) * b
}

// Return sRGB tint, relief and cavity exposure from the same features.
fn sample(region: super::terrain::Region, kind: Finish, i: usize, j: usize) -> (Vec3, f32, f32) {
    let field = |x, y, n, m, s| field(region, x, y, n, m, s);
    let x = i as f32 / PERIOD as f32;
    let y = j as f32 / PERIOD as f32;
    let a = field(x, y, 7, 7, 101);
    let b = field(x, y, 27, 27, 102);
    let c = field(x, y, 104, 104, 103);
    let grain = region.hash(i as i32, j as i32, 104);
    let base = 0.65 + 0.19 * a + 0.14 * b + 0.10 * c + 0.06 * grain;
    let h = 0.42 * b + 0.19 * c + 0.054 * grain;
    match kind {
        Finish::Snow => {
            // Sastrugi break into smaller rounded grains in sheltered hollows.
            let v = y + 0.057 * a + 0.008 * b;
            let drift = field(x, v, 5, 26, 119);
            let lip = smooth((drift + b * 0.18 - 0.67) * 6.);
            let crystal = smooth((grain + c * 0.32 - 1.05) * 8.);
            let light = 0.83 + 0.092 * drift + 0.055 * b + 0.05 * c + 0.046 * lip;
            (
                Vec3::new(light, light + 0.018, 0.96 + 0.04 * b) + crystal * 0.06,
                0.37 * drift + 0.16 * lip + 0.16 * b + 0.078 * c + 0.04 * grain,
                0.82 + 0.12 * drift + 0.06 * c,
            )
        }
        Finish::Scree => {
            // Split slate chips surrounded by a shallow groove of loose sand.
            let u = x + 0.021 * a + 0.006 * c;
            let split = field(u, y, 53, 29, 120);
            let edge = field(u + b * 0.01, y + a * 0.017, 81, 65, 121);
            let d = (split - 0.51).abs().min((b - 0.44).abs() * 1.45) + (edge - 0.5) * 0.16;
            let bed = smooth((a + c * 0.26 - 0.37) * 3.);
            let plate = smooth((d - 0.095) * 12.) * bed;
            let seam = (1. - smooth((d - 0.096).abs() * 23.)) * bed;
            let sand = Vec3::new(1., 0.93, 0.81) * (0.69 + grain * 0.22 + c * 0.1);
            let slate = Vec3::new(0.65, 0.71, 0.78) * (0.6 + 0.42 * b + grain * 0.11);
            (
                sand.lerp(slate, plate) * (1. - seam * 0.34),
                0.32 * plate + 0.16 * b + 0.112 * grain + 0.09 * c - 0.11 * seam,
                0.78 + 0.12 * plate + 0.1 * c - 0.33 * seam,
            )
        }
        Finish::Bark => {
            // Wind the fissures around knots, then split the larger plates
            // into narrow fibres. All three maps follow the same grain.
            let u = x + 0.041 * a + 0.012 * b + 0.004 * c;
            let fissure = field(u, y, 26, 4, 110);
            let ridge = smooth((fissure - 0.24) * 3.7);
            let fibre = field(u, y, 119, 9, 111);
            let plate = field(u, y, 62, 19, 112);
            let flake = smooth((plate + 0.23 * c - 0.73) * 6.);
            let split = 1. - smooth((plate + 0.14 * fibre - 0.5).abs() * 15.);
            // Fine transverse fractures interrupt the long vertical plates.
            let breakage = field(u, y + 0.028 * plate, 13, 59, 113);
            let crack = (1. - smooth((breakage - 0.48).abs() * 19.)) * (1. - ridge * 0.78);
            let colony = field(x, y, 11, 16, 114) + 0.21 * c + 0.12 * grain;
            let lichen = smooth((colony - 0.91) * 13.) * (0.53 + grain * 0.47);
            let albedo = 0.35 + 0.31 * ridge + 0.16 * fibre + 0.14 * flake + 0.14 * grain
                - 0.22 * split
                - 0.24 * crack;
            let tint = Vec3::new(1., 0.96, 0.94).lerp(Vec3::new(0.94, 0.99, 1.), flake);
            (
                (tint * albedo).lerp(Vec3::new(0.72, 0.84, 0.64), lichen),
                0.42 * ridge + 0.21 * fibre + 0.19 * flake + 0.09 * grain
                    - 0.24 * split
                    - 0.18 * crack
                    + 0.12 * lichen,
                (0.54 + 0.46 * ridge - 0.29 * split - 0.31 * crack).max(0.14),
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
            // Broken, meandering shrinkage cracks with pale, raised edges.
            let d = (b + 0.17 * c - 0.58).abs();
            let crack = (1. - smooth(d * 19.)) * smooth((a - 0.26) * 3.);
            let lip = (1. - smooth(d * 7.)) * (1. - crack);
            let clay = Vec3::new(0.79, 0.86, 0.91).lerp(Vec3::new(1., 0.94, 0.81), a);
            (
                (clay * (base + 0.11 * lip)).lerp(Vec3::new(1., 0.97, 0.93), grit)
                    * (1. - 0.41 * crack),
                h + 0.18 * grit + 0.07 * lip - 0.29 * crack,
                0.8 + 0.2 * c - 0.46 * crack,
            )
        }
        Finish::Crag => {
            // Fractured beds, inclusions and pits all share one relief
            // field. Wrap the domain before sampling every octave.
            let u = x + 0.049 * b + 0.021 * a + 0.006 * c;
            let v = y + 0.078 * a - 0.012 * b + 0.005 * c;
            let seam = field(u, v, 7, 19, 107);
            let cleavage = field(u - 0.052 * a, v + 0.017 * b, 19, 6, 108);
            let fracture = (seam - 0.52).abs().min((cleavage - 0.51).abs() + 0.017 * b);
            let crack = (1. - smooth(fracture * 24.)) * (0.43 + 0.57 * c);
            let plate = smooth(fracture * 6.);
            let mineral = field(x + 0.013 * a, y + 0.004 * b, 123, 91, 118);
            let speck = smooth((mineral + 0.19 * grain - 0.78) * 6.);
            let vein = (1. - smooth((seam + 0.06 * cleavage - 0.68).abs() * 31.))
                * smooth((a - 0.38) * 4.);
            let pit = smooth((grain + 0.34 * c - 1.03) * 6.);
            let tint = Vec3::new(0.79, 0.9, 0.96).lerp(Vec3::new(1.03, 0.91, 0.78), a);
            let albedo = tint
                * (base * 0.78 + 0.13 * plate + 0.12 * mineral - 0.3 * crack + 0.13 * speck
                    - 0.1 * pit);
            (
                albedo.lerp(Vec3::new(0.98, 0.94, 0.89), vein * 0.69),
                0.19 + 0.41 * h + 0.38 * plate + 0.08 * mineral - 0.26 * crack + 0.04 * vein
                    - 0.08 * pit,
                0.72 + 0.24 * plate - 0.43 * crack - 0.23 * pit,
            )
        }
        Finish::Setts => {
            let v = y * 16. + 0.13 * (b - 0.5) + 0.044 * c;
            let row = v.floor() as i32;
            let u = x * 10. + 0.5 * (row % 2) as f32 + 0.18 * (a - 0.5) + 0.052 * c;
            let block = region.hash((u.floor() as i32).rem_euclid(10), row.rem_euclid(16), 108);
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

// The left strip of the neutral tile is reserved for grass. Leave at
// least one full mip gutter between it and NEUTRAL at the centre.
pub fn blade_uv(edge: f32, t: f32) -> [f32; 2] {
    [
        (TILE as f32 + 112. + edge * 80.) / WIDTH as f32,
        ((2 * TILE + PAD) as f32 + (1. - t) * PERIOD as f32) / HEIGHT as f32,
    ]
}

pub fn rosette_uv(edge: f32, t: f32) -> [f32; 2] {
    let [u, v] = blade_uv(edge, t);
    [u + 288. / WIDTH as f32, v]
}

fn blade_strip(maps: &mut [Vec<u8>; 3], region: super::terrain::Region) {
    for j in 0..TILE {
        let t = 1. - ((j as f32 - PAD as f32) / PERIOD as f32).clamp(0., 1.);
        for i in 0..224 {
            let x = (i as f32 - 112.) / 80.;
            let fibre = region.noise(x * 19., t * 2.1, 1., 8251);
            let grain = region.hash(i, j as i32, 8252);
            let rib = 1. - smooth(x.abs() * 12.);
            let ridge = 0.56 * (0.48 - fibre) + 0.17 * x.signum() + 0.47 * x.signum() * rib;
            let n = Vec3::new(ridge, 0.07 * (grain - 0.5), 1.).normalize();
            let l = 0.70 + 0.15 * fibre + 0.06 * grain + 0.12 * rib + 0.07 * t;
            let tint = Vec3::new(0.88, 1., 0.95).lerp(Vec3::new(1., 0.98, 0.72), t * t);
            let idx = ((2 * TILE + j) * WIDTH + TILE + i as usize) * 4;
            maps[0][idx..idx + 3].copy_from_slice(&(tint * l).to_array().map(|v| (255. * v) as u8));
            maps[1][idx..idx + 3].copy_from_slice(&n.to_array().map(|v| (128. + 127. * v) as u8));
            maps[2][idx..idx + 3].copy_from_slice(&[
                (185. + 70. * t) as u8,
                (192. - 41. * fibre - 25. * rib) as u8,
                0,
            ]);

            // Broader leaves carry paired lateral veins on the other half of the tile.
            let lateral =
                (t * 9.2 - x.abs() * (2.8 + 0.9 * x.abs()) + 0.15 * fibre).rem_euclid(1.) - 0.5;
            let vein = (1. - smooth(lateral.abs() * 8.)) * (1. - x.abs().min(1.));
            let relief = vein * lateral.signum();
            let n = Vec3::new(
                ridge * 0.56 + 0.22 * relief * x.signum(),
                -0.27 * relief,
                1.,
            )
            .normalize();
            let l = 0.66 + 0.17 * fibre + 0.089 * grain + 0.21 * rib + 0.12 * vein + 0.09 * t;
            let idx = idx + 288 * 4;
            maps[0][idx..idx + 3].copy_from_slice(&[
                (245. * l) as u8,
                (255. * l) as u8,
                (228. * l) as u8,
            ]);
            maps[1][idx..idx + 3].copy_from_slice(&n.to_array().map(|v| (128. + 127. * v) as u8));
            maps[2][idx..idx + 3].copy_from_slice(&[
                (170. + 85. * t) as u8,
                (176. - 38. * fibre - 19. * vein) as u8,
                0,
            ]);
        }
    }
}

pub fn material(images: &mut Assets<Image>) -> StandardMaterial {
    let mut maps: [Vec<u8>; 3] = std::array::from_fn(|_| vec![255; WIDTH * HEIGHT * 4]);
    // Initialise the neutral texels before painting the grass strip.
    for j in 2 * TILE..3 * TILE {
        for i in TILE..WIDTH {
            let idx = (j * WIDTH + i) * 4;
            maps[1][idx..idx + 3].copy_from_slice(&[128, 128, 255]);
            maps[2][idx..idx + 3].copy_from_slice(&[255, 232, 0]);
        }
    }
    let byte = |x: f32| (x * 255. + 0.5) as u8;
    // Generate independent swatches on the existing pool, then pack in atlas order.
    let region = land();
    blade_strip(&mut maps, region);
    let swatches = super::landscape::parallel(&FINISHES, |&kind| {
        let mut data: Vec<_> = (0..PERIOD * PERIOD)
            .map(|i| sample(region, kind, i % PERIOD, i / PERIOD))
            .collect();
        if matches!(kind, Finish::Meadow) {
            meadow_fibres(&mut data);
        }
        data
    });
    for (kind, data) in FINISHES.into_iter().zip(swatches) {
        for j in 0..TILE {
            for i in 0..TILE {
                let at = |x: usize, y: usize| {
                    data[((y + PERIOD - PAD) % PERIOD) * PERIOD + (x + PERIOD - PAD) % PERIOD]
                };
                let (rgb, relief, ao) = at(i, j);
                let dx = at(i + PERIOD - 1, j).1 - at(i + 1, j).1;
                let dy = at(i, j + PERIOD - 1).1 - at(i, j + 1).1;
                let (scale, rough) = match kind {
                    Finish::Bark => (0.48, 0.86),
                    Finish::Crag => (0.56, 0.81),
                    Finish::Setts => (0.68, 0.76),
                    Finish::Earth => (0.62, 0.91),
                    Finish::Meadow => (0.59, 0.83),
                    Finish::Snow => (0.69, 0.91),
                    Finish::Scree => (0.53, 0.92),
                };
                let normal = Vec3::new(dx, -dy, scale).normalize() * 0.5 + Vec3::splat(0.5);
                let idx =
                    ((j + kind as usize / 2 * TILE) * WIDTH + i + kind as usize % 2 * TILE) * 4;
                maps[0][idx..idx + 3].copy_from_slice(&rgb.to_array().map(byte));
                maps[1][idx..idx + 3].copy_from_slice(&normal.to_array().map(byte));
                let roughness = rough + 0.19 * (1. - ao) - 0.16 * relief;
                maps[2][idx..idx + 3].copy_from_slice(&[byte(ao), byte(roughness), 0]);
                if matches!(kind, Finish::Crag) {
                    maps[2][idx + 3] = byte(relief);
                }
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
    fn plant_maps_leave_the_neutral_texel_untouched() {
        let mut maps = std::array::from_fn(|_| vec![0; WIDTH * HEIGHT * 4]);
        blade_strip(&mut maps, super::super::terrain::Region(4217));
        for uv in [blade_uv(0., 0.5), rosette_uv(0., 0.5), NEUTRAL] {
            let index =
                ((uv[1] * HEIGHT as f32) as usize * WIDTH + (uv[0] * WIDTH as f32) as usize) * 4;
            assert_eq!(maps[0][index] > 0, uv != NEUTRAL);
            assert_eq!(maps[1][index + 2] > 200, uv != NEUTRAL);
            assert_eq!(maps[2][index + 1] > 0, uv != NEUTRAL);
            assert_eq!(maps[2][index + 2], 0);
        }
    }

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
            assert!(u < 0.5 && v > 0.5 && v < 0.75);
            for kind in [Finish::Snow, Finish::Scree] {
                let [u, v] = uv(kind, 0, 0, p);
                assert_eq!(u < 0.5, matches!(kind, Finish::Snow));
                assert!(v > 0.75 && v < 1.);
            }
        }
        const { assert!(NEUTRAL[0] > 0.5 && NEUTRAL[1] == 0.625) };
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
                let (rgb, h, ao) = sample(land(), kind, i, (i * 13) % PERIOD);
                let v = Vec3::new(rgb.x, h, ao);
                assert!(v.is_finite() && (0.0..=1.).contains(&ao));
                lo = lo.min(v);
                hi = hi.max(v);
            }
            assert!((hi - lo).min_element() > 0.08);
        }
    }
}
