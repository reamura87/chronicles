//! Roofs as they are laid: ties, rafters, collars and purlins, then boards
//! or battens, then row upon row of straw, shingles or tiles up to the
//! ridge. The gables under them are built like the walls.
mod joined;
use super::{
    frame::{End, Frame, Make, Slope, Wing},
    kit::{Kit, ease},
    mesh::{Site, hue, order},
    surface::Surface::*,
};
use bevy::prelude::*;
use chronicles_build::RoofProfile;
use chronicles_mind::culture::CultureKey;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cover {
    Straw,
    /// Flat tiles that overlap.
    Tiles,
    Shingles,
    Slates,
    /// Pans with half-round tiles over their joints.
    Roman,
}

fn cover_of(site: &Site) -> Cover {
    let f = &site.f;
    if f.style.resolve_roof(site.bp.roof) == RoofProfile::SteepThatch || f.make == Make::Daub {
        return Cover::Straw;
    }
    match f.make {
        Make::Classic => Cover::Roman,
        Make::Brick | Make::Modern => Cover::Slates,
        _ if site.bp.culture == CultureKey::NorthernMist => Cover::Shingles,
        _ => Cover::Tiles,
    }
}

pub(super) fn raise(k: &mut Kit, site: &Site) {
    let f = &site.f;
    if f.ceiling && !k.bare && !f.over_rooms {
        ceiling(k, site);
    }
    if f.joined {
        joined::raise(k, site);
        return;
    }
    if f.flat {
        flat(k, site);
        return;
    }
    let n = f.wings.len();
    for (i, w) in f.wings.iter().enumerate() {
        let part = |a: f32, b: f32| [order(a, b, i, n), order(a, b, i + 1, n)];
        if !f.ceiling && !k.bare && !f.over_rooms {
            timbers(k, site, w, part(0.68, 0.76), i as i32 * 100);
        }
        gables(k, site, w, part(0.74, 0.78), i as i32);
        let slopes = f.slopes(w);
        for (j, s) in slopes.iter().enumerate() {
            let t = part(0.77, 0.87);
            let t = [
                order(t[0], t[1], j, slopes.len()),
                order(t[0], t[1], j + 1, slopes.len()),
            ];
            cover(k, site, s, t, (i * 10 + j) as i32);
        }
        k.due(0.875);
        ridge(k, site, w);
    }
}

