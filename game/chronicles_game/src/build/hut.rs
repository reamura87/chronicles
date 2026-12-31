//! The oldest houses: a ring of bent poles, tied together and covered with
//! hides or bundles of grass, as they have been dug up on the great plains.
//! Between their peoples only the cover differs.
use super::{
    frame::Bay,
    kit::{Kit, ease},
    mesh::{Site, hue, order},
    surface::Surface::*,
};
use bevy::prelude::*;
use chronicles_build::WallKind;
use chronicles_mind::{culture::CultureKey, era::Era};

#[derive(Clone, Copy, PartialEq)]
enum Cover {
    Hides,
    Grass,
    Felt,
}

fn cover_of(site: &Site) -> Cover {
    if site.bp.era != Era::Paleolithic {
        return Cover::Felt;
    }
    match site.bp.culture {
        CultureKey::JungleRoots | CultureKey::BlueWave | CultureKey::RiverCurrent => Cover::Grass,
        _ => Cover::Hides,
    }
}

/// How far a pole leans in at its top.
const LEAN: f32 = 0.16;

fn wall_top(site: &Site) -> f32 {
    site.f.plate - 0.50
}

/// A place on the leaning wall of a bay: along it, and up from the floor.
fn on(site: &Site, b: &Bay, u: f32, h: f32, off: f32) -> Vec3 {
    let t = (h / (wall_top(site) - site.f.floor)).clamp(0., 1.);
    // Corners are drawn in, so the ring is rounder than the plan.
    let bend = |k: usize, u: f32| {
        if b.corner[k] && b.outer {
            0.13 * (1. - u / 0.5).clamp(0., 1.).powi(2)
        } else {
            0.
        }
    };
    let round = bend(0, u) + bend(1, 1. - u);
    let lean = if b.outer { LEAN * t * t + round } else { 0. };
    b.o + b.u * u + Vec3::Y * h + b.out * (off - lean)
}

fn hide(site: &Site, k: i32) -> Vec3 {
    let r = site.roll(k, 611);
    let warm = Vec3::new(1.08, 0.98, 0.88).lerp(Vec3::new(0.70, 0.66, 0.66), site.roll(k, 612));
    hue(site.f.style.wall_color, 0.3) * warm * (0.80 + 0.45 * r)
}

