//! Walls with everything that is in them: frames with pegs and braces,
//! panels, plinths and mouldings, doors with their irons, windows with their
//! shutters. Each age builds in its own way on the same drawing.
use super::{
    frame::{Bay, Make, Post, treads},
    kit::{Kit, ease},
    mesh::{Site, hue, order},
    surface::Surface::{self, *},
};
use bevy::prelude::*;
use chronicles_build::{RoomKind, WallAxis, WallKind};

/// A hole in a bay: from, to, sill and head.
type Hole = [f32; 4];

pub(super) fn hole(make: Make, kind: WallKind) -> Option<Hole> {
    match (kind, make) {
        (WallKind::Solid, _) => None,
        (WallKind::Doorway, _) => Some([0.09, 0.91, 0., 2.06]),
        (WallKind::Arch, _) => Some([0.07, 0.93, 0., 2.16]),
        (_, Make::Classic) => Some([0.22, 0.78, 1.02, 2.02]),
        (_, Make::Daub) => Some([0.24, 0.76, 1.00, 1.62]),
        (_, Make::Modern) => Some([0.06, 0.94, 0.55, 2.20]),
        _ => Some([0.16, 0.84, 0.96, 1.94]),
    }
}

/// One face of a bay with its hole left out. `side` is 1 outside, -1 inside.
#[allow(clippy::too_many_arguments)]
fn face(
    k: &mut Kit,
    b: &Bay,
    side: f32,
    off: f32,
    h: [f32; 2],
    hole: Option<Hole>,
    s: Surface,
    tint: Vec3,
    past: f32,
) {
    let o = b.o + b.out * (side * off);
    let n = b.out * side;
    let w = [
        if b.ends[0] { -past } else { 0. },
        1. + if b.ends[1] { past } else { 0. },
    ];
    let mut put = |u: [f32; 2], v: [f32; 2]| {
        let v = [v[0].max(h[0]), v[1].min(h[1])];
        k.patch(o, b.u, Vec3::Y, u, v, n, s, tint);
    };
    match hole {
        None => put(w, h),
        Some([a, c, low, high]) => {
            put([w[0], a], h);
            put([c, w[1]], h);
            put([a, c], [h[0], low]);
            put([a, c], [high, h[1]]);
        }
    }
}

/// The thickness of the wall, seen inside its hole.
fn reveal(k: &mut Kit, b: &Bay, half: f32, [a, c, low, high]: Hole, s: Surface, tint: Vec3) {
    let o = b.o - b.out * half;
    let deep = [0., 2. * half];
    k.patch(o + b.u * a, b.out, Vec3::Y, deep, [low, high], b.u, s, tint);
    k.patch(
        o + b.u * c,
        b.out,
        Vec3::Y,
        deep,
        [low, high],
        -b.u,
        s,
        tint,
    );
    let o2 = o + Vec3::Y * high;
    k.patch(o2, b.u, b.out, [a, c], deep, Vec3::NEG_Y, s, tint);
    if low > 0.01 {
        let o3 = o + Vec3::Y * low;
        k.patch(o3, b.u, b.out, [a, c], deep, Vec3::Y, s, tint);
    }
}

/// The end of a wall that just stops, and its top.
fn cap(k: &mut Kit, b: &Bay, half: f32, top: f32, s: Surface, tint: Vec3) {
    let o = b.o - b.out * half;
    for (e, u, n) in [(0, 0., -b.u), (1, 1., b.u)] {
        if b.ends[e] && !b.corner[e] {
            k.patch(
                o + b.u * u,
                b.out,
                Vec3::Y,
                [0., 2. * half],
                [0., top],
                n,
                s,
                tint,
            );
        }
    }
    let o = o + Vec3::Y * top;
    k.patch(o, b.u, b.out, [0., 1.], [0., 2. * half], Vec3::Y, s, tint);
}

/// The faces of the outer walls with dark windows and doors in them.
pub(super) fn plain(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    let (s, tint) = match f.make {
        Make::Framed if f.style.log_courses => (Timber, hue(f.style.wall_color, 0.3) * 0.9),
        Make::Framed if f.church => (Ashlar, Vec3::ONE),
        Make::Framed => (Plaster, hue(f.style.wall_color, 0.55) * 0.96),
        Make::Daub => (Daub, hue(f.style.wall_color, 0.4)),
        Make::Brick => (Brick, hue(f.style.wall_accent, 0.15)),
        _ => (Plaster, hue(f.style.wall_color, 0.45)),
    };
    let framed = f.make == Make::Framed && !f.church;
    for (i, b) in f.bays.iter().enumerate().filter(|(_, b)| b.outer) {
        let gap = hole(f.make, b.kind);
        face(k, b, 1., f.half, [0., h], gap, s, tint, f.half);
        let o = b.o + b.out * f.half;
        if let Some([u0, u1, low, high]) = gap {
            let dark = Vec3::splat(0.10);
            k.patch(
                o - b.out * 0.08,
                b.u,
                Vec3::Y,
                [u0, u1],
                [low, high],
                b.out,
                Timber,
                dark,
            );
        }
        if framed {
            let wood = site.wood(i as i32 + 20);
            let o = b.o + b.out * (f.half - 0.02);
            k.beam(o, o + Vec3::Y * h, 0.15, 0.10, b.u, Timber, wood);
            for y in [0.08, 1.2, h - 0.09] {
                if y != 1.2 || gap.is_none() {
                    k.beam(
                        o + Vec3::Y * y,
                        o + b.u + Vec3::Y * y,
                        0.10,
                        0.15,
                        Vec3::Y,
                        Timber,
                        wood,
                    );
                }
            }
        }
    }
    if f.make == Make::Classic {
        for p in f.posts.iter().filter(|p| p.porch) {
            k.rod(
                p.at,
                p.at + Vec3::Y * h,
                [0.18, 0.15],
                8,
                Marble,
                Vec3::splat(0.98),
            );
        }
    } else {
        for p in f.posts.iter().filter(|p| p.porch) {
            k.beam(
                p.at,
                p.at + Vec3::Y * h,
                0.15,
                0.15,
                Vec3::X,
                Timber,
                site.wood(60),
            );
        }
    }
    for (a, b) in eaves_of_porch(site) {
        let up = Vec3::Y * (h - 0.12);
        k.beam(
            a + up,
            b + up,
            0.24,
            0.24,
            Vec3::Y,
            if f.make == Make::Classic {
                Plaster
            } else {
                Timber
            },
            tint,
        );
    }
}