/// Rafters in pairs with a collar, ties across, and purlins along.
fn timbers(k: &mut Kit, site: &Site, w: &Wing, t: [f32; 2], salt: i32) {
    let f = &site.f;
    let (sin, cos) = f.pitch.sin_cos();
    let rough = f.make == Make::Daub;
    let n = (w.long / 0.72).round().max(1.) as usize;
    let rise = w.wide * 0.5 * f.pitch.tan();
    k.sky = 0.5;
    for i in 0..=n {
        k.due(order(t[0], t[1], i, n + 1));
        let s = ease(0.05, w.long - 0.05, i as f32 / n as f32);
        let hip = |k: usize, d: f32| {
            if w.hip[k] {
                (d / (w.wide * 0.5)).min(1.)
            } else {
                1.
            }
        };
        let far = hip(0, s).min(hip(1, w.long - s));
        let tint = site.wood(salt + i as i32 * 3);
        let foot = w.o + w.a * s;
        for side in [0., 1.] {
            let inward = if side == 0. { w.b } else { -w.b };
            let start = foot + w.b * (w.wide * side);
            let up = inward * cos + Vec3::Y * sin;
            let nor = Vec3::Y * cos - inward * sin;
            let long = w.wide * 0.5 / cos * far;
            let a = start - up * (f.over / cos - 0.05) - nor * 0.095;
            let b = start + up * (long + 0.03) - nor * 0.095;
            if rough {
                k.rod(a, b, [0.055, 0.042], 7, Pole, tint);
            } else {
                k.beam(a, b, 0.10, 0.13, nor, Timber, tint);
            }
        }
        if far > 0.99 && w.wide > 2.5 {
            // A collar two thirds up holds the pair together.
            let v = 0.60;
            let at = |x: f32| foot + w.b * x + Vec3::Y * (rise * v - 0.12);
            let (a, b) = (at(w.wide * 0.5 * v), at(w.wide * (1. - 0.5 * v)));
            if rough {
                k.rod(a, b, [0.045, 0.04], 6, Pole, tint);
            } else {
                k.beam(a, b, 0.08, 0.12, Vec3::Y, Timber, tint);
            }
        }
    }
    // Ties, every other metre and over no gable.
    let m = (w.long / 2.).floor() as usize;
    for i in 1..=m {
        let s = w.long * i as f32 / (m + 1) as f32;
        k.due(t[0]);
        let a = w.o + w.a * s - w.b * 0.06 - Vec3::Y * (f.lift + 0.02);
        let b = a + w.b * (w.wide + 0.12);
        let tint = site.wood(salt + 60 + i as i32);
        if rough {
            k.rod(a, b, [0.085, 0.075], 8, Pole, tint);
        } else {
            // It was sawn from a tree that rose a little.
            let mid = a.lerp(b, 0.5) + Vec3::Y * 0.05;
            k.beam(a, mid + (mid - a) * 0.01, 0.17, 0.21, Vec3::Y, Timber, tint);
            k.beam(mid, b, 0.17, 0.21, Vec3::Y, Timber, tint);
            if rise > 1.2 && w.wide > 3. {
                let post = mid + Vec3::Y * 0.08;
                k.beam(
                    post,
                    post + Vec3::Y * (rise * 0.60 - 0.30),
                    0.14,
                    0.14,
                    w.a,
                    Timber,
                    tint,
                );
                for d in [w.a, -w.a, w.b, -w.b] {
                    let c = post + Vec3::Y * (rise * 0.60 - 0.85);
                    let e = c + d * 0.42 + Vec3::Y * 0.44;
                    k.beam(c, e, 0.07, 0.10, d.cross(Vec3::Y), Timber, tint);
                }
            }
        }
    }
    // A board closes what is open between the plate and the rafters.
    for side in [0., 1.] {
        let out = if side == 0. { -w.b } else { w.b };
        let a = w.o + w.b * (w.wide * side) + out * (f.half - 0.03) - Vec3::Y * (f.lift * 0.62);
        let tint = site.wood(salt + 85);
        let (a, b) = (a, a + w.a * w.long);
        if !w.hip[0] && !w.hip[1] {
            k.beam(a, b, 0.05, f.lift * 0.78, Vec3::Y, Timber, tint);
        }
    }
    // Purlins half way up, on both sides.
    k.due(t[1]);
    for x in [0.27, 0.73] {
        let d = (0.5 - (x - 0.5_f32).abs()) * w.wide * f.pitch.tan();
        let in_ = |k: usize| if w.hip[k] { w.wide * 0.27 } else { 0. };
        let a = w.o + w.a * in_(0) + w.b * (w.wide * x) + Vec3::Y * (d - 0.25);
        let b = a + w.a * (w.long - in_(0) - in_(1));
        if rough {
            k.rod(a, b, [0.06, 0.05], 7, Pole, site.wood(salt + 80));
        } else {
            k.beam(a, b, 0.13, 0.15, Vec3::Y, Timber, site.wood(salt + 80));
        }
    }
    k.sky = 1.;
}

/// Coffers under the roof of a stone house, plain plaster in later ones.
fn ceiling(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let y = f.plate - 0.02;
    let classic = f.make == Make::Classic;
    let wood = hue(f.style.furniture_wood, 0.3) * 0.72;
    k.sky = 0.5;
    let n = f.cells.len();
    for (i, &(x, z)) in f.cells.keys().enumerate() {
        k.due(order(0.68, 0.76, i, n));
        let o = Vec3::new(f32::from(x), y, f32::from(z));
        let (s, t) = if classic {
            (Plaster, Vec3::new(0.26, 0.36, 0.44))
        } else {
            (Plaster, Vec3::ONE)
        };
        k.patch(o, Vec3::X, Vec3::Z, [0., 1.], [0., 1.], Vec3::NEG_Y, s, t);
        if !classic {
            continue;
        }
        if !k.fine {
            continue;
        }
        for (u, v) in [(Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for (d, w) in [(0., 0.13), (0.5, 0.09)] {
                let a = o + v * d - Vec3::Y * (w * 0.5);
                k.beam(a, a + u, w, w, Vec3::Y, Timber, wood);
            }
        }
        // A gilded rose in every coffer.
        for (a, b) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            let c = o + Vec3::new(a, -0.004, b);
            k.stone(
                c,
                Vec3::new(0.055, 0.022, 0.055),
                7,
                Metal,
                Vec3::new(1.2, 0.82, 0.32),
            );
        }
    }
    k.sky = 1.;
}