pub(super) fn walls(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let cover = cover_of(site);
    let top = wall_top(site) - f.floor;
    let n = f.bays.len();
    for (i, b) in f.bays.iter().enumerate() {
        let i32_ = i as i32;
        let door = b.kind.is_passable();
        // From afar nobody looks through the cover.
        if k.bare && !b.outer {
            continue;
        }
        // Poles, dug into the ground.
        for j in 0..3 {
            let u = j as f32 / 3.;
            if (door && j > 0) || (k.bare && !door) {
                continue;
            }
            k.due(order(0.18, 0.36, i * 3 + j, n * 3));
            let r = 0.036 + 0.016 * site.roll(i32_ * 3 + j as i32, 620);
            let bow = 0.03 * (site.roll(i32_ * 3 + j as i32, 621) - 0.5);
            k.sky = 0.6;
            let line: Vec<_> = [-0.4, 0.5, 1.2, top + 0.05]
                .into_iter()
                .enumerate()
                .map(|(m, h)| {
                    let p = on(site, b, u + if m == 1 { bow } else { 0. }, h, 0.);
                    (p, r * (1. - 0.09 * m as f32))
                })
                .collect();
            k.tube(
                &line,
                7,
                Pole,
                Vec3::splat(0.85 + 0.3 * site.roll(i32_ + j as i32, 622)),
            );
        }
        // Withies across, lashed where they meet a pole.
        for (m, h) in [0.55, 1.15, top - 0.02].into_iter().enumerate() {
            if (door && m < 2) || k.bare {
                continue;
            }
            k.due(order(0.36, 0.42, i, n));
            let line: Vec<_> = (0..=3)
                .map(|j| (on(site, b, j as f32 / 3., h, -0.045), 0.021))
                .collect();
            k.tube(&line, 5, Pole, Vec3::splat(1.05));
            if k.fine && !door {
                for j in 0..3 {
                    let p = on(site, b, j as f32 / 3., h, -0.012);
                    for side in [-1., 1.] {
                        let a = p + b.u * 0.045 * side - Vec3::Y * 0.045 - b.out * 0.05;
                        let c = p - b.u * 0.045 * side + Vec3::Y * 0.045 - b.out * 0.05;
                        k.rod(a, c, [0.011, 0.011], 4, Cloth, Vec3::new(0.62, 0.48, 0.32));
                    }
                }
            }
        }
        k.sky = 1.;
        k.due(order(0.44, 0.66, i, n));
        if door {
            entrance(k, site, b, i32_, cover);
            continue;
        }
        let hole = (b.kind == WallKind::Window).then_some([0.24, 0.76, 1.0, 1.42]);
        let hole = hole.filter(|_| !k.bare);
        let inner = !b.outer;
        if inner {
            // Between rooms hangs one hide, not quite to the ground.
            k.sky = 0.5;
            k.sheet(
                [6, 5],
                Vec2::new(1.0, 1.7),
                |u, v| {
                    let sway = 0.035 * (u * 9. + i as f32).sin() * (0.3 + v);
                    b.o + b.u * u + Vec3::Y * ease(top - 0.03, 0.10, v) + b.out * sway
                },
                Hide,
                |_, v| hide(site, i32_) * (0.8 + 0.2 * v),
            );
            k.sky = 1.;
            continue;
        }
        let parts: Vec<[f32; 4]> = match hole {
            None => vec![[0., 1., 0.02, top + 0.06]],
            Some([a, c, low, high]) => vec![
                [0., a, 0.02, top + 0.06],
                [c, 1., 0.02, top + 0.06],
                [a, c, 0.02, low],
                [a, c, high, top + 0.06],
            ],
        };
        for (m, [u0, u1, h0, h1]) in parts.into_iter().enumerate() {
            let salt = i32_ * 5 + m as i32;
            match cover {
                Cover::Grass => {
                    // Bundles in courses, each over the one below.
                    let rows = (((h1 - h0) / 0.42).ceil() as usize).max(1);
                    for row in 0..rows {
                        let tall = (h1 - h0) / rows as f32;
                        let low = h0 + tall * row as f32;
                        k.due(order(0.42, 0.66, i * 4 + row, n * 4));
                        let wide = u1 - u0;
                        k.sheet(
                            [if k.fine { 8 } else { 2 }, 2],
                            Vec2::new(wide, tall * 1.3),
                            |a, v| {
                                let u = u0 + wide * a;
                                let rag = 0.05
                                    * (site.roll(salt * 9 + (a * 8.) as i32, row as i32) - 0.5);
                                let h = low + tall * 1.25 * (1. - v) - rag * v;
                                let fat = 0.05 + 0.075 * v + 0.014 * (a * 25.).sin();
                                on(site, b, u, h, fat)
                            },
                            Thatch,
                            |_, v| {
                                hue(site.f.style.wall_color, 0.25)
                                    * (0.72 + 0.24 * v + 0.2 * site.roll(salt, row as i32))
                            },
                        );
                    }
                    if k.bare {
                        continue;
                    }
                    k.sky = 0.5;
                    k.sheet(
                        [2, 2],
                        Vec2::new(u1 - u0, h1 - h0),
                        |a, v| on(site, b, ease(u0, u1, a), ease(h0, h1, v), 0.035),
                        Thatch,
                        |_, _| Vec3::splat(0.55),
                    );
                    k.sky = 1.;
                }
                _ => {
                    let felt = cover == Cover::Felt;
                    let s = if felt { Cloth } else { Hide };
                    let tint = if felt {
                        hue(site.f.style.wall_color, 0.5) * 0.95
                    } else {
                        // One hide covers about two metres.
                        hide(
                            site,
                            (b.edge.x as i32 + b.edge.z as i32 * 3).div_euclid(2) + 40,
                        )
                    };
                    let past = if m == 0 && hole.is_none() && !felt {
                        0.05
                    } else {
                        0.
                    };
                    k.sheet(
                        if k.bare { [3, 2] } else { [8, 6] },
                        Vec2::new(u1 - u0, h1 - h0),
                        |a, v| {
                            let u = ease(u0 - past, u1 + past, a);
                            // It is tight over the poles and hollow between.
                            let sag = (u * 3. * std::f32::consts::PI).sin().abs();
                            let fold = 0.012 * ((u + b.edge.x as f32) * 23. + v * 5.).sin();
                            let off = 0.055 - 0.040 * sag + fold + 0.02 * a * past * 20.;
                            on(site, b, u, ease(h0, h1, v), off)
                        },
                        s,
                        |a, v| {
                            let edge = if a < 0.02 || a > 0.98 { 0.72 } else { 1. };
                            tint * edge * (0.80 + 0.20 * v)
                        },
                    );
                    if k.fine && !felt && m == 0 && hole.is_none() {
                        // Laced with thongs down one side.
                        for j in 0..7 {
                            let h = 0.22 + j as f32 * (top - 0.3) / 7.;
                            let p = on(site, b, 0.03, h, 0.085);
                            let d = b.u * 0.055 + Vec3::Y * 0.05;
                            k.rod(p - d, p + d, [0.007; 2], 4, Hide, Vec3::splat(0.38));
                        }
                    }
                }
            }
        }
        if let Some([a, c, low, high]) = hole {
            // Sticks frame the hole, and a flap can close it.
            for (p, q) in [
                ((a, low), (c, low)),
                ((a, high), (c, high)),
                ((a, low), (a, high)),
                ((c, low), (c, high)),
            ] {
                k.rod(
                    on(site, b, p.0, p.1, 0.05),
                    on(site, b, q.0, q.1, 0.05),
                    [0.022; 2],
                    6,
                    Pole,
                    Vec3::ONE,
                );
            }
            k.sheet(
                [4, 3],
                Vec2::new(0.5, 0.3),
                |u, v| {
                    on(site, b, ease(a, c, u), high + 0.02, 0.07)
                        + b.out * (0.02 + 0.30 * v)
                        + Vec3::Y * (0.10 * v - 0.05 * (u * 3.1).sin() * v)
                },
                Hide,
                |_, _| hide(site, i32_ + 9),
            );
        }
    }
}