/// Walls of dressed stone with buttresses, whitewashed inside.
fn dressed(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    let n = f.bays.len();
    let grey = Vec3::splat(0.92);
    for (i, b) in f.bays.iter().enumerate() {
        let gap = hole(f.make, b.kind);
        k.due(order(0.24, 0.58, i, n));
        k.sky = if b.outer { 1. } else { 0.5 };
        face(k, b, 1., f.half, [0., h], gap, Ashlar, Vec3::ONE, f.half);
        k.sky = 0.5;
        let white = Vec3::new(1.04, 1.0, 0.93);
        face(k, b, -1., f.half, [0., h], gap, Plaster, white, -f.half);
        band(k, b, -1., f.half, [0., 0.5], 0.02, Ashlar, grey);
        cap(k, b, f.half, h, Ashlar, Vec3::ONE);
        k.sky = 1.;
        if let Some(g) = gap {
            reveal(k, b, f.half, g, Ashlar, grey);
            // Stones round the hole, on both sides of the wall.
            for side in [1., -1.] {
                let at = |u: f32, y: f32| b.o + b.u * u + b.out * (side * f.half) + Vec3::Y * y;
                let up = b.out;
                for u in [g[0] - 0.05, g[1] + 0.05] {
                    k.beam(
                        at(u, g[2]),
                        at(u, g[3]),
                        0.10,
                        0.09,
                        up,
                        Ashlar,
                        grey * 1.06,
                    );
                }
                let top = [at(g[0] - 0.12, g[3] + 0.07), at(g[1] + 0.12, g[3] + 0.07)];
                k.beam(top[0], top[1], 0.12, 0.15, up, Ashlar, grey * 1.06);
            }
        }
        if !b.outer {
            continue;
        }
        band(k, b, 1., f.half, [0., 0.42], 0.09, Ashlar, grey);
        band(k, b, 1., f.half, [h - 0.16, h], 0.07, Ashlar, grey * 1.05);
        // A buttress every third metre, beside no door. It goes on above.
        let along = b.o.dot(b.u.abs()).round() as i32;
        let door = f.bays.iter().any(|d| {
            d.kind.is_passable() && (d.o.distance(b.o) < 0.1 || (d.o + d.u).distance(b.o) < 0.1)
        });
        if along.rem_euclid(3) != 1 || door || (b.ends[0] && b.corner[0]) {
            continue;
        }
        let (s, o) = (b.u * 0.17, b.o + b.out * f.half);
        let steps = if k.up.0 > 0. {
            [(-0.3, h * 0.25, 0.34), (h * 0.25, h * 0.78, 0.22)]
        } else {
            [(-0.4, h * 0.5, 0.50), (h * 0.5, h + 0.1, 0.34)]
        };
        for (i, (y0, y1, out)) in steps.into_iter().enumerate() {
            let (p, q) = (o - s + Vec3::Y * y0, o + s + b.out * out + Vec3::Y * y1);
            k.block(p.min(q), p.max(q), Ashlar, Vec3::ONE);
            if i == 0 || k.up.0 > 0. {
                let (p, q) = (
                    o - s * 1.2 + Vec3::Y * y1,
                    o + s * 1.2 + b.out * (out + 0.04) + Vec3::Y * (y1 + 0.07),
                );
                k.block(p.min(q), p.max(q), Ashlar, grey);
            }
        }
    }
}

pub(super) fn raise(k: &mut Kit, site: &Site) {
    let logs = site.f.style.log_courses && site.f.make != Make::Classic;
    if logs {
        log_walls(k, site);
    } else {
        match site.f.make {
            Make::Framed if site.f.church => dressed(k, site),
            Make::Framed => framed(k, site),
            Make::Daub => daub(k, site),
            Make::Classic => classic(k, site),
            _ => brick(k, site),
        }
    }
    if site.f.make != Make::Classic && !site.bp.upper_view() {
        porch(k, site);
    }
    let n = site.f.bays.len();
    for (i, b) in site.f.bays.iter().enumerate() {
        k.due(order(0.62, 0.68, i, n));
        opening(k, site, b, i as i32);
    }
    super::sacred::glass(k, site);
}

/// The beams over a porch, from post to post, and a rail between them.
fn porch(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    for (i, p) in f.posts.iter().filter(|p| p.porch).enumerate() {
        k.due(0.24 + 0.01 * (i % 6) as f32);
        let tint = site.wood(i as i32 + 60);
        let foot = p.at - Vec3::Y * 0.03;
        k.stone(
            foot,
            Vec3::new(0.17, 0.10, 0.17),
            i as u64 + 5,
            Stone,
            Vec3::splat(0.95),
        );
        k.beam(
            p.at + Vec3::Y * 0.04,
            p.at + Vec3::Y * h,
            0.15,
            0.15,
            Vec3::X,
            Timber,
            tint,
        );
        // Knees under the beam.
        for (d, dx, dz) in [
            (Vec3::X, 1, 0),
            (Vec3::NEG_X, -1, 0),
            (Vec3::Z, 0, 1),
            (Vec3::NEG_Z, 0, -1),
        ] {
            let (x, z) = (p.at.x as i32, p.at.z as i32);
            let on = |a: i32, c: i32| site.cell(a, c) == Some(RoomKind::Porch);
            let along = if dx != 0 {
                let i = x + dx.min(0);
                on(i, z) != on(i, z - 1)
            } else {
                let j = z + dz.min(0);
                on(x, j) != on(x - 1, j)
            };
            if along {
                bent(
                    k,
                    [
                        p.at + Vec3::Y * (h - 0.62),
                        p.at + d * 0.55 + Vec3::Y * (h - 0.10),
                    ],
                    d * -0.06 + Vec3::Y * 0.09,
                    [0.08, 0.10],
                    tint,
                );
            }
        }
    }
    for (a, b) in eaves_of_porch(site) {
        k.due(0.34);
        let up = Vec3::Y * (h - 0.09);
        k.beam(a + up, b + up, 0.16, 0.18, Vec3::Y, Timber, site.wood(71));
    }
}

/// The open edges of a porch, as long as they run.
pub(super) fn eaves_of_porch(site: &Site) -> Vec<(Vec3, Vec3)> {
    if site.bp.upper_view() {
        return Vec::new();
    }
    let mut out: Vec<(Vec3, Vec3)> = Vec::new();
    let mut put = |a: Vec3, u: Vec3| match out
        .iter_mut()
        .find(|(p, q)| q.distance(a) < 1e-3 && (*q - *p).normalize().dot(u) > 0.9)
    {
        Some(s) => s.1 = a + u,
        None => out.push((a, a + u)),
    };
    for by_x in [true, false] {
        let mut cells: Vec<(i32, i32)> = site
            .f
            .cells
            .iter()
            .filter(|(_, r)| **r == RoomKind::Porch)
            .map(|(c, _)| (i32::from(c.0), i32::from(c.1)))
            .collect();
        cells.sort_by_key(|&(x, z)| if by_x { (z, x) } else { (x, z) });
        for (x, z) in cells {
            let o = Vec3::new(x as f32, site.f.floor, z as f32);
            for far in [0, 1] {
                let beside = if by_x {
                    (x, z + far * 2 - 1)
                } else {
                    (x + far * 2 - 1, z)
                };
                if site.cell(beside.0, beside.1).is_some() {
                    continue;
                }
                let (u, v) = if by_x {
                    (Vec3::X, Vec3::Z)
                } else {
                    (Vec3::Z, Vec3::X)
                };
                put(o + v * far as f32, u);
            }
        }
    }
    out
}

/// A brace that grew bent.
fn bent(k: &mut Kit, [a, b]: [Vec3; 2], bow: Vec3, [w, h]: [f32; 2], tint: Vec3) {
    let m = if k.fine { 4 } else { 1 };
    let at = |i: usize| {
        let t = i as f32 / m as f32;
        a.lerp(b, t) + bow * (4. * t * (1. - t))
    };
    let side = (b - a).cross(bow).normalize_or(Vec3::X);
    for i in 0..m {
        let (p, q) = (at(i), at(i + 1));
        let d = (q - p).normalize() * 0.006;
        k.beam(p - d, q + d, h, w, side, Timber, tint);
    }
}

fn peg(k: &mut Kit, at: Vec3, out: Vec3, tint: Vec3) {
    if k.fine {
        k.rod(at, at + out * 0.022, [0.014, 0.011], 6, Timber, tint * 1.35);
    }
}