fn flat(k: &mut Kit, site: &Site) {
    let f = &site.f;
    if f.church {
        // The lead roof of a castle lies behind its battlements.
        k.due(0.80);
        for w in &f.wings {
            let c = w.o + w.a * w.long + w.b * w.wide;
            let (a, c) = (w.o.min(c), w.o.max(c) + Vec3::Y * 0.16);
            k.block(a, c, Stone, Vec3::splat(0.62));
        }
        return;
    }
    let tint = hue(f.style.roof_color, 0.4) * 0.7;
    for (i, w) in f.wings.iter().enumerate() {
        k.due(0.78 + 0.01 * (i % 8) as f32);
        let a = w.o - (w.a + w.b) * f.over;
        let c = w.o + w.a * (w.long + f.over) + w.b * (w.wide + f.over) + Vec3::Y * 0.22;
        k.block(a.min(c), a.max(c), Plaster, tint);
        k.due(0.86);
        let e = Vec3::new(0.12, 0., 0.12);
        let (lo, hi) = (a.min(c), a.max(c));
        k.block(
            lo + e + Vec3::Y * 0.22,
            hi - e + Vec3::Y * 0.02,
            Stone,
            Vec3::splat(0.75),
        );
    }
}

/// The wall between the last rafters and the plate.
fn gables(k: &mut Kit, site: &Site, w: &Wing, t: [f32; 2], salt: i32) {
    let f = &site.f;
    let rise = w.wide * 0.5 * f.pitch.tan();
    for e in 0..2 {
        if w.hip[e] || w.ends[e] == End::None {
            continue;
        }
        k.due(t[e]);
        let out = if e == 0 { -w.a } else { w.a };
        // Oak houses reach out over the street above the first floor.
        let jetty = if f.make == Make::Framed
            && w.ends[e] == End::Free
            && !f.style.log_courses
            && !f.church
        {
            0.20
        } else {
            0.
        };
        let o = w.o + w.a * (w.long * e as f32) + out * (f.half - 0.02 + jetty);
        // Up from the wall plate; the roof itself begins a little higher.
        let p = |x: f32, y: f32| o + w.b * x + Vec3::Y * (y - f.lift);
        let rise = rise + f.lift;
        let peak = p(w.wide * 0.5, rise - 0.05);
        let (s, tint) = match f.make {
            Make::Framed if f.style.log_courses => (Timber, hue(f.style.wall_color, 0.3) * 0.9),
            Make::Framed if f.church => (Ashlar, Vec3::ONE),
            Make::Framed => (Plaster, hue(f.style.wall_color, 0.55) * 0.96),
            Make::Daub => (Wattle, Vec3::ONE),
            Make::Classic => (Plaster, hue(f.style.wall_color, 0.45)),
            Make::Brick => (Brick, hue(f.style.wall_accent, 0.15)),
            _ => (Plaster, hue(f.style.wall_color, 0.5)),
        };
        let uv = |q: Vec3| Vec2::new(q.dot(w.b), -q.y);
        for (off, sky) in [(0., 1.), (-0.06, 0.5)] {
            k.sky = sky;
            let foot = f.lift - 0.03;
            k.patch(
                p(0., 0.) + out * off,
                w.b,
                Vec3::Y,
                [0., w.wide],
                [0., foot],
                out * (sky - 0.75).signum(),
                s,
                tint,
            );
            let q = [p(0., foot), p(w.wide, foot), peak, peak].map(|q| q + out * off);
            let q = if (q[1] - q[0]).cross(q[2] - q[0]).dot(out) * (sky - 0.75) < 0. {
                [q[1], q[0], q[2], q[2]]
            } else {
                q
            };
            k.quad(q, q.map(uv), s, tint);
        }
        k.sky = 1.;
        match f.make {
            Make::Framed if !f.style.log_courses && !f.church => {
                let oak = |j: i32| site.wood(salt * 17 + j + e as i32 * 40 + 700);
                let at = out * 0.012;
                k.beam(
                    p(-0.12, 0.07) + at,
                    p(w.wide + 0.12, 0.07) + at,
                    0.17,
                    0.20,
                    Vec3::Y,
                    Timber,
                    oak(0),
                );
                // Joists carry it out, each with a bracket under it.
                let m = (w.wide / 0.5).round() as usize;
                for j in 0..=m {
                    let x = ease(0.06, w.wide - 0.06, j as f32 / m as f32);
                    if jetty > 0. {
                        let c = p(x, -0.07);
                        k.beam(
                            c - out * (jetty + 0.1),
                            c + out * 0.07,
                            0.11,
                            0.11,
                            Vec3::Y,
                            Timber,
                            oak(j as i32),
                        );
                        if j % 2 == 0 {
                            let a = p(x, -0.50) - out * (jetty - 0.02);
                            let b = p(x, -0.13) - out * 0.02;
                            k.beam(a, b, 0.09, 0.10, w.b, Timber, oak(j as i32 + 1));
                        }
                    }
                    let top =
                        (0.5 - (x / w.wide - 0.5).abs()) * w.wide * f.pitch.tan() + f.lift - 0.14;
                    if top > 0.25 && j > 0 && j < m {
                        k.beam(
                            p(x, 0.16) + at,
                            p(x, top) + at,
                            0.11,
                            0.07,
                            out,
                            Timber,
                            oak(j as i32 + 9),
                        );
                    }
                }
                if rise > 1.5 {
                    let v = rise * 0.52;
                    let x = w.wide * 0.5 * (v - f.lift).max(0.) / (rise - f.lift);
                    k.beam(
                        p(x, v) + at,
                        p(w.wide - x, v) + at,
                        0.075,
                        0.13,
                        Vec3::Y,
                        Timber,
                        oak(30),
                    );
                    // A loft window between the middle studs.
                    let m = w.wide * 0.5;
                    let (lo, hi) = (v * 0.32, v * 0.80);
                    let o2 = p(m, 0.) + out * 0.03;
                    k.patch(
                        o2,
                        w.b,
                        Vec3::Y,
                        [-0.18, 0.18],
                        [lo, hi],
                        out,
                        Glass,
                        Vec3::splat(0.8),
                    );
                    for (a, b) in [
                        ((-0.20, lo), (0.20, lo)),
                        ((-0.20, hi), (0.20, hi)),
                        ((-0.19, lo), (-0.19, hi)),
                        ((0.19, lo), (0.19, hi)),
                    ] {
                        let q = |c: (f32, f32)| o2 + w.b * c.0 + Vec3::Y * c.1;
                        let up = if a.0 == b.0 { w.b } else { Vec3::Y };
                        k.beam(q(a), q(b), 0.09, 0.05, up, Timber, oak(31));
                    }
                }
            }
            Make::Classic if w.ends[e] == End::Free => {
                // A pediment: a level cornice, two that rake, and a boss.
                let white = Vec3::new(1.0, 0.97, 0.90);
                let edge = out * 0.05;
                k.beam(
                    p(-0.30, 0.05) + edge,
                    p(w.wide + 0.30, 0.05) + edge,
                    0.26,
                    0.10,
                    Vec3::Y,
                    Marble,
                    white,
                );
                for x in [0., w.wide] {
                    let a = p(
                        x + (x - w.wide * 0.5).signum() * 0.3,
                        f.lift - 0.3 * f.pitch.tan(),
                    ) + edge;
                    k.beam(
                        a,
                        peak + Vec3::Y * 0.02 + edge,
                        0.24,
                        0.10,
                        Vec3::Y,
                        Marble,
                        white,
                    );
                }
                let c = p(w.wide * 0.5, rise * 0.40) + out * 0.01;
                let ring: Vec<_> = (0..=16)
                    .map(|j| {
                        let t = std::f32::consts::TAU * j as f32 / 16.;
                        let r = (rise * 0.20).clamp(0.12, 0.3);
                        (c + w.b * t.cos() * r + Vec3::Y * t.sin() * r, 0.030)
                    })
                    .collect();
                k.tube(&ring, 7, Marble, white);
                k.stone(c, Vec3::splat(0.09), 4, Marble, white);
                k.turned(
                    peak + Vec3::Y * 0.10 + edge,
                    &[
                        (0.05, 0.),
                        (0.09, 0.05),
                        (0.05, 0.12),
                        (0.10, 0.22),
                        (0.02, 0.36),
                    ],
                    10,
                    0.,
                    Clay,
                    Vec3::ONE,
                );
            }
            Make::Framed => {}
            Make::Daub => {
                for x in [0.33, 0.5, 0.67] {
                    let top = (0.5 - (x - 0.5_f32).abs()) * w.wide * f.pitch.tan() + f.lift;
                    let c = out * 0.03;
                    k.rod(
                        p(x * w.wide, 0.) + c,
                        p(x * w.wide, top) + c,
                        [0.045, 0.035],
                        6,
                        Pole,
                        site.wood(salt + 44),
                    );
                }
            }
            _ => {}
        }
        // Boards along the edge of the roof keep the wind out.
        if w.ends[e] == End::Free && f.make != Make::Classic {
            k.due(0.865);
            let far = f.over * 0.85 - (f.half - 0.02 + jetty);
            for x in [0., w.wide] {
                let side = if x == 0. { -1. } else { 1. };
                let low = p(x + side * f.over, f.lift - f.over * f.pitch.tan() - 0.05) + out * far;
                let top = peak + out * far + Vec3::Y * 0.02;
                k.beam(
                    low,
                    top,
                    0.035,
                    0.20,
                    Vec3::Y,
                    Timber,
                    site.wood(salt + 45) * 1.1,
                );
            }
        }
    }
}