/// Two tusks or bent trunks over the way in, and a hide drawn to one side.
fn entrance(k: &mut Kit, site: &Site, b: &Bay, i: i32, cover: Cover) {
    let top = wall_top(site) - site.f.floor;
    let ivory = cover == Cover::Hides && b.outer;
    for (side, u) in [(-1., 0.07), (1., 0.93)] {
        let line: Vec<_> = (0..=7)
            .map(|j| {
                let t = j as f32 / 7.;
                let bow = 0.16 * (t * std::f32::consts::PI * 0.9).sin();
                let p = b.o
                    + b.u * (u + side * (0.02 + bow * 0.55) - side * 0.34 * t.powi(4))
                    + Vec3::Y * (-0.25 + (top + 0.32) * t)
                    + b.out * if b.outer { 0.12 - 0.12 * t } else { 0. };
                (
                    p,
                    if ivory {
                        0.074 * (1. - 0.62 * t)
                    } else {
                        0.055 * (1. - 0.3 * t)
                    },
                )
            })
            .collect();
        if ivory {
            k.tube(&line, 9, Marble, Vec3::new(0.98, 0.88, 0.70));
        } else {
            k.tube(&line, 8, Pole, Vec3::splat(0.95));
        }
    }
    // The hide over the door goes up to the roof.
    let tint = hide(site, i + 70);
    k.sheet(
        [6, 2],
        Vec2::new(1., 0.3),
        |u, v| {
            let arch = 0.12 * (1. - (2. * u - 1.).powi(2));
            on(site, b, u, ease(top + 0.08, top - 0.24 + arch, v), 0.06)
        },
        Hide,
        |_, _| tint,
    );
    // Drawn aside in folds, tied half way up.
    let side = if b.corner[0] { 1. } else { 0. };
    k.sheet(
        [10, 7],
        Vec2::new(0.9, top),
        |u, v| {
            let wide = 0.10 + 0.13 * (2. * (v - 0.55)).powi(2);
            let u2 = if side > 0. {
                0.98 - wide * u
            } else {
                0.02 + wide * u
            };
            b.o + b.u * u2 + Vec3::Y * ease(top - 0.05, 0.12, v)
                - b.out * (0.09 + 0.045 * (u * 16.).sin())
        },
        Hide,
        |u, _| tint * (0.72 + 0.28 * (u * 16.).cos().abs()),
    );
}

