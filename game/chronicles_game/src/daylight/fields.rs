//! Tileable fields generated once at startup. The GPU filters the shape
//! and erosion octaves together, including across texture boundaries.
use super::*;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

fn field(p: Vec3, n: i32, seed: u64) -> f32 {
    let p = p * n as f32;
    let i = p.floor().as_ivec3();
    let f = p - p.floor();
    let t = f * f * (Vec3::splat(3.) - 2. * f);
    let row = |y: i32, z: i32| {
        let h = |x: i32| {
            terrain::Region(seed).hash(
                (i.x + x).rem_euclid(n),
                (i.y + y).rem_euclid(n),
                (i.z + z).rem_euclid(n) as u64,
            )
        };
        h(0).lerp(h(1), t.x)
    };
    let layer = |z| row(0, z).lerp(row(1, z), t.y);
    layer(0).lerp(layer(1), t.z)
}

/// Round lumps packed against each other: one in the heart of a lump, less
/// towards the creases between them. This is what makes a cloud billow.
fn lumps(p: Vec3, n: i32, seed: u64) -> f32 {
    let p = p * n as f32;
    let i = p.floor().as_ivec3();
    let mut near = 9_f32;
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let c = i + IVec3::new(x, y, z);
                let w = c.rem_euclid(IVec3::splat(n));
                let at = |k: u64| terrain::Region(seed + k).hash(w.x, w.y, w.z as u64);
                let heart = c.as_vec3() + Vec3::new(at(0), at(1), at(2));
                near = near.min(p.distance_squared(heart));
            }
        }
    }
    (1. - near.sqrt()).clamp(0., 1.)
}

pub(super) fn generate(volume: bool) -> Image {
    let size = if volume { 64 } else { 512 };
    let depth = if volume { size } else { 1 };
    let slices: Vec<usize> = (0..depth).collect();
    let pixels = crate::landscape::parallel(&slices, |&z| {
        let mut pixels = Vec::with_capacity(2 * size * size);
        for y in 0..size {
            for x in 0..size {
                let p = Vec3::new(x as f32, y as f32, z as f32) / size as f32;
                let (shape, fine) = if volume {
                    let billows = 0.62 * lumps(p, 5, 203) + 0.38 * lumps(p, 11, 311);
                    (
                        (0.56 * field(p, 4, 112) + 0.62 * billows - 0.02).clamp(0., 1.),
                        1. - 0.62 * lumps(p, 8, 109) - 0.38 * lumps(p, 17, 73),
                    )
                } else {
                    let q = p + Vec3::new(field(p, 5, 4), field(p, 5, 19), 0.) * 0.094;
                    let ridge = |freq, seed| 1. - (2. * field(q, freq, seed) - 1.).abs();
                    let massif = 0.56 * field(q, 7, 21) + 0.44 * ridge(12, 15);
                    let rock = 0.52 * ridge(28, 17)
                        + 0.28 * ridge(57, 18)
                        + 0.14 * ridge(114, 19)
                        + 0.06 * ridge(225, 20);
                    ((massif * 0.82 + rock * 0.43 - 0.25).clamp(0., 1.), rock)
                };
                pixels.extend([(shape * 255.) as u8, (fine * 255.) as u8]);
            }
        }
        pixels
    })
    .concat();
    let mut img = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: depth as u32,
        },
        if volume {
            TextureDimension::D3
        } else {
            TextureDimension::D2
        },
        pixels,
        TextureFormat::Rg8Unorm,
        default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

#[test]
fn both_fields_repeat_without_a_seam() {
    for n in [4, 7, 16, 225] {
        let p = Vec3::new(0.25, 0.125, 0.75);
        assert_eq!(field(p, n, 17), field(p + Vec3::ONE, n, 17));
        assert!((field(p, n, 17) - field(p + Vec3::X * 0.000001, n, 17)).abs() < 0.001);
        assert!((lumps(p, n, 17) - lumps(p + Vec3::ONE, n, 17)).abs() < 0.001);
    }
}