fn cover(k: &mut Kit, site: &Site, s: &Slope, t: [f32; 2], salt: i32) {
    let f = &site.f;
    let kind = cover_of(site);
    let r = |a: i32, b: i32| site.roll(salt * 977 + a, 800 + b);
    // Boards on the rafters, seen from below.
    k.due(t[0]);
    let [a0, a1] = s.span(0.);
    let [b0, b1] = s.span(s.high);
    let under = s.nor * -0.03;
    let q = [
        s.at(a0, 0.),
        s.at(a1, 0.),
        s.at(b1.max(b0), s.high),
        s.at(b0, s.high),
    ]
    .map(|p| p + under);
    let straw = kind == Cover::Straw;
    let face = if straw { Thatch } else { Timber };
    let uv = |p: Vec3| {
        let d = p - s.o;
        if straw {
            Vec2::new(d.dot(s.up), d.dot(s.along))
        } else {
            Vec2::new(d.dot(s.along), d.dot(s.up))
        }
    };
    k.sky = 0.42;
    let q = if (q[1] - q[0]).cross(q[2] - q[0]).dot(s.nor) > 0. {
        [q[1], q[0], q[3], q[2]]
    } else {
        q
    };
    k.quad(q, q.map(uv), face, Vec3::splat(0.70));
    k.sky = 1.;
    let step = match kind {
        Cover::Straw => 0.36,
        Cover::Tiles => 0.19,
        Cover::Shingles => 0.21,
        Cover::Slates => 0.22,
        Cover::Roman => 0.42,
    };
    let rows = (s.high / step).ceil() as usize;
    let base = match kind {
        Cover::Straw => hue(f.style.roof_color, 0.35) * 0.98,
        Cover::Tiles => hue(f.style.roof_color, 0.20) * 0.86,
        Cover::Roman => Vec3::splat(1.02),
        Cover::Shingles => Vec3::new(0.78, 0.84, 0.74),
        Cover::Slates => Vec3::new(0.46, 0.50, 0.57),
    };
    if !k.fine && kind != Cover::Straw {
        // From afar the rows are only a pattern of light.
        for row in 0..rows {
            k.due(order(t[0], t[1], row, rows));
            let v = row as f32 * step;
            let v1 = (v + step).min(s.high);
            let ([a, b], [c, d]) = (s.span(v), s.span(v1));
            if b <= a || d < c {
                continue;
            }
            let q = [
                s.at(a, v) + s.nor * 0.05,
                s.at(b, v) + s.nor * 0.05,
                s.at(d, v1) + s.nor * 0.02,
                s.at(c, v1) + s.nor * 0.02,
            ];
            let q = turned_out(q, s.nor);
            let s2 = match kind {
                Cover::Shingles => Timber,
                Cover::Slates => Stone,
                _ => Clay,
            };
            k.quad(q, q.map(uv), s2, base * (0.82 + 0.26 * r(row as i32, 1)));
        }
        return;
    }
    for row in 0..rows {
        k.due(order(t[0], t[1], row, rows));
        let v = row as f32 * step;
        let [a, b] = s.span(v);
        if b - a < 0.06 {
            break;
        }
        match kind {
            Cover::Straw => straw_row(k, s, row, step, base, &r),
            Cover::Roman => roman_row(k, s, row, step, base, &r),
            _ => {
                let wide = match kind {
                    Cover::Tiles => 0.185,
                    Cover::Shingles => 0.15,
                    _ => 0.24,
                };
                let n = ((b - a) / wide).ceil() as usize;
                let shift = if row % 2 == 0 { 0. } else { 0.5 };
                for i in 0..=n {
                    let id = row as i32 * 131 + i as i32;
                    let w = wide
                        * if kind == Cover::Shingles {
                            0.7 + 0.6 * r(id, 2)
                        } else {
                            0.97
                        };
                    let c = a + (i as f32 + shift) * wide - wide * 0.5;
                    let (u0, u1) = (
                        (c - w * 0.5 + wide * 0.5).max(a),
                        (c + w * 0.5 + wide * 0.5).min(b),
                    );
                    if u1 - u0 < 0.03 {
                        continue;
                    }
                    let slip = 0.014 * (r(id, 3) - 0.5);
                    let (v0, v1) = (v - 0.03 + slip, (v + step * 1.12).min(s.high));
                    let lift = 0.034 + 0.010 * r(id, 4);
                    let twist = 0.008 * (r(id, 5) - 0.5);
                    let p = |u: f32, v: f32, h: f32| s.at(u, v) + s.nor * h;
                    let q = [
                        p(u0, v0, lift + twist),
                        p(u1, v0, lift - twist),
                        p(u1, v1, 0.006),
                        p(u0, v1, 0.006),
                    ];
                    let tone = 0.68 + 0.52 * r(id, 6);
                    // A few are new, and a few have moss.
                    let odd = r(id, 7);
                    let tint = if odd > 0.965 {
                        base * Vec3::new(1.25, 1.15, 1.05)
                    } else if odd < 0.06 {
                        base * Vec3::new(0.62, 0.78, 0.48)
                    } else {
                        base * tone
                    };
                    let s2 = match kind {
                        Cover::Shingles => Timber,
                        Cover::Slates => Stone,
                        _ => Clay,
                    };
                    let off = Vec2::new(r(id, 8), r(id, 9)) * 3.;
                    let turn = |q: Vec3| {
                        let w = uv(q);
                        off + if kind == Cover::Shingles { w.yx() } else { w }
                    };
                    let q2 = turned_out(q, s.nor);
                    k.quad(q2, q2.map(turn), s2, tint);
                    // Its lower edge.
                    let e = [q[0] - s.nor * 0.018, q[1] - s.nor * 0.018, q[1], q[0]];
                    let e = turned_out(e, -s.up);
                    k.quad(
                        e,
                        e.map(|p| off + Vec2::new(p.dot(s.along), p.dot(s.nor))),
                        s2,
                        tint * 0.72,
                    );
                }
            }
        }
    }
}