fn framed(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    let deep = 2. * f.half + 0.03;
    let lime = hue(f.style.wall_color, 0.55) * 0.96;
    // Sills on the plinth, then posts, then plates.
    let sills = site.runs(|b| !b.kind.is_passable());
    let n = sills.len();
    for (i, (a, b, bay, ends)) in sills.iter().enumerate() {
        k.due(order(0.18, 0.22, i, n));
        let past = [0, 1].map(|e| if ends[e] && bay.outer { f.half } else { 0. });
        let up = Vec3::Y * 0.08;
        let (a, b) = (*a - bay.u * past[0] + up, *b + bay.u * past[1] + up);
        k.beam(
            a,
            b,
            deep + 0.03,
            0.16,
            Vec3::Y,
            Timber,
            site.wood(i as i32),
        );
    }
    let walls: Vec<&Post> = f.posts.iter().filter(|p| !p.porch).collect();
    let n = walls.len();
    for (i, p) in walls.iter().enumerate() {
        k.due(order(0.22, 0.36, i, n));
        let w = if p.corner { 0.24 } else { 0.155 };
        let tint = site.wood(i as i32 + 20);
        let deep = if p.corner { w } else { deep };
        // A post between two bays keeps the way of its wall.
        let along_x = f
            .bays
            .iter()
            .any(|b| b.u.x > 0.5 && (b.o.distance(p.at) < 0.1 || (b.o + b.u).distance(p.at) < 0.1));
        let up = if along_x { Vec3::Z } else { Vec3::X };
        let jowl = if p.corner { 0.05 } else { 0.02 };
        k.beam(p.at, p.at + Vec3::Y * (h - 0.42), w, deep, up, Timber, tint);
        // It is thicker at the head, where three beams meet.
        k.beam(
            p.at + Vec3::Y * (h - 0.44),
            p.at + Vec3::Y * (h - 0.02),
            w + jowl,
            deep + 0.012,
            up,
            Timber,
            tint * 0.97,
        );
    }
    let plates = site.runs(|_| true);
    let n = plates.len();
    for (i, (a, b, bay, ends)) in plates.iter().enumerate() {
        k.due(order(0.36, 0.42, i, n));
        let past = [0, 1].map(|e| {
            if ends[e] && bay.outer {
                f.half + 0.06
            } else {
                0.
            }
        });
        let up = Vec3::Y * (h - 0.09);
        let (a, b) = (*a - bay.u * past[0] + up, *b + bay.u * past[1] + up);
        k.beam(
            a,
            b,
            deep + 0.035,
            0.18,
            Vec3::Y,
            Timber,
            site.wood(i as i32 + 40),
        );
    }
    let n = f.bays.len();
    for (i, b) in f.bays.iter().enumerate() {
        let i32_ = i as i32;
        let gap = hole(f.make, b.kind);
        k.due(order(0.38, 0.46, i, n));
        let oak = |j: i32| site.wood(i32_ * 7 + j + 100);
        let mut piece = |u: [f32; 2], v: [f32; 2], w: f32, j: i32| {
            let p = |u: f32, v: f32| b.o + b.u * u + Vec3::Y * v;
            let (from, to) = (p(u[0], v[0]), p(u[1], v[1]));
            let upright = u[0] == u[1];
            let up = if upright { b.u } else { Vec3::Y };
            let (wide, high) = (deep, w);
            k.beam(from, to, wide, high, up, Timber, oak(j));
            for q in [from, to] {
                let side = if upright { b.u } else { Vec3::Y } * w * 0.22;
                let inset = (to - from).normalize() * if q == from { -0.035 } else { 0.035 };
                for s in [-1., 1.] {
                    peg(k, q + inset + side * s + b.out * deep * 0.5, b.out, oak(j));
                }
            }
        };
        match gap {
            None if b.outer && (b.corner[0] || b.corner[1]) => {
                piece([0.08, 0.92], [1.20, 1.20], 0.12, 1);
            }
            None => {
                piece([0.5, 0.5], [0.16, h - 0.18], 0.11, 0);
                piece([0.08, 0.445], [1.20, 1.20], 0.10, 1);
                piece([0.555, 0.92], [1.20, 1.20], 0.10, 2);
            }
            Some([_, _, low, high]) => {
                if low > 0. {
                    piece([0.08, 0.92], [low - 0.06, low - 0.06], 0.12, 1);
                }
                piece([0.08, 0.92], [high + 0.06, high + 0.06], 0.12, 2);
            }
        }
        if gap.is_none() && b.outer {
            for e in 0..2 {
                if !b.corner[e] || (e == 1 && b.corner[0]) {
                    continue;
                }
                let u = |t: f32| if e == 0 { t } else { 1. - t };
                let p = |a: f32, v: f32| b.o + b.u * u(a) + Vec3::Y * v;
                let bow = b.u * (u(0.) - u(1.)) * 0.07 - Vec3::Y * 0.05;
                bent(
                    k,
                    [p(0.10, 1.12), p(0.86, 0.18)],
                    bow,
                    [deep - 0.02, 0.14],
                    oak(4),
                );
                bent(
                    k,
                    [p(0.10, 1.30), p(0.80, h - 0.20)],
                    b.u * (u(0.) - u(1.)) * 0.07 + Vec3::Y * 0.05,
                    [deep - 0.02, 0.14],
                    oak(5),
                );
            }
        }
        // Panels a finger behind the wood.
        k.due(order(0.46, 0.62, i, n));
        let off = f.half - 0.012;
        k.sky = if b.outer { 1. } else { 0.5 };
        face(k, b, 1., off, [0.1, h - 0.1], gap, Plaster, lime, 0.);
        k.sky = 0.5;
        let cellar = |r: Option<RoomKind>| matches!(r, Some(RoomKind::Storage));
        let (s, tint) = if cellar(b.rooms[1]) {
            (Daub, Vec3::ONE)
        } else {
            (Plaster, Vec3::splat(0.98))
        };
        face(k, b, -1., off, [0.1, h - 0.1], gap, s, tint, 0.);
        if let Some(g) = gap {
            reveal(k, b, off, g, Timber, oak(6));
        }
        k.sky = 1.;
    }
}

