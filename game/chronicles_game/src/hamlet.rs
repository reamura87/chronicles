//! A small timber clock house inside the original market obstacle.
use super::{landscape::Batch, terrain::land};
use bevy::prelude::*;

fn beam(out: &mut Batch, center: Vec3, size: Vec3, angle: f32, color: Vec3) {
    let rot = Quat::from_rotation_z(angle);
    for (n, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ] {
        for sign in [-1., 1.] {
            let normal = rot * (sign * n);
            for (a, b) in [
                (-1., -1.),
                (1., -1.),
                (1., 1.),
                (-1., -1.),
                (1., 1.),
                (-1., 1.),
            ] {
                let p = center + rot * ((sign * n + sign * a * u + b * v) * size * 0.5);
                out.vertex(p, normal, color * (0.95 + 0.05 * b));
            }
        }
    }
}

pub fn landmark() -> Mesh {
    let mut out = Batch::default();
    let mut block = |p: [f32; 3], s: [f32; 3], r, c| beam(&mut out, p.into(), s.into(), r, c);
    let oak = Vec3::new(0.21, 0.094, 0.038);
    let plaster = Vec3::new(0.91, 0.731, 0.47);
    let stone = Vec3::new(0.51, 0.455, 0.36);
    block([0., 1.28, 0.], [1.45, 2.56, 1.45], 0., plaster);
    for row in 0..4 {
        for i in 0..4 {
            let d = i as f32 * 0.4 - 0.6;
            let y = 0.09 + row as f32 * 0.18;
            let tint = stone * (0.72 + land().hash(i, row, 142) * 0.39);
            for s in [-1., 1.] {
                block([d, y, s * 0.74], [0.39, 0.173, 0.13], 0., tint);
                block([s * 0.74, y, d], [0.13, 0.173, 0.39], 0., tint);
            }
        }
    }
    for y in [0.77, 1.79, 2.49] {
        block([0., y, 0.], [1.64, 0.105, 1.64], 0., oak);
    }
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            block([s * 0.735, 1.61, t * 0.735], [0.12, 1.78, 0.12], 0., oak);
            block(
                [s * 0.48, 2.14, t * 0.747],
                [0.073, 0.78, 0.08],
                s * 0.65,
                oak,
            );
        }
        block([s * 0.748, 1.29, 0.], [0.06, 0.69, 0.64], 0., oak);
        for k in -1..=1 {
            block(
                [s * 0.786, 1.29, k as f32 * 0.182],
                [0.032, 0.555, 0.15],
                0.,
                Vec3::new(0.94, 0.46, 0.108),
            );
        }
        block([s * 0.8, 1.32, 0.], [0.04, 0.05, 0.64], 0., oak);
        for row in 0..12 {
            let f = row as f32 / 12.;
            block(
                [0., 2.59 + 0.064 * row as f32, s * 0.718],
                [1.5 * (1. - f), 0.065, 0.055],
                0.,
                plaster * 0.9,
            );
        }
        block([0., 2.9, s * 0.76], [0.09, 0.79, 0.075], 0., oak);
        block([s * 0.5, 2.83, 0.], [1.52, 0.12, 2.04], -s * 0.79, oak);
        for j in 0..9 {
            for k in 0..11 {
                let d = 0.967 - j as f32 * 0.112;
                let c = land().hash(j, k, if s > 0. { 301 } else { 302 });
                let clay = Vec3::new(0.61, 0.135, 0.058) * (0.69 + 0.53 * c);
                let moss = Vec3::new(0.32, 0.36, 0.052);
                let mix = super::terrain::smooth(
                    (land().noise(j as f32, k as f32, 2.5, 323) + 0.17 * c - 0.72) * 5.,
                );
                block(
                    [s * d, 3.46 - d + 0.015 * c, k as f32 * 0.19 - 0.95],
                    [0.219, 0.068, 0.186],
                    -s * 0.72,
                    clay.lerp(moss, mix),
                );
            }
        }
    }
    block(
        [0., 3.5, 0.],
        [0.165, 0.125, 2.12],
        0.,
        Vec3::new(0.51, 0.126, 0.058),
    );
    block([0., 0.785, 0.817], [0.79, 1.57, 0.073], 0., oak * 0.5);
    for i in -2..=2 {
        block(
            [i as f32 * 0.132, 0.745, 0.86],
            [0.126, 1.46, 0.04],
            0.,
            oak * 1.48,
        );
    }
    for y in [0.28, 1.18] {
        block([0., y, 0.89], [0.69, 0.065, 0.03], 0., oak * 0.51);
    }
    block(
        [0.23, 0.72, 0.923],
        [0.065, 0.085, 0.058],
        0.,
        Vec3::new(0.9, 0.53, 0.14),
    );
    out.mesh()
}