fn turned_out(q: [Vec3; 4], n: Vec3) -> [Vec3; 4] {
    if (q[2] - q[0]).cross(q[3] - q[1]).dot(n) < 0. {
        [q[1], q[0], q[3], q[2]]
    } else {
        q
    }
}

/// One course of straw, thick and ragged at its lower end.
fn straw_row(
    k: &mut Kit,
    s: &Slope,
    row: usize,
    step: f32,
    base: Vec3,
    r: &impl Fn(i32, i32) -> f32,
) {
    let v = row as f32 * step;
    let [a, b] = s.span(v);
    let top = (v + step * 1.25).min(s.high + 0.06);
    let [c, d] = s.span(top.min(s.high));
    let m = if k.fine {
        ((b - a) / 0.17).ceil().max(2.) as usize
    } else {
        ((b - a) / 1.5).ceil().max(1.) as usize
    };
    let thick = if row == 0 { 0.25 } else { 0.205 };
    let flip = s.along.cross(s.up).dot(s.nor) < 0.;
    let at = |u: f32, w: f32| {
        // Down over the eave, then up the course: `w` from 0 to 1.
        let u = if flip { 1. - u } else { u };
        let id = (u * m as f32).round() as i32 + row as i32 * 211;
        let rag = 0.055 * (r(id, 11) - 0.5);
        let lump = 0.020 * (r(id, 12) - 0.5) + 0.010 * (u * 40. + row as f32).sin();
        if w < 0.34 {
            let t = w / 0.34;
            let p = s.at(ease(a, b, u), v - 0.02 + rag + 0.05 * (1. - t));
            p + s.nor * ease(if row == 0 { -0.02 } else { 0.10 }, thick + lump, t)
        } else {
            let t = (w - 0.34) / 0.66;
            let p = s.at(
                ease(ease(a, b, u), ease(c, d, u), t),
                ease(v - 0.02 + rag, top, t),
            );
            p + s.nor * ease(thick + lump, 0.135, t)
        }
    };
    let tone = 0.88 + 0.16 * r(row as i32, 13);
    k.sheet([m, 3], Vec2::new(b - a, step * 1.6), at, Thatch, |_, w| {
        base * tone * if w < 0.1 { 0.50 } else { ease(1.05, 0.86, w) }
    });
}