pub(super) fn cover(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let cover = cover_of(site);
    let dome = |x: f32, z: f32| Vec3::new(x, f.dome(x, z), z);
    // The highest place, where the poles come together.
    let mut hubs: Vec<Vec3> = Vec::new();
    for &(x, z) in f.cells.keys() {
        for (dx, dz) in [(0.5, 0.5), (1., 0.5), (0.5, 1.), (1., 1.)] {
            hubs.push(dome(f32::from(x) + dx, f32::from(z) + dz));
        }
    }
    let best = hubs.iter().map(|p| p.y).fold(0., f32::max);
    hubs.retain(|p| p.y > best - 0.12);
    let Some(&first) = hubs.first() else { return };
    let mid = hubs.iter().fold(Vec3::ZERO, |a, &p| a + p) / hubs.len() as f32;
    let hub = hubs
        .iter()
        .copied()
        .min_by(|a, b| a.distance(mid).total_cmp(&b.distance(mid)))
        .unwrap_or(first);
    let near = |p: Vec3| {
        hubs.iter()
            .copied()
            .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            .unwrap_or(first)
    };
    // Rafters bent from the wall to the top, some past it.
    let outer: Vec<&Bay> = f.bays.iter().filter(|b| b.outer).collect();
    let n = outer.len();
    k.sky = 0.5;
    for (i, b) in outer.iter().enumerate() {
        for j in 0..2 {
            // Only what stands out at the top is seen.
            if k.bare && (j > 0 || i % 2 > 0) {
                continue;
            }
            k.due(order(0.68, 0.77, i * 2 + j, n * 2));
            let foot = on(
                site,
                b,
                j as f32 / 2.,
                wall_top(site) - f.floor - 0.12,
                -0.02,
            );
            let head = near(foot);
            let past = head.distance(hub) < 0.8;
            let r = 0.034 + 0.012 * site.roll(i as i32, 640 + j as i32);
            let mut line: Vec<_> = (0..=6)
                .map(|m| {
                    let t = m as f32 / 6.;
                    let p = foot.lerp(head, t);
                    let y = ease(foot.y, f.dome(p.x, p.z) - 0.075, (t * 3.).min(1.));
                    (p.with_y(y.max(foot.y)), r * (1. - 0.35 * t))
                })
                .collect();
            if past {
                let d = (head - foot).with_y(0.).normalize_or_zero() * 0.22 + Vec3::Y * 0.42;
                let end = line[6].0 + d * (0.7 + 0.6 * site.roll(i as i32, 650));
                line.push((end, r * 0.45));
            }
            if k.bare {
                line.drain(..5);
            }
            k.tube(
                &line,
                if k.bare { 4 } else { 6 },
                Pole,
                Vec3::splat(0.86 + 0.3 * site.roll(i as i32, 641)),
            );
        }
    }
    k.due(0.775);
    k.turned(
        hub - Vec3::Y * 0.10,
        &[(0.10, -0.05), (0.13, 0.), (0.13, 0.08), (0.09, 0.13)],
        9,
        0.,
        Cloth,
        Vec3::new(0.65, 0.5, 0.33),
    );
    // The cover, from the eave to the smoke hole.
    let mut spots: Vec<(i32, i32)> = Vec::new();
    let step = if cover == Cover::Grass && !k.bare {
        0.5
    } else {
        1.
    };
    for &(x, z) in f.cells.keys() {
        let m = (1. / step) as i32;
        for a in 0..m {
            for c in 0..m {
                spots.push((i32::from(x) * m + a, i32::from(z) * m + c));
            }
        }
    }
    let foot = f.dome(-99., -99.);
    // From the eave up, as they are laid.
    let middle = |s: &(i32, i32)| {
        let p = (Vec2::new(s.0 as f32, s.1 as f32) + 0.5) * step;
        f.dome(p.x, p.y)
    };
    spots.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
    let n = spots.len();
    let open = |x: f32, z: f32| {
        // It reaches out over the wall.
        let d = |v: i32, w: i32| site.cell(v, w).is_none();
        let (i, j) = (x.floor() as i32, z.floor() as i32);
        d(i, j)
    };
    for (i, &(a, c)) in spots.iter().enumerate() {
        k.due(order(0.78, 0.88, i, n));
        let salt = a * 37 + c * 11;
        let lift = 0.012 + 0.030 * i as f32 / n as f32;
        let o = Vec2::new(a as f32, c as f32) * step;
        if (o + step * 0.5 - Vec2::new(hub.x, hub.z)).length() < 0.36 {
            continue;
        }
        let edge =
            |v: f32| (0.12 + 0.05 * (site.roll(salt, (v * 7.) as i32) - 0.5)) * step.max(0.7);
        let m = if k.fine {
            5
        } else if k.bare {
            1
        } else {
            2
        };
        let at = |u: f32, v: f32| {
            let e = edge(u + v);
            let x = ease(o.x - e, o.x + step + e, u);
            let z = ease(o.y - e, o.y + step + e, v);
            let p = dome(x, z);
            if open(x, z) {
                // Out past the wall and down.
                let cx = x.clamp(o.x, o.x + step);
                let cz = z.clamp(o.y, o.y + step);
                let out = Vec2::new(x - cx, z - cz);
                let far = out.length();
                return Vec3::new(cx + out.x * 0.9, foot - 1.1 * far + lift, cz + out.y * 0.9);
            }
            let fold = 0.012 * ((x * 13. + z * 7.).sin() + (z * 17. - x * 5.).sin());
            p + Vec3::Y * (lift + if k_soft(cover) { fold } else { fold * 0.5 })
        };
        k.sky = 1.;
        let tint = match cover {
            Cover::Hides => hide(site, salt) * 0.95,
            Cover::Grass => hue(f.style.roof_color, 0.45) * (0.72 + 0.35 * site.roll(salt, 660)),
            Cover::Felt => hue(f.style.roof_color, 0.45) * (0.9 + 0.1 * site.roll(salt, 661)),
        };
        // Stalks run down the slope.
        let mid = o + step * 0.5;
        let fall = Vec2::new(
            f.dome(mid.x + 0.2, mid.y) - f.dome(mid.x - 0.2, mid.y),
            f.dome(mid.x, mid.y + 0.2) - f.dome(mid.x, mid.y - 0.2),
        );
        let turn = fall.x.abs() > fall.y.abs();
        let s = match cover {
            Cover::Hides => Hide,
            Cover::Grass => Thatch,
            Cover::Felt => Cloth,
        };
        k.sheet(
            [m, m],
            Vec2::splat(step * 1.25),
            |u, v| if turn { at(v, u) } else { at(u, v) },
            s,
            |u, v| {
                let rim = [u, v, 1. - u, 1. - v].into_iter().fold(1., f32::min);
                tint * if rim < 0.01 { 0.70 } else { 1. }
            },
        );
    }
    // Long sticks and stones on cords hold it against the wind.
    k.sky = 1.;
    if k.fine && cover != Cover::Felt {
        for (i, b) in outer.iter().enumerate() {
            k.due(order(0.86, 0.90, i, n.min(outer.len())));
            let foot = b.o + b.u * 0.5;
            let head = near(foot);
            let line: Vec<_> = (0..=6)
                .map(|m| {
                    let p = foot.lerp(head, 0.02 + 0.75 * m as f32 / 6.);
                    (dome(p.x, p.z) + Vec3::Y * 0.065, 0.017)
                })
                .collect();
            k.tube(&line, 5, Pole, Vec3::splat(0.9));
        }
    }
}

/// Hides and felt fold, grass does not.
fn k_soft(c: Cover) -> bool {
    c != Cover::Grass
}