fn daub(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    let clay = hue(f.style.wall_color, 0.4);
    let walls: Vec<&Post> = f.posts.iter().filter(|p| !p.porch).collect();
    let n = walls.len();
    for (i, p) in walls.iter().enumerate() {
        k.due(order(0.18, 0.34, i, n));
        let r = if p.corner { 0.105 } else { 0.075 };
        let lean = Vec3::new(
            site.roll(i as i32, 1) - 0.5,
            0.,
            site.roll(i as i32, 2) - 0.5,
        ) * 0.04;
        let line = [
            (p.at - Vec3::Y * 0.2, r * 1.1),
            (p.at + Vec3::Y * h * 0.5 + lean, r),
            (p.at + Vec3::Y * (h + 0.02), r * 0.9),
        ];
        k.tube(&line, 8, Pole, site.wood(i as i32));
    }
    let plates = site.runs(|_| true);
    let n = plates.len();
    for (i, (a, b, bay, ends)) in plates.iter().enumerate() {
        k.due(order(0.34, 0.42, i, n));
        let past = [0, 1].map(|e| if ends[e] && bay.outer { 0.20 } else { 0. });
        let up = Vec3::Y * (h - 0.05);
        let (a, b) = (*a - bay.u * past[0] + up, *b + bay.u * past[1] + up);
        k.rod(a, b, [0.082, 0.070], 8, Pole, site.wood(i as i32 + 40));
    }
    let n = f.bays.len();
    for (i, b) in f.bays.iter().enumerate() {
        let gap = hole(f.make, b.kind);
        // First the woven rods, then the clay on both sides of them.
        k.due(order(0.42, 0.52, i, n));
        face(k, b, 1., 0.012, [0., h - 0.1], gap, Wattle, Vec3::ONE, 0.);
        k.due(order(0.50, 0.62, i, n));
        let off = f.half - 0.035;
        for side in [1., -1.] {
            k.sky = if b.outer && side > 0. { 1. } else { 0.5 };
            // In the last course by the ground the rain has bared the rods.
            let bare = side > 0. && b.outer && gap.is_none() && site.roll(i as i32, 77) > 0.80;
            let low = if bare {
                0.55 + 0.4 * site.roll(i as i32, 78)
            } else {
                0.
            };
            let o = b.o + b.out * side * off;
            let m = if k.fine { 6 } else { 1 };
            let whole = gap.is_none();
            if whole {
                let (a0, a1) = (
                    if b.ends[0] { -off } else { 0. },
                    1. + if b.ends[1] { off } else { 0. },
                );
                let flip = b.u.cross(Vec3::Y).dot(b.out) * side < 0.;
                k.sheet(
                    [m, m],
                    Vec2::new(a1 - a0, h - low),
                    |u, v| {
                        let u = if flip { 1. - u } else { u };
                        let p = o + b.u * ease(a0, a1, u) + Vec3::Y * ease(low, h - 0.06, v);
                        let w = (p.x + p.z) * 5.1 + side;
                        let lump = 0.013 * (w.sin() + (p.y * 4.3 + w * 0.6).sin());
                        p + b.out * side * lump
                    },
                    Daub,
                    |_, v| clay * (0.84 + 0.16 * (v * 3.).min(1.)),
                );
            } else {
                face(k, b, side, off, [low, h - 0.06], gap, Daub, clay, off);
            }
        }
        if let Some(g) = gap {
            reveal(k, b, off, g, Daub, clay * 0.9);
            let p = |u: f32, v: f32| b.o + b.u * u + Vec3::Y * v + b.out * off * 0.7;
            for (a, c) in [
                ((g[0], g[2]), (g[0], g[3] + 0.06)),
                ((g[1], g[2]), (g[1], g[3] + 0.06)),
                ((g[0] - 0.12, g[3] + 0.03), (g[1] + 0.12, g[3] + 0.03)),
            ] {
                k.rod(
                    p(a.0, a.1),
                    p(c.0, c.1),
                    [0.045, 0.04],
                    7,
                    Pole,
                    site.wood(i as i32 + 90),
                );
            }
        }
        k.sky = 0.5;
        cap(k, b, off, h - 0.06, Daub, clay * 0.8);
        k.sky = 1.;
        // Stones along the foot.
        if b.outer && !b.kind.is_passable() && k.fine {
            for j in 0..4 {
                let r = |m: i32| site.roll(i as i32 * 5 + j, 80 + m);
                let at = b.o + b.u * ((j as f32 + 0.5) / 4.) + b.out * (f.half + 0.02);
                let half = Vec3::new(0.13 + 0.03 * r(1), 0.10 + 0.06 * r(2), 0.09);
                k.stone(
                    at,
                    half,
                    (i * 5) as u64 + j as u64,
                    Stone,
                    Vec3::splat(0.8 + 0.3 * r(3)),
                );
            }
        }
    }
}

/// Round logs that cross at the corners.
fn log_walls(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    let r = 0.115;
    let rows = (h / (2. * r * 0.94)).round() as usize;
    let tall = h / rows as f32;
    for row in 0..rows {
        for by_x in [true, false] {
            // The two ways lie half a log apart.
            let y = tall * (row as f32 + if by_x { 0.5 } else { 0. }) + 0.04;
            let logs = site.runs(|b| {
                (b.u.x > 0.5) == by_x
                    && hole(f.make, b.kind).is_none_or(|g| y + r < g[2] || y - r > g[3])
            });
            for (i, (a, b, bay, ends)) in logs.iter().enumerate() {
                k.due(order(0.20, 0.62, row * 8 + i % 8, rows * 8));
                let salt = (row * 31 + i) as i32;
                // Logs stop at a window and go on past a corner.
                let whole = |p: Vec3, e: usize| {
                    let corner = f.posts.iter().any(|q| q.corner && q.at.distance(p) < 0.1);
                    if corner && ends[e] {
                        0.24 + 0.05 * site.roll(salt, e as i32)
                    } else {
                        0.
                    }
                };
                let (pa, pb) = if bay.outer {
                    (whole(*a, 0), whole(*b, 1))
                } else {
                    (0., 0.)
                };
                let up = Vec3::Y * y;
                let (p, q) = (*a - bay.u * pa + up, *b + bay.u * pb + up);
                let thick = r * (1. + 0.08 * site.roll(salt, 9));
                let line = [
                    (p, thick),
                    (p.lerp(q, 0.5) + Vec3::Y * 0.008, thick * 0.98),
                    (q, thick * 0.94),
                ];
                k.sky = if bay.outer { 0.95 } else { 0.55 };
                let tint = hue(f.style.wall_color, 0.3) * (0.72 + 0.3 * site.roll(salt, 10));
                k.tube(&line, 9, Timber, tint);
            }
        }
    }
    // Moss is stuffed between them.
    k.due(0.62);
    for b in &f.bays {
        let gap = hole(f.make, b.kind);
        for side in [1., -1.] {
            k.sky = if side > 0. && b.outer { 1. } else { 0.5 };
            face(
                k,
                b,
                side,
                0.055,
                [0., h],
                gap,
                Earth,
                Vec3::new(0.62, 0.72, 0.40),
                0.,
            );
        }
        if let Some(g) = gap {
            reveal(k, b, f.half + 0.02, g, Timber, site.wood(b.edge.x.into()));
        }
    }
    k.sky = 1.;
}

/// A band along a wall, square or stepped.
#[allow(clippy::too_many_arguments)]
fn band(k: &mut Kit, b: &Bay, side: f32, off: f32, v: [f32; 2], out: f32, s: Surface, tint: Vec3) {
    let past = |e: usize| {
        if b.ends[e] && b.corner[e] {
            if side > 0. { off + out } else { -off }
        } else {
            0.
        }
    };
    let n = b.out * side;
    let a = b.o - b.u * past(0) + n * (off - 0.01) + Vec3::Y * v[0];
    let c = b.o + b.u * (1. + past(1)) + n * (off + out) + Vec3::Y * v[1];
    k.block(a.min(c), a.max(c), s, tint);
}