/// Flat pans, and half pipes over the joints between them.
fn roman_row(
    k: &mut Kit,
    s: &Slope,
    row: usize,
    step: f32,
    base: Vec3,
    r: &impl Fn(i32, i32) -> f32,
) {
    let v = row as f32 * step;
    let wide = 0.36;
    let (v0, v1) = (v - 0.03, (v + step + 0.05).min(s.high));
    let ([a, b], [c, d]) = (s.span(v), s.span(v1));
    let p = |u: f32, v: f32, h: f32| s.at(u, v) + s.nor * h;
    // Joints lie at the same places in every row, so the pipes run through.
    let first = (a / wide).ceil() as i32;
    let last = (b / wide).floor() as i32;
    let flip = s.along.cross(s.up).dot(s.nor) < 0.;
    for i in first - 1..=last {
        let id = row as i32 * 97 + i;
        let (u0, u1) = (i as f32 * wide, (i + 1) as f32 * wide);
        let (l0, l1) = (u0.max(a), u1.min(b));
        let (h0, h1) = (u0.max(c), u1.min(d));
        if l1 - l0 < 0.02 {
            continue;
        }
        let q = [
            p(l0, v0, 0.045),
            p(l1, v0, 0.045),
            p(h1.max(h0), v1, 0.012),
            p(h0.min(h1.max(h0)), v1, 0.012),
        ];
        let tint = base * (0.72 + 0.40 * r(id, 21));
        let off = Vec2::new(r(id, 22), r(id, 23)) * 2.;
        let uv = |p: Vec3| {
            let d = p - s.o;
            off + Vec2::new(d.dot(s.along), d.dot(s.up))
        };
        let q2 = turned_out(q, s.nor);
        k.quad(q2, q2.map(uv), Clay, tint);
        let e = turned_out(
            [q[0] - s.nor * 0.03, q[1] - s.nor * 0.03, q[1], q[0]],
            -s.up,
        );
        k.quad(e, e.map(uv), Clay, tint * 0.7);
    }
    for i in first..=last {
        let u = i as f32 * wide;
        if u < s.span(v1)[0] - 0.05 || u > s.span(v1)[1] + 0.05 {
            continue;
        }
        let id = row as i32 * 89 + i;
        let tint = base * (0.76 + 0.42 * r(id, 24));
        let slip = 0.02 * (r(id, 25) - 0.5);
        k.sheet(
            [5, 1],
            Vec2::new(0.22, step),
            |x, y| {
                let x = if flip { 1. - x } else { x };
                let t = std::f32::consts::PI * (1. - x);
                let rad = ease(0.088, 0.070, y);
                p(
                    u + t.cos() * rad + slip * (1. - y),
                    ease(v0 - 0.01, v1, y),
                    ease(0.045, 0.018, y) + t.sin() * rad,
                )
            },
            Clay,
            |_, y| tint * ease(1., 0.82, y),
        );
        if row == 0 {
            // Each pipe is closed at the eave by a small painted leaf.
            let c = p(u, v0 - 0.012, 0.055);
            k.stone(
                c,
                Vec3::new(0.095, 0.10, 0.095) * 0.98,
                id as u64,
                Clay,
                base * 1.12,
            );
        }
    }
}

