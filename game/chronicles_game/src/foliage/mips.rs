//! Downsample cutout albedo, normal and ORM together. Empty space between
//! leaves must not turn into black borders or progressively erase branches.
use super::*;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};

const LEVELS: usize = 5; // 160, 80, 40, 20, 10 texels per botanical tile
const MASK: usize = (super::LEAF_CUTOFF * 255. + 0.999) as usize;

pub(super) fn filter(mut maps: [Image; 3]) -> [Image; 3] {
    let [albedo, normal, orm] = &mut maps;
    let colors = albedo.data.as_mut().unwrap();
    let normals = normal.data.as_mut().unwrap();
    let material = orm.data.as_mut().unwrap();
    let mut target = [0usize; 40];
    for (i, px) in colors.chunks_exact(4).enumerate() {
        target[i / WIDTH / TILE * 4 + i % WIDTH / TILE] += usize::from(px[3] as usize >= MASK);
    }
    let mut src = 0;
    let mut thresholds = [[MASK; 40]; LEVELS];
    for (level, cutoffs) in thresholds.iter_mut().enumerate().skip(1) {
        let dst = colors.len();
        let (w, h, size) = (WIDTH >> level, HEIGHT >> level, TILE >> level);
        let mut hist = [[0u32; 256]; 40];
        for y in 0..h {
            for x in 0..w {
                let start = src + 4 * (4 * y * w + 2 * x);
                let mut weight = 0.;
                let mut tint = Vec3::ZERO;
                let mut n = Vec3::ZERO;
                let mut surface = Vec2::ZERO;
                for i in [start, start + 4, start + 8 * w, start + 8 * w + 4] {
                    let alpha = colors[i + 3] as f32;
                    let rgb =
                        Vec3::new(colors[i] as f32, colors[i + 1] as f32, colors[i + 2] as f32);
                    let normal = Vec3::new(
                        normals[i] as f32,
                        normals[i + 1] as f32,
                        normals[i + 2] as f32,
                    );
                    tint += rgb * rgb * alpha;
                    n += (normal - 127.5) * (alpha / 127.5);
                    surface += Vec2::new(material[i] as f32, material[i + 1] as f32) * alpha;
                    weight += alpha;
                }
                let a = (weight * 0.25).round() as u8;
                let inv = 1. / weight.max(1.);
                let rgb = (tint * inv).to_array().map(|v| v.sqrt().round() as u8);
                colors.extend([rgb[0], rgb[1], rgb[2], a]);
                let variance = (1. - n.length() * inv).clamp(0., 1.);
                let normal = (n.normalize_or(Vec3::Z) * 127.5 + 127.5)
                    .to_array()
                    .map(|v| v.round() as u8);
                normals.extend([normal[0], normal[1], normal[2], 255]);
                let ao = surface.x * inv;
                let rough = surface.y * inv + variance * 64.;
                material.extend([ao.round() as u8, rough.round() as u8, 0, 255]);
                hist[y / size * 4 + x / size][a as usize] += 1;
            }
        }
        // Find the cutoff with the closest area, breaking ties in favour
        // of the original cutoff. Keep raw coverage for the next box filter.
        for (tile, counts) in hist.iter().enumerate() {
            let goal = target[tile] as f32 / (1usize << (2 * level)) as f32;
            let mut sum = 0.;
            let mut error = f32::INFINITY;
            let mut threshold = MASK;
            for a in (1..=255).rev() {
                sum += counts[a] as f32;
                let diff = (sum - goal).abs();
                if diff < error || (diff == error && a.abs_diff(MASK) < threshold.abs_diff(MASK)) {
                    threshold = a;
                    error = diff;
                }
            }
            cutoffs[tile] = threshold;
        }
        src = dst;
    }
    let mut dst = 4 * WIDTH * HEIGHT;
    for (level, cutoffs) in thresholds.iter().enumerate().skip(1) {
        let (w, size) = (WIDTH >> level, TILE >> level);
        for (tile, &cut) in cutoffs.iter().enumerate() {
            if cut == MASK {
                continue;
            }
            // Anchor both endpoints. A simple multiplier would dim opaque
            // interiors and clip the brighter side of the blade.
            let lut: [u8; 256] = std::array::from_fn(|a| {
                if a < cut {
                    (a * MASK / cut) as u8
                } else if a == 255 {
                    255
                } else {
                    (MASK + (a - cut) * (255 - MASK) / (255 - cut)) as u8
                }
            });
            let x0 = (tile % 4) * size;
            let y0 = (tile / 4) * size;
            for y in y0..y0 + size {
                for x in x0..x0 + size {
                    let i = dst + 4 * (y * w + x) + 3;
                    colors[i] = lut[colors[i] as usize];
                }
            }
        }
        dst += 4 * w * (HEIGHT >> level);
    }
    for image in &mut maps {
        image.texture_descriptor.mip_level_count = LEVELS as u32;
        image.sampler = ImageSampler::linear();
    }
    // A whole twig occupies just a few pixels at a distance. The coarsest
    // alpha levels join its needles into a solid sheet. Keep a finer cutout
    // while normal and roughness still integrate over the full footprint.
    maps[0].sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        lod_max_clamp: 1.65,
        ..ImageSamplerDescriptor::linear()
    });
    maps
}