fn classic(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    let half = f.half;
    let stucco = hue(f.style.wall_color, 0.45);
    let stone = hue(f.style.foundation_color, 0.25) * 1.04;
    let white = Vec3::new(1.0, 0.97, 0.90);
    let posts: Vec<&Post> = f.posts.iter().collect();
    let np = posts.len();
    for (i, p) in posts.iter().enumerate() {
        k.due(order(0.18, 0.40, i, np));
        if p.porch {
            column(k, p.at, h - 0.34, white);
        }
    }
    // The beam over the columns, in two steps with a moulding.
    for (a, b) in eaves_of_porch(site) {
        k.due(0.41);
        let d = (b - a).normalize();
        let (a, b) = (a - d * 0.17, b + d * 0.17);
        for (low, high, w) in [(0.34, 0.22, 0.30), (0.22, 0.09, 0.34), (0.09, 0.03, 0.44)] {
            let y = h - (low + high) * 0.5;
            k.beam(
                a + Vec3::Y * y,
                b + Vec3::Y * y,
                w,
                low - high,
                Vec3::Y,
                Marble,
                white,
            );
        }
    }
    let n = f.bays.len();
    for (i, b) in f.bays.iter().enumerate() {
        let gap = hole(f.make, b.kind);
        let door = b.kind.is_passable();
        if b.outer {
            // Squared blocks below, plaster above.
            k.due(order(0.42, 0.50, i, n));
            face(
                k,
                b,
                1.,
                half + 0.02,
                [-0.05, 0.86],
                gap,
                Ashlar,
                stone,
                half + 0.02,
            );
            if !door {
                band(k, b, 1., half, [0.86, 0.94], 0.045, Marble, white * 0.95);
            }
            k.due(order(0.50, 0.58, i, n));
            face(k, b, 1., half, [0.86, h], gap, Plaster, stucco, half);
            k.due(order(0.58, 0.62, i, n));
            band(
                k,
                b,
                1.,
                half,
                [h - 0.34, h - 0.29],
                0.03,
                Marble,
                white * 0.95,
            );
            band(k, b, 1., half, [h - 0.12, h - 0.06], 0.07, Marble, white);
            band(k, b, 1., half, [h - 0.06, h], 0.13, Marble, white);
            if k.fine {
                for j in 0..8 {
                    let u = (j as f32 + 0.5) / 8.;
                    let a = b.o + b.u * (u - 0.032) + b.out * half + Vec3::Y * (h - 0.19);
                    let c = b.o + b.u * (u + 0.032) + b.out * (half + 0.055) + Vec3::Y * (h - 0.12);
                    k.block(a.min(c), a.max(c), Marble, white * 0.95);
                }
            }
            for e in 0..2 {
                if b.corner[e] {
                    pilaster(k, b, e, half, h, white);
                }
            }
        }
        // Inside: painted panels in frames over a dark foot.
        k.due(order(0.54, 0.64, i, n));
        k.sky = 0.5;
        let sides: &[f32] = if b.outer { &[-1.] } else { &[1., -1.] };
        for &side in sides {
            let room = b.rooms[usize::from(side < 0.)];
            fresco(k, site, b, side, half, h, gap, room, i as i32);
        }
        k.sky = 1.;
        if let Some(g) = gap {
            reveal(k, b, half, g, Marble, white * 0.92);
            surround(k, b, half, g, white, door);
        }
        k.sky = 0.5;
        cap(k, b, half, h, Plaster, stucco * 0.9);
        k.sky = 1.;
    }
}

fn column(k: &mut Kit, at: Vec3, h: f32, tint: Vec3) {
    let r = 0.165;
    let low = at - Vec3::new(0.24, 0.02, 0.24);
    k.block(low, at + Vec3::new(0.24, 0.07, 0.24), Marble, tint);
    k.turned(
        at,
        &[
            (0.235, 0.07),
            (0.245, 0.10),
            (0.235, 0.135),
            (0.195, 0.15),
            (0.19, 0.175),
            (0.215, 0.19),
            (0.21, 0.225),
            (r + 0.02, 0.24),
        ],
        20,
        0.,
        Marble,
        tint,
    );
    // The shaft swells a little on its way up.
    let shaft: Vec<_> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.;
            let swell = 0.012 * (t * std::f32::consts::PI).sin();
            (r * (1. - 0.17 * t * t) + swell, ease(0.24, h - 0.20, t))
        })
        .collect();
    k.turned(at, &shaft, 40, 0.075, Marble, tint);
    k.turned(
        at,
        &[
            (r * 0.84, h - 0.20),
            (r * 0.95, h - 0.185),
            (r * 0.86, h - 0.165),
            (r * 0.88, h - 0.13),
            (r * 1.35, h - 0.075),
            (r * 1.40, h - 0.06),
        ],
        20,
        0.,
        Marble,
        tint,
    );
    k.block(
        at + Vec3::new(-0.235, h - 0.06, -0.235),
        at + Vec3::new(0.235, h, 0.235),
        Marble,
        tint,
    );
}

fn pilaster(k: &mut Kit, b: &Bay, e: usize, half: f32, h: f32, tint: Vec3) {
    let (at, d) = if e == 0 {
        (b.o, b.u)
    } else {
        (b.o + b.u, -b.u)
    };
    let mut part = |w: f32, out: f32, v: [f32; 2]| {
        // Only the corners that stand out get their wood round the edge.
        let a = at - d * (half + out) + Vec3::Y * v[0];
        let c = at + d * (w - half) + b.out * (half + out) + Vec3::Y * v[1];
        k.block(a.min(c), a.max(c), Marble, tint);
    };
    part(0.30, 0.050, [0.94, 1.02]);
    part(0.26, 0.030, [1.02, h - 0.46]);
    part(0.28, 0.045, [h - 0.46, h - 0.42]);
    part(0.32, 0.065, [h - 0.42, h - 0.34]);
}

#[allow(clippy::too_many_arguments)]
fn fresco(
    k: &mut Kit,
    site: &Site,
    b: &Bay,
    side: f32,
    half: f32,
    h: f32,
    gap: Option<Hole>,
    room: Option<RoomKind>,
    i: i32,
) {
    let plain = matches!(room, Some(RoomKind::Kitchen | RoomKind::Storage));
    let white = Vec3::splat(1.0);
    face(k, b, side, half, [0., h], gap, Plaster, white, -half);
    if plain {
        let foot = Vec3::new(0.62, 0.30, 0.22);
        face(
            k,
            b,
            side,
            half + 0.003,
            [0., 0.9],
            gap,
            Plaster,
            foot,
            -half,
        );
        return;
    }
    let red = Vec3::new(0.60, 0.13, 0.085);
    let ochre = Vec3::new(0.86, 0.56, 0.17);
    let black = Vec3::new(0.10, 0.085, 0.09);
    let green = Vec3::new(0.24, 0.40, 0.30);
    let field = match room {
        Some(RoomKind::Bedroom) => green,
        Some(RoomKind::Study) => ochre,
        _ if (b.edge.x + b.edge.z) % 2 == 0 => red,
        _ => ochre,
    };
    let _ = (site, i);
    // Bands that go on round the room.
    face(
        k,
        b,
        side,
        half + 0.003,
        [0., 0.62],
        gap,
        Plaster,
        black,
        -half,
    );
    face(
        k,
        b,
        side,
        half + 0.005,
        [0.62, 0.66],
        gap,
        Plaster,
        white,
        -half,
    );
    face(
        k,
        b,
        side,
        half + 0.005,
        [2.26, 2.29],
        gap,
        Plaster,
        red,
        -half,
    );
    face(
        k,
        b,
        side,
        half + 0.005,
        [2.33, 2.345],
        gap,
        Plaster,
        ochre,
        -half,
    );
    let o = b.o + b.out * side * half;
    let n = b.out * side;
    let mut put = |u: [f32; 2], v: [f32; 2], off: f32, tint: Vec3| {
        k.patch(o + n * off, b.u, Vec3::Y, u, v, n, Plaster, tint);
    };
    if gap.is_none() {
        let edge = |e: usize| if b.corner[e] { half + 0.04 } else { 0.05 };
        let (a, c) = (edge(0), 1. - edge(1));
        put([a, c], [0.70, 2.20], 0.004, field);
        // A thin line runs inside the field.
        for (u, v) in [
            ([a + 0.06, c - 0.06], [0.76, 0.772]),
            ([a + 0.06, c - 0.06], [2.128, 2.14]),
            ([a + 0.06, a + 0.072], [0.76, 2.14]),
            ([c - 0.072, c - 0.06], [0.76, 2.14]),
        ] {
            put(u, v, 0.006, white);
        }
        // A small picture hangs in every second one.
        if (b.edge.x + b.edge.z) % 2 == 0 {
            let m = (a + c) * 0.5;
            put([m - 0.17, m + 0.17], [1.36, 1.72], 0.007, black);
            put(
                [m - 0.15, m + 0.15],
                [1.38, 1.70],
                0.009,
                Vec3::new(0.42, 0.52, 0.56),
            );
            put([m - 0.15, m + 0.15], [1.38, 1.48], 0.011, green);
            put([m - 0.05, m - 0.02], [1.45, 1.63], 0.012, white * 0.9);
            put([m + 0.04, m + 0.07], [1.45, 1.60], 0.012, white * 0.9);
            put([m - 0.07, m + 0.09], [1.60, 1.625], 0.013, ochre);
        }
    }
}