fn ridge(k: &mut Kit, site: &Site, w: &Wing) {
    let f: &Frame = &site.f;
    let kind = cover_of(site);
    let [a, b] = f.ridge(w);
    let long = a.distance(b);
    let cap = |k: &mut Kit, a: Vec3, b: Vec3, salt: i32| {
        let long = a.distance(b);
        let d = (b - a).normalize_or(Vec3::X);
        let side = Vec3::Y.cross(d).normalize_or(Vec3::X);
        let up = d.cross(side);
        match kind {
            Cover::Straw => {
                // A thick roll bent over the ridge, held by crossed rods.
                let m = ((long / 0.3).ceil() as usize).max(1);
                let m = if k.fine { m } else { 1 };
                let spread = f.pitch.cos();
                let drop = f.pitch.sin();
                let at = |u: f32, v: f32| {
                    let x = v * 2. - 1.;
                    let far = 0.52 + 0.05 * (u * long * 7.).sin();
                    let out = side * x * far * spread;
                    let bend = (x * x + 0.03).sqrt();
                    a + d * (long * u) + out + up * (0.30 - far * drop * bend + 0.09 * (1. - x * x))
                };
                k.sheet([m, 8], Vec2::new(long, 1.2), at, Thatch, |_, v| {
                    let x = (v * 2. - 1.).abs();
                    hue(f.style.roof_color, 0.35) * if x > 0.98 { 0.55 } else { 0.92 }
                });
                if k.fine {
                    let n = (long / 0.42).round().max(1.) as usize;
                    for s in [0.14, 0.86] {
                        for i in 0..n {
                            let (u0, u1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                            let e = up * 0.012;
                            for (p, q) in [((u0, 0.09), (u1, -0.09)), ((u0, -0.09), (u1, 0.09))] {
                                k.rod(
                                    at(p.0, s + p.1) + e,
                                    at(q.0, s + q.1) + e,
                                    [0.011; 2],
                                    4,
                                    Pole,
                                    Vec3::ONE,
                                );
                            }
                        }
                        for x in [-0.09, 0.09] {
                            let line: Vec<_> = (0..=n)
                                .map(|i| (at(i as f32 / n as f32, s + x) + up * 0.014, 0.012))
                                .collect();
                            k.tube(&line, 4, Pole, Vec3::splat(0.9));
                        }
                    }
                }
            }
            _ => {
                let step = 0.34;
                let n = ((long / step).ceil() as usize).max(1);
                let r = if kind == Cover::Roman { 0.125 } else { 0.105 };
                let (s, tint) = match kind {
                    Cover::Shingles => (Timber, Vec3::splat(0.75)),
                    Cover::Slates => (Metal, Vec3::splat(0.55)),
                    _ => (Clay, hue(f.style.roof_color, 0.2) * 0.95),
                };
                for i in 0..n {
                    let (u0, u1) = (i as f32 / n as f32, (i as f32 + 1.12) / n as f32);
                    let tone = 0.76 + 0.4 * site.roll(salt * 41 + i as i32, 830);
                    k.sheet(
                        [6, 1],
                        Vec2::new(r * 3., step),
                        |x, y| {
                            let t = std::f32::consts::PI * (x * 1.2 - 0.1);
                            let rad = ease(r * 1.10, r * 0.92, y);
                            a + d * (long * ease(u0, u1.min(1.), y))
                                + side * (t.cos() * rad)
                                + up * (t.sin() * rad + 0.012)
                        },
                        s,
                        |_, y| tint * tone * ease(1., 0.8, y),
                    );
                }
            }
        }
    };
    if long > 0.05 {
        cap(k, a, b, 1);
    }
    for (e, top) in [(0, a), (1, b)] {
        if !w.hip[e] {
            continue;
        }
        for side in [0., 1.] {
            let corner = w.o + w.a * (w.long * e as f32) + w.b * (w.wide * side);
            let out =
                (corner - top).with_y(0.).normalize_or_zero() * f.over * std::f32::consts::SQRT_2
                    - Vec3::Y * (f.over * f.pitch.tan());
            let from = corner + out;
            cap(k, from, top, 2 + e as i32);
        }
    }
}