/// A frame of stone round a hole, with a small roof over it.
fn surround(k: &mut Kit, b: &Bay, half: f32, [a, c, low, high]: Hole, tint: Vec3, door: bool) {
    let sides: &[f32] = &[1., -1.];
    for &side in sides {
        k.sky = if b.outer && side > 0. { 1. } else { 0.5 };
        let n = b.out * side;
        let mut bar = |u: [f32; 2], v: [f32; 2], out: f32| {
            let p = b.o + b.u * u[0] + n * (half - 0.01) + Vec3::Y * v[0];
            let q = b.o + b.u * u[1] + n * (half + out) + Vec3::Y * v[1];
            k.block(p.min(q), p.max(q), Marble, tint);
        };
        let w = 0.075;
        let foot = if door { 0. } else { low - 0.02 };
        bar([a - w, a], [foot, high + w], 0.035);
        bar([c, c + w], [foot, high + w], 0.035);
        bar([a, c], [high, high + w], 0.035);
        bar(
            [a - w - 0.03, c + w + 0.03],
            [high + w, high + w + 0.045],
            0.075,
        );
        if !door {
            bar([a - w - 0.03, c + w + 0.03], [low - 0.07, low], 0.075);
        }
    }
    k.sky = 1.;
}

fn brick(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let h = f.plate - f.floor;
    let modern = f.make == Make::Modern;
    let (s, tint) = if modern {
        (Plaster, hue(f.style.wall_color, 0.5))
    } else {
        (Brick, hue(f.style.wall_accent, 0.15))
    };
    let trim = Vec3::splat(if modern { 0.42 } else { 1.0 });
    let n = f.bays.len();
    for (i, b) in f.bays.iter().enumerate() {
        let gap = hole(f.make, b.kind);
        k.due(order(0.24, 0.58, i, n));
        k.sky = if b.outer { 1. } else { 0.5 };
        let (so, to) = if b.outer {
            (s, tint)
        } else {
            (Plaster, Vec3::ONE)
        };
        face(k, b, 1., f.half, [0., h], gap, so, to, f.half);
        k.sky = 0.5;
        face(k, b, -1., f.half, [0., h], gap, Plaster, Vec3::ONE, -f.half);
        k.due(order(0.50, 0.62, i, n));
        band(k, b, -1., f.half, [0., 0.12], 0.018, Timber, trim);
        if !b.outer {
            band(k, b, 1., f.half, [0., 0.12], 0.018, Timber, trim);
        }
        cap(k, b, f.half, h, Plaster, Vec3::ONE);
        k.sky = 1.;
        if let Some(g) = gap {
            reveal(k, b, f.half, g, Plaster, Vec3::splat(0.95));
            if b.outer && !modern {
                let bar = |u: [f32; 2], v: [f32; 2], out: f32| {
                    let p = b.o + b.u * u[0] + b.out * (f.half - 0.01) + Vec3::Y * v[0];
                    let q = b.o + b.u * u[1] + b.out * (f.half + out) + Vec3::Y * v[1];
                    (p.min(q), p.max(q))
                };
                let (lo, hi) = bar([g[0] - 0.08, g[1] + 0.08], [g[3], g[3] + 0.17], 0.02);
                k.block(lo, hi, Stone, Vec3::splat(1.25));
                if g[2] > 0. {
                    let (lo, hi) = bar([g[0] - 0.06, g[1] + 0.06], [g[2] - 0.08, g[2]], 0.06);
                    k.block(lo, hi, Stone, Vec3::splat(1.25));
                }
            }
        }
        if b.outer && !modern {
            band(
                k,
                b,
                1.,
                f.half,
                [h - 0.22, h - 0.15],
                0.03,
                Brick,
                tint * 0.9,
            );
            band(k, b, 1., f.half, [h - 0.15, h], 0.06, Brick, tint);
        }
    }
}

/// What closes a hole: leaves, shutters, bars and panes.
fn opening(k: &mut Kit, site: &Site, b: &Bay, i: i32) {
    let f = &site.f;
    let Some(g) = hole(f.make, b.kind) else {
        return;
    };
    let [a, c, low, high] = g;
    let p = |u: f32, v: f32| b.o + b.u * u + Vec3::Y * v;
    let wood = site.wood(i * 3 + 300);
    match b.kind {
        WallKind::Doorway => {
            // The leaf stands open into the house, on the side with room.
            let left = !b.corner[0] || b.corner[1];
            let tight = b.corner[0] && b.corner[1];
            let (hinge, way) = if left { (a, 1.) } else { (c, -1.) };
            let at = p(hinge, 0.015) - b.out * (f.half - 0.03);
            let open = if tight { 1.50 } else { 1.86 };
            let double = f.make == Make::Classic;
            if double {
                let w = (c - a) * 0.5 - 0.006;
                leaf(
                    k,
                    site,
                    b,
                    p(a, 0.015) - b.out * (f.half - 0.03),
                    1.,
                    1.62,
                    [w, high - 0.03],
                    wood,
                );
                leaf(
                    k,
                    site,
                    b,
                    p(c, 0.015) - b.out * (f.half - 0.03),
                    -1.,
                    1.62,
                    [w, high - 0.03],
                    wood,
                );
            } else {
                leaf(k, site, b, at, way, open, [c - a - 0.01, high - 0.03], wood);
            }
            // The step that so many feet have hollowed.
            let half = f.half + if b.outer { 0.10 } else { 0.02 };
            let (lo, hi) = (p(a, -0.02) - b.out * half, p(c, 0.022) + b.out * half);
            let (s, t) = match f.make {
                Make::Classic => (Marble, Vec3::splat(0.95)),
                Make::Framed | Make::Brick => (Stone, Vec3::splat(1.1)),
                _ => (Timber, wood),
            };
            k.block(lo.min(hi), lo.max(hi), s, t);
        }
        WallKind::Arch => {
            // Wedges round the head of the arch.
            if f.make == Make::Classic {
                for j in 0..9 {
                    let turn = |t: f32| std::f32::consts::PI * t / 9.;
                    let mid = p(0.5, high - 0.43);
                    let q = |t: f32, r: f32| {
                        let (s, c) = turn(t).sin_cos();
                        mid - b.u * c * r + Vec3::Y * s * r
                    };
                    let t = j as f32 + 0.5;
                    let key = if j == 4 { 0.05 } else { 0. };
                    k.beam(
                        q(t, 0.415),
                        q(t, 0.545 + key),
                        0.150,
                        2. * f.half + 0.05 + key,
                        b.out,
                        Marble,
                        Vec3::splat(0.92 + 0.08 * site.roll(i, j)),
                    );
                }
                for side in [1., -1.] {
                    // The corners over the arch are filled.
                    for (u0, u1) in [(a, a + 0.12), (c - 0.12, c)] {
                        let o = b.o + b.out * side * (f.half - 0.004);
                        let n = b.out * side;
                        k.patch(
                            o,
                            b.u,
                            Vec3::Y,
                            [u0, u1],
                            [high - 0.16, high],
                            n,
                            Plaster,
                            Vec3::ONE,
                        );
                    }
                }
            } else {
                for (u, d) in [(a, 1.), (c, -1.)] {
                    bent(
                        k,
                        [p(u + d * 0.02, high - 0.55), p(u + d * 0.42, high - 0.03)],
                        b.u * -0.07 * d + Vec3::Y * 0.09,
                        [2. * f.half, 0.12],
                        wood,
                    );
                }
            }
        }
        WallKind::Window => {
            let glazed = f.style.glass_windows
                || (f.make == Make::Framed
                    && matches!(b.rooms[1], Some(RoomKind::Hall | RoomKind::Study)));
            let mid = (a + c) * 0.5;
            let bar =
                |k: &mut Kit, u: [f32; 2], v: [f32; 2], w: f32, d: f32, s: Surface, t: Vec3| {
                    let up = if u[0] == u[1] { b.u } else { Vec3::Y };
                    k.beam(p(u[0], v[0]), p(u[1], v[1]), d, w, up, s, t);
                };
            if f.make != Make::Daub && f.make != Make::Classic {
                for (u, v) in [
                    ([a + 0.025, a + 0.025], [low, high]),
                    ([c - 0.025, c - 0.025], [low, high]),
                    ([a, c], [low + 0.025, low + 0.025]),
                    ([a, c], [high - 0.025, high - 0.025]),
                ] {
                    bar(k, u, v, 0.05, 0.09, Timber, wood);
                }
                if f.make != Make::Modern {
                    bar(k, [mid, mid], [low, high], 0.045, 0.085, Timber, wood);
                }
            }
            if glazed {
                k.sky = 0.9;
                let (s, t) = if f.make == Make::Framed || f.make == Make::Classic {
                    (Glass, Vec3::ONE)
                } else {
                    (Metal, Vec3::new(0.20, 0.26, 0.29))
                };
                for side in [1., -1.] {
                    let o = b.o + b.out * side * 0.008;
                    let n = b.out * side;
                    k.patch(o, b.u, Vec3::Y, [a, c], [low, high], n, s, t);
                }
                k.sky = 1.;
                if f.make == Make::Brick {
                    let m = (low + high) * 0.5;
                    bar(k, [a, c], [m, m], 0.04, 0.05, Timber, Vec3::splat(1.2));
                }
            } else {
                match f.make {
                    Make::Classic => {
                        // Bronze bars.
                        let bronze = Vec3::new(0.80, 0.56, 0.30);
                        for j in 1..4 {
                            let u = ease(a, c, j as f32 / 4.);
                            k.rod(p(u, low), p(u, high), [0.011; 2], 6, Metal, bronze);
                        }
                        for j in 1..5 {
                            let v = ease(low, high, j as f32 / 5.);
                            k.rod(p(a, v), p(c, v), [0.009; 2], 6, Metal, bronze);
                        }
                    }
                    Make::Daub => {
                        for j in 1..4 {
                            let u = ease(a, c, j as f32 / 4.);
                            k.rod(p(u, low), p(u, high), [0.017; 2], 6, Pole, wood);
                        }
                    }
                    _ => {
                        // Square bars on their edge.
                        for j in [1, 2, 4, 5] {
                            let u = ease(a, c, j as f32 / 6.);
                            let d = (b.u + b.out).normalize();
                            k.beam(p(u, low), p(u, high), 0.026, 0.026, d, Timber, wood * 0.9);
                        }
                    }
                }
            }
            if b.outer && f.make != Make::Modern && f.make != Make::Classic && !f.church {
                shutters(k, site, b, g, wood);
            }
        }
        WallKind::Solid => {}
    }
}

/// Two shutters thrown back against the wall, on iron straps.
fn shutters(k: &mut Kit, site: &Site, b: &Bay, [a, c, low, high]: Hole, wood: Vec3) {
    let f = &site.f;
    let w = (c - a) * 0.5;
    let paint = hue(f.style.trim_color, 0.55) * 0.85;
    for (hinge, way) in [(a - 0.015, -1.), (c + 0.015, 1.)] {
        let at = b.o + b.u * hinge + b.out * (f.half + 0.035) + Vec3::Y * low;
        // Nearly flat, never quite.
        let turn = 0.16 + 0.12 * site.roll((b.edge.x * 7) as i32, way as i32);
        let d = b.u * way * turn.cos() + b.out * turn.sin();
        let n = d.cross(Vec3::Y).normalize();
        let n = n * n.dot(b.out).signum();
        let tall = high - low;
        for j in 0..3 {
            let m = at + d * (w * (j as f32 + 0.5) / 3.);
            k.beam(
                m,
                m + Vec3::Y * tall,
                w / 3. - 0.004,
                0.024,
                n,
                Timber,
                paint * (0.9 + 0.16 * site.roll(j, 5)),
            );
        }
        for v in [0.14, tall - 0.14] {
            let m = at + Vec3::Y * v;
            k.beam(
                m + d * 0.01,
                m + d * (w - 0.01),
                0.075,
                0.02,
                n,
                Timber,
                wood,
            );
            if k.fine {
                let q = m + n * 0.022;
                k.beam(q, q + d * w * 0.8, 0.028, 0.006, n, Metal, Vec3::splat(0.5));
            }
        }
    }
}

/// A door leaf, hung at `at`, `open` radians from shut.
#[allow(clippy::too_many_arguments)]
fn leaf(
    k: &mut Kit,
    site: &Site,
    b: &Bay,
    at: Vec3,
    way: f32,
    open: f32,
    [w, h]: [f32; 2],
    wood: Vec3,
) {
    let make = site.f.make;
    let d = b.u * way * open.cos() - b.out * open.sin();
    let n = d.cross(Vec3::Y).normalize();
    let iron = Vec3::splat(0.48);
    let bronze = Vec3::new(0.80, 0.56, 0.30);
    let p = |s: f32, v: f32, off: f32| at + d * s + Vec3::Y * v + n * off;
    match make {
        Make::Daub => {
            // Rods woven in a frame of poles.
            for n2 in [1., -1.] {
                let o = at + n * 0.012 * n2;
                k.patch(
                    o,
                    d,
                    Vec3::Y,
                    [0.04, w - 0.04],
                    [0.06, h - 0.06],
                    n * n2,
                    Wattle,
                    Vec3::ONE,
                );
            }
            for (q, r) in [
                (p(0.03, 0., 0.), p(0.03, h, 0.)),
                (p(w - 0.03, 0.02, 0.), p(w - 0.03, h - 0.02, 0.)),
                (p(0., 0.09, 0.), p(w, 0.09, 0.)),
                (p(0., h * 0.5, 0.), p(w, h * 0.5, 0.)),
                (p(0., h - 0.09, 0.), p(w, h - 0.09, 0.)),
            ] {
                k.rod(q, r, [0.030, 0.026], 6, Pole, wood);
            }
        }
        Make::Classic | Make::Brick | Make::Modern => {
            let tint = if make == Make::Classic {
                hue(site.f.style.furniture_wood, 0.3) * 0.72
            } else {
                hue(site.f.style.trim_color, 0.5) * 0.8
            };
            k.beam(
                p(w * 0.5, 0., 0.),
                p(w * 0.5, h, 0.),
                w,
                0.036,
                n,
                Timber,
                tint,
            );
            // Raised frames round sunk panels.
            let m = if make == Make::Modern { 1 } else { 3 };
            for side in [1., -1.] {
                let off = side * 0.024;
                for (s0, s1) in [(0., 0.07), (w - 0.07, w)] {
                    let s = (s0 + s1) * 0.5;
                    k.beam(
                        p(s, 0., off),
                        p(s, h, off),
                        s1 - s0,
                        0.016,
                        n,
                        Timber,
                        tint * 1.12,
                    );
                }
                for j in 0..=m {
                    let v = ease(0.05, h - 0.05, j as f32 / m as f32);
                    k.beam(
                        p(0.07, v, off),
                        p(w - 0.07, v, off),
                        0.016,
                        0.095,
                        Vec3::Y,
                        Timber,
                        tint * 1.1,
                    );
                    if make == Make::Classic && k.fine {
                        for s in [0.035, w * 0.5, w - 0.035] {
                            let q = p(s, v, side * 0.032);
                            k.rod(q, q + n * side * 0.016, [0.017, 0.006], 7, Metal, bronze);
                        }
                    }
                }
            }
            let q = p(w - 0.06, 1.02, 0.);
            for side in [1., -1.] {
                k.rod(q, q + n * side * 0.075, [0.012; 2], 6, Metal, bronze);
                let r = q + n * side * 0.075;
                k.stone(r, Vec3::splat(0.026), 3, Metal, bronze);
            }
        }
        _ => {
            for j in 0..5 {
                let wide = w / 5.;
                let s = wide * (j as f32 + 0.5);
                let tone = 0.86 + 0.28 * site.roll(b.edge.x as i32 * 5 + j, b.edge.z.into());
                k.beam(
                    p(s, 0., 0.),
                    p(s, h, 0.),
                    wide - 0.005,
                    0.034,
                    n,
                    Timber,
                    wood * tone,
                );
            }
            for v in [0.28, h * 0.5, h - 0.26] {
                let q = -0.030;
                k.beam(
                    p(0.02, v, q),
                    p(w - 0.02, v, q),
                    0.026,
                    0.13,
                    Vec3::Y,
                    Timber,
                    wood * 1.1,
                );
            }
            // Straps of iron with a split end, nailed through.
            for v in [0.28, h - 0.26] {
                k.beam(
                    p(0., v, 0.021),
                    p(w * 0.80, v, 0.021),
                    0.007,
                    0.042,
                    Vec3::Y,
                    Metal,
                    iron,
                );
                for s in [-1., 1.] {
                    let from = p(w * 0.78, v, 0.021);
                    let to = p(w * 0.92, v + s * 0.055, 0.021);
                    k.beam(from, to, 0.007, 0.02, Vec3::Y, Metal, iron);
                }
                k.rod(
                    p(-0.005, v - 0.04, 0.01),
                    p(-0.005, v + 0.04, 0.01),
                    [0.014; 2],
                    7,
                    Metal,
                    iron,
                );
                if k.fine {
                    for j in 0..5 {
                        let q = p(w * (0.08 + 0.16 * j as f32), v, 0.024);
                        k.rod(q, q + n * 0.009, [0.012, 0.005], 6, Metal, iron * 1.2);
                    }
                }
            }
            // The ring to pull it by.
            let mid = p(w - 0.09, 1.0, 0.045);
            let ring: Vec<_> = (0..=10)
                .map(|j| {
                    let t = std::f32::consts::TAU * j as f32 / 10.;
                    (
                        mid + d * t.sin() * 0.042 - Vec3::Y * (0.042 - t.cos() * 0.042),
                        0.006,
                    )
                })
                .collect();
            k.tube(&ring, 5, Metal, iron * 1.3);
            k.rod(
                p(w - 0.09, 1.0, 0.015),
                p(w - 0.09, 1.0, 0.05),
                [0.016, 0.010],
                7,
                Metal,
                iron,
            );
        }
    }
}

/// Steps from the ground up to every way in, and the rail of a porch.
pub(super) fn steps(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let stilts = f.style.foundation == chronicles_build::FoundationKind::Stilts;
    let (s, tint) = match f.make {
        _ if stilts => (Timber, site.wood(3)),
        Make::Classic => (Marble, Vec3::splat(0.96)),
        _ => (Stone, Vec3::splat(1.04)),
    };
    for (i, t) in treads(site.bp, site.land).iter().enumerate() {
        k.due(0.885);
        let tone = tint * (0.94 + 0.10 * site.roll(i as i32, 44));
        let foot = if stilts {
            t.low.y - 0.05
        } else {
            site.land.least(t.low, t.high).min(t.low.y) - 0.3
        };
        // The lip of each stands over the one below.
        let u = Vec3::Y.cross(t.down).abs();
        k.block(
            (t.low + u * 0.03).with_y(foot),
            (t.high - u * 0.03).with_y(t.low.y - 0.045),
            s,
            tone * 0.92,
        );
        k.block(t.low - Vec3::Y * 0.05, t.high, s, tone);
    }
    balustrade(k, site);
}

pub(super) fn balustrade(k: &mut Kit, site: &Site) {
    let f = &site.f;
    // Two adjoining rails share the upright at their common corner.
    let mut posts = [0u32; chronicles_build::MAX_GRID as usize + 1];
    for (i, e) in site.bp.rails().iter().enumerate() {
        k.due(0.888);
        let (u, i) = match e.axis {
            WallAxis::Horizontal => (Vec3::X, i as i32),
            WallAxis::Vertical => (Vec3::Z, i as i32),
        };
        let o = Vec3::new(f32::from(e.x), f.floor, f32::from(e.z));
        let rough = matches!(f.make, Make::Daub | Make::Hut);
        if site.bp.upper_view() {
            k.beam(
                o - Vec3::Y * 0.09,
                o + u - Vec3::Y * 0.09,
                0.15,
                0.22,
                Vec3::Y,
                Timber,
                site.wood(900),
            );
            for p in [o, o + u] {
                let bit = 1u32 << (p.x as usize);
                let row = &mut posts[p.z as usize];
                if *row & bit != 0 {
                    continue;
                }
                *row |= bit;
                k.beam(
                    p,
                    p + Vec3::Y * 0.9,
                    0.085,
                    0.085,
                    u,
                    Timber,
                    site.wood(901),
                );
            }
            if k.bare {
                k.beam(
                    o + Vec3::Y * 0.88,
                    o + u + Vec3::Y * 0.88,
                    0.09,
                    0.09,
                    Vec3::Y,
                    Timber,
                    site.wood(902),
                );
                continue;
            }
        }
        if f.make == Make::Classic {
            // A low wall between the columns, with a slab on it.
            let out = Vec3::Y.cross(u).abs() * 0.10;
            k.block(
                o - out,
                o + u + out + Vec3::Y * 0.46,
                Plaster,
                hue(f.style.wall_color, 0.45),
            );
            let cap = out * 1.35;
            k.block(
                o - cap + Vec3::Y * 0.46,
                o + u + cap + Vec3::Y * 0.53,
                Marble,
                Vec3::ONE,
            );
            continue;
        }
        for h in [0.22, 0.88] {
            let (a, b) = (o + Vec3::Y * h, o + u + Vec3::Y * h);
            if rough {
                k.rod(a, b, [0.035, 0.030], 6, Pole, site.wood(i * 5 + 900));
            } else {
                k.beam(a, b, 0.08, 0.07, Vec3::Y, Timber, site.wood(i * 5 + 900));
            }
        }
        for j in 0..5 {
            let p = o + u * (0.1 + 0.2 * j as f32);
            let (a, b) = (p + Vec3::Y * 0.22, p + Vec3::Y * 0.87);
            if rough {
                k.rod(a, b, [0.022, 0.018], 5, Pole, site.wood(i * 5 + j + 910));
            } else if k.fine {
                k.beam(a, b, 0.045, 0.045, u, Timber, site.wood(i * 5 + j + 910));
            }
        }
    }
}
