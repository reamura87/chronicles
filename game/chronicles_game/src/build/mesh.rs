//! Puts a drawn house together, piece by piece and in the order in which it
//! is built: ground, frame, walls, roof, and what is in it.
//! - `shell`: everything up to the wall plate, and the furniture.
//! - `roof`: rafters, ceiling and cover on an entity of its own, so the view
//!   from above can take it off.
mod levels;
use super::{
    aloft,
    frame::{Bay, Frame, Land, Make},
    home, hut,
    kit::{Kit, ease, roll},
    roof, sacred,
    surface::Surface::{self, *},
    walls,
};
use bevy::prelude::*;
use chronicles_build::{
    Blueprint, BuildingRecord, Flight, FoundationKind, RoomKind, ScaffoldKind, WallAxis,
};
pub(super) use levels::cutaway;

pub struct BuildingMeshes {
    pub shell: Mesh,
    pub roof: Mesh,
}

/// The house on the drawing board, with what decides its looks at hand.
pub(super) struct Site<'a> {
    pub bp: &'a Blueprint,
    pub f: Frame,
    pub land: &'a Land,
    pub seed: u64,
}

/// A colour as a tint: its hue, but hardly its darkness.
pub(super) fn hue(c: [f32; 3], much: f32) -> Vec3 {
    let c = Vec3::from(c);
    let light = c.dot(Vec3::new(0.30, 0.55, 0.15)).max(0.05);
    Vec3::ONE.lerp((c / light).clamp(Vec3::splat(0.45), Vec3::splat(1.6)), much)
}

impl Site<'_> {
    pub fn roll(&self, a: i32, b: i32) -> f32 {
        roll(self.seed, a, b)
    }

    /// No two beams have the same colour.
    pub fn wood(&self, k: i32) -> Vec3 {
        let light = match self.f.make {
            Make::Framed => 0.52,
            Make::Classic => 0.86,
            _ => 0.80,
        };
        hue(self.f.style.frame_color, 0.35) * light * (0.84 + 0.30 * self.roll(k, 501))
    }

    pub fn cell(&self, x: i32, z: i32) -> Option<RoomKind> {
        let c = (i8::try_from(x).ok()?, i8::try_from(z).ok()?);
        self.bp.cells.get(&c).copied()
    }

    /// Straight pieces of wall, as long as `with` goes on: from, to, the
    /// first of their bays and whether they end at a corner.
    pub fn runs(&self, with: impl Fn(&Bay) -> bool) -> Vec<(Vec3, Vec3, Bay, [bool; 2])> {
        let mut out: Vec<(Vec3, Vec3, Bay, [bool; 2])> = Vec::new();
        // Along x they lie row by row only if sorted so.
        let mut bays: Vec<&Bay> = self.f.bays.iter().filter(|b| with(b)).collect();
        bays.sort_by_key(|b| {
            let e = b.edge;
            if b.u.x > 0.5 {
                (0, e.z, e.x)
            } else {
                (1, e.x, e.z)
            }
        });
        for b in bays {
            if let Some(last) = out.last_mut()
                && last.1.distance(b.o) < 1e-3
                && last.2.u == b.u
                && last.2.outer == b.outer
                && last.2.out == b.out
            {
                last.1 = b.o + b.u;
                last.3[1] = b.ends[1];
            } else {
                out.push((b.o, b.o + b.u, *b, b.ends));
            }
        }
        out
    }
}

/// How far the work is when the `i`th of `n` things of a stage is due.
pub(super) fn order(from: f32, to: f32, i: usize, n: usize) -> f32 {
    ease(from, to, i as f32 / n.max(1) as f32)
}

pub fn build_meshes(record: &BuildingRecord) -> BuildingMeshes {
    raise(
        &record.blueprint,
        &Land::flat(),
        record.progress,
        false,
        true,
    )
}

/// Which way the house reaches out over the street: a little wider with
/// every storey, but only along its way in, for its neighbours stand close.
fn jetty(site: &Site, n: usize) -> (Vec3, Vec3) {
    let Some((x0, z0, x1, z1)) = site.bp.layout_rect(0).map(|r| {
        let m = |v: i32, o: i32| (v - o) as f32 / 10.;
        let o = site.bp.origin;
        (
            m(r.min.x, o.x),
            m(r.min.z, o.z),
            m(r.max.x, o.x),
            m(r.max.z, o.z),
        )
    }) else {
        return (Vec3::ZERO, Vec3::ONE);
    };
    let mid = Vec3::new((x0 + x1) * 0.5, 0., (z0 + z1) * 0.5);
    if site.f.make != Make::Framed || site.f.church || !site.bp.upper.is_empty() {
        return (mid, Vec3::ONE);
    }
    let wide = |w: f32| 1. + 0.44 * n as f32 / w.max(1.);
    let by_z = site
        .bp
        .exterior_entries()
        .first()
        .is_none_or(|e| e.edge.axis == WallAxis::Horizontal);
    let much = if by_z {
        Vec3::new(1., 1., wide(z1 - z0))
    } else {
        Vec3::new(wide(x1 - x0), 1., 1.)
    };
    (mid, much)
}

/// What an upper storey is made of, and the plan it is drawn from.
struct Upper<'a> {
    site: Site<'a>,
    s: Surface,
    tint: Vec3,
    flight: Option<Flight>,
}

impl<'a> Upper<'a> {
    fn new(site: &Site<'a>, plan: &'a Blueprint) -> Self {
        let (s, tint) = if site.f.church {
            (Ashlar, Vec3::ONE)
        } else if site.f.make == Make::Framed {
            (Timber, site.wood(300))
        } else {
            (Plaster, hue(site.f.style.wall_color, 0.4) * 0.94)
        };
        Self {
            site: Site {
                bp: plan,
                f: Frame::new(plan),
                land: site.land,
                seed: site.seed ^ 0x51,
            },
            s,
            tint,
            flight: plan.stair.or_else(|| site.bp.flight()),
        }
    }

    fn access(&self, k: &mut Kit, site: &Site, next: Option<Flight>) {
        if let Some(f) = self.flight {
            aloft::well(k, site, &f, &self.site, next != Some(f));
        }
        if let Some(f) = next {
            aloft::stairs(k, site, &f, self.flight == Some(f));
        }
    }

    fn hole(&self, c: (i8, i8)) -> bool {
        self.flight.is_some_and(|f| f.cells().contains(&c))
    }

    /// The walls of storey `i` on its beams, and the ceiling below it.
    fn raise(&self, k: &mut Kit, site: &Site, i: usize) {
        let (f, s, tint) = (&self.site.f, self.s, self.tint);
        let (mid, wide) = jetty(site, i);
        k.up = (site.bp.rise() * i as f32, mid, wide);
        k.due(0.60);
        k.sky = 0.45;
        let nave = site.bp.purpose.sacred();
        if !nave && !k.bare {
            levels::strips(
                f,
                |c| self.hole(c),
                |x, z, len| {
                    let o = Vec3::new(f32::from(x), f.floor - 0.10, f32::from(z));
                    k.patch(
                        o,
                        Vec3::X,
                        Vec3::Z,
                        [0., len],
                        [0., 1.],
                        Vec3::NEG_Y,
                        s,
                        tint,
                    );
                },
            );
        }
        k.sky = 1.;
        for (a, b, bay, _) in self.site.runs(|b| b.outer) {
            let y = Vec3::Y * -0.11;
            let past = bay.u * (f.half + 0.03);
            k.beam(
                a + y - past,
                b + y + past,
                2. * f.half + 0.07,
                0.26,
                Vec3::Y,
                s,
                tint,
            );
        }
        if k.bare {
            walls::plain(k, &self.site);
        } else {
            walls::raise(k, &self.site);
        }
    }

    /// The boards one walks on up there, as wide as the walls stand apart.
    fn boards(&self, k: &mut Kit, site: &Site, i: usize) {
        let f = &self.site.f;
        let (mid, wide) = jetty(site, i);
        k.up = (site.bp.rise() * i as f32, Vec3::ZERO, Vec3::ONE);
        k.sky = 0.55;
        let classic = f.make == Make::Classic;
        let tint = hue(f.style.floor_color, 0.35) * if classic { 0.95 } else { 0.80 };
        if !site.bp.upper.is_empty() {
            levels::boards(k, self, tint);
            k.sky = 1.;
            return;
        }
        for &(x, z) in f.cells.keys().filter(|c| !self.hole(**c)) {
            let o = Vec3::new(f32::from(x), f.floor, f32::from(z));
            if !k.fine || k.bare {
                k.patch(
                    o,
                    Vec3::X,
                    Vec3::Z,
                    [0., 1.],
                    [0., 1.],
                    Vec3::Y,
                    Timber,
                    tint,
                );
                continue;
            }
            let past = |d: (i8, i8), edge: f32, mid: f32, wide: f32| {
                if f.cells.contains_key(&(x + d.0, z + d.1)) {
                    0.
                } else {
                    (edge - mid).abs() * (wide - 1.)
                }
            };
            let w = [
                -past((-1, 0), o.x, mid.x, wide.x),
                1. + past((1, 0), o.x + 1., mid.x, wide.x),
            ];
            let d = [
                -past((0, -1), o.z, mid.z, wide.z),
                1. + past((0, 1), o.z + 1., mid.z, wide.z),
            ];
            for j in 0..5 {
                let at = |t: i32| ease(d[0], d[1], t as f32 / 5.);
                let worn = 0.74 + 0.24 * site.roll(i32::from(x) / 2 * 11 + j, i32::from(z) + 50);
                k.beam(
                    o + Vec3::new(w[0], -0.015, (at(j) + at(j + 1)) * 0.5),
                    o + Vec3::new(w[1], -0.015, (at(j) + at(j + 1)) * 0.5),
                    at(j + 1) - at(j) - 0.006,
                    0.03,
                    Vec3::Y,
                    Timber,
                    tint * worn,
                );
            }
        }
        k.sky = 1.;
    }
}

/// Every storey on the one below it, with its beams and boards.
fn storeys(k: &mut Kit, site: &Site, n: usize) {
    let f = &site.f;
    let plan = site.bp.storey(1);
    let up = Upper::new(site, &plan);
    for i in 1..n {
        up.raise(k, site, i);
    }
    // Joists over the rooms on the ground, seen from inside.
    if f.make == Make::Framed && !k.bare && !f.church {
        joists(k, site, |c| up.hole(c));
    }
    let (mid, wide) = jetty(site, n - 1);
    k.up = (site.bp.rise() * (n - 1) as f32, mid, wide);
}

/// Beams under the boards of the next floor.
fn joists(k: &mut Kit, site: &Site, hole: impl Fn((i8, i8)) -> bool) {
    let was = std::mem::replace(&mut k.up, (0., Vec3::ZERO, Vec3::ONE));
    k.up.0 = was.0;
    k.sky = 0.5;
    levels::strips(&site.f, hole, |x, z, len| {
        let a = Vec3::new(f32::from(x), site.f.plate + 0.05, f32::from(z) + 0.5);
        k.beam(
            a,
            a + Vec3::X * len,
            0.12,
            0.16,
            Vec3::Y,
            Timber,
            site.wood(i32::from(z) + 320),
        );
    });
    k.sky = 1.;
    k.up = was;
}

/// The upper storeys with all that is in them, each by itself, and the roof
/// as the last one. Only the house one is in is drawn like this.
pub(super) fn raise_rooms(bp: &Blueprint, land: &Land) -> Vec<Mesh> {
    let site = Site {
        bp,
        f: Frame::new(bp),
        land,
        seed: bp.seed,
    };
    let n = usize::from(bp.floors.min(4));
    let framed = site.f.make == Make::Framed;
    let mut out = Vec::new();
    for i in 1..n {
        let mut k = Kit::new(1., false, true);
        let plan = bp.storey(i as u8);
        let up = Upper::new(&site, &plan);
        up.raise(&mut k, &site, i);
        up.boards(&mut k, &site, i);
        levels::deck(&mut k, &up.site, false);
        let room_up = k.up;
        let last = i + 1 == n;
        let next = if last {
            None
        } else if bp.upper.is_empty() {
            up.flight
        } else {
            bp.flight_from(i as u8)
        };
        up.access(&mut k, &site, next);
        if framed {
            joists(&mut k, &up.site, |c| {
                if last {
                    !up.site.f.cells[&c].is_indoor()
                } else {
                    next.is_some_and(|f| f.cells().contains(&c))
                        || !bp.level_cells(i as u8 + 1).contains_key(&c)
                }
            });
        }
        if last {
            // Boards under the rafters.
            k.sky = 0.45;
            levels::strips(
                &up.site.f,
                |c| !up.site.f.cells[&c].is_indoor(),
                |x, z, len| {
                    let o = Vec3::new(f32::from(x), site.f.plate + 0.12, f32::from(z));
                    k.patch(
                        o,
                        Vec3::X,
                        Vec3::Z,
                        [0., len],
                        [0., 1.],
                        Vec3::NEG_Y,
                        up.s,
                        up.tint,
                    );
                },
            );
        }
        k.fit(bp);
        k.up = room_up;
        home::furnish(&mut k, &up.site);
        out.push(k.mesh());
    }
    let mut top = Kit::new(1., false, true);
    let (mid, wide) = jetty(&site, n - 1);
    top.up = (bp.rise() * (n - 1) as f32, mid, wide);
    if bp.upper.is_empty() {
        roof::raise(&mut top, &site);
    } else {
        for i in 1..n {
            levels::setback(&mut top, &site, i);
        }
        let plan = bp.storey(n as u8 - 1);
        let up = Upper::new(&site, &plan);
        top.up.0 = bp.rise() * (n - 1) as f32;
        levels::cover(&mut top, &up.site);
    }
    home::outside(&mut Kit::new(1., false, true), &mut top, &site);
    top.fit(bp);
    out.push(top.mesh());
    out
}

/// The house as it stands at `now`, or what is still missing of it.
pub(super) fn raise(
    bp: &Blueprint,
    land: &Land,
    now: f32,
    rest: bool,
    fine: bool,
) -> BuildingMeshes {
    raise_as(bp, land, now, rest, fine, false)
}

/// The same from the end of the street, where nobody looks into a room.
pub(super) fn raise_far(bp: &Blueprint, land: &Land) -> BuildingMeshes {
    raise_as(bp, land, 1., false, false, true)
}

fn raise_as(
    bp: &Blueprint,
    land: &Land,
    now: f32,
    rest: bool,
    fine: bool,
    bare: bool,
) -> BuildingMeshes {
    let site = Site {
        bp,
        f: Frame::new(bp),
        land,
        seed: bp.seed,
    };
    let mut shell = Kit::new(now, rest, fine);
    let mut top = Kit::new(now, rest, fine);
    shell.bare = bare;
    top.bare = bare;
    if !rest && now < 0.97 {
        stakes(&mut shell, &site);
    }
    ground(&mut shell, &site);
    levels::supports(&mut shell, &site);
    if !bare {
        floors(&mut shell, &site);
    }
    if site.f.make == Make::Hut {
        hut::walls(&mut shell, &site);
        hut::cover(&mut top, &site);
    } else {
        if bare {
            walls::plain(&mut shell, &site);
        } else {
            walls::raise(&mut shell, &site);
        }
        if !bp.upper.is_empty() {
            levels::exterior(&mut top, &site);
        } else {
            if bp.floors > 1 {
                storeys(&mut top, &site, usize::from(bp.floors.min(4)));
            }
            roof::raise(&mut top, &site);
        }
        sacred::crown(&mut top, &site);
        if !rest && (0.24..0.95).contains(&now) {
            scaffold(&mut shell, &site);
        }
    }
    walls::steps(&mut shell, &site);
    if !bare {
        sacred::furnish(&mut shell, &site);
        if let Some(f) = bp.flight() {
            shell.due(0.88);
            aloft::stairs(&mut shell, &site, &f, false);
        }
    }
    home::outside(&mut shell, &mut top, &site);
    shell.fit(bp);
    top.fit(bp);
    if !bare {
        home::furnish(&mut shell, &site);
    }
    BuildingMeshes {
        shell: shell.mesh(),
        roof: top.mesh(),
    }
}

/// Pegs and a cord round the plot, until the house itself marks it.
fn stakes(k: &mut Kit, site: &Site) {
    let Some(r) = site.bp.layout_rect(4) else {
        return;
    };
    let m = |v: i32, o: i32| (v - o) as f32 / 10.;
    let (x0, x1) = (m(r.min.x, site.bp.origin.x), m(r.max.x, site.bp.origin.x));
    let (z0, z1) = (m(r.min.z, site.bp.origin.z), m(r.max.z, site.bp.origin.z));
    let c =
        [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| Vec3::new(x, site.land.at(x, z), z));
    k.due(-1.);
    for i in 0..4 {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        k.rod(
            a - Vec3::Y * 0.4,
            a + Vec3::new(0.02, 0.55, 0.01),
            [0.030, 0.024],
            6,
            Pole,
            Vec3::ONE,
        );
        let line: Vec<_> = (0..=6)
            .map(|j| {
                let t = j as f32 / 6.;
                let sag = 0.05 * (t * std::f32::consts::PI).sin();
                (a.lerp(b, t) + Vec3::Y * (0.46 - sag), 0.006)
            })
            .collect();
        k.tube(&line, 4, Cloth, Vec3::new(1.1, 0.95, 0.7));
    }
}

/// What the house stands on, down into the slope on every side.
fn ground(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let cells: Vec<_> = f.cells.keys().copied().collect();
    let stilts = f.style.foundation == FoundationKind::Stilts;
    let n = cells.len();
    for (i, &(x, z)) in cells.iter().enumerate() {
        let when = order(0.02, 0.14, i, n);
        let (xi, zi) = (i32::from(x), i32::from(z));
        let o = Vec3::new(f32::from(x), 0., f32::from(z));
        if stilts {
            // Piles under every second corner, tied by joists.
            k.due(when);
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if (xi + dx + zi + dz) % 2 == 0 {
                    let p = o + Vec3::new(dx as f32, 0., dz as f32);
                    let r = 0.075 + 0.02 * site.roll(xi + dx, zi + dz + 90);
                    let foot = p + Vec3::Y * (site.land.at(p.x, p.z) - 0.5);
                    let head = p + Vec3::Y * (f.floor - 0.12);
                    k.rod(foot, head, [r * 1.15, r], 8, Pole, site.wood(xi * 7 + zi));
                }
            }
            for d in [0.02, 0.5] {
                let a = o + Vec3::new(0., f.floor - 0.10, d);
                k.beam(
                    a,
                    a + Vec3::X,
                    0.10,
                    0.12,
                    Vec3::Y,
                    Timber,
                    site.wood(xi + zi * 9),
                );
            }
        }
        for (d, u) in [
            (Vec3::X, Vec3::Z),
            (Vec3::NEG_X, Vec3::Z),
            (Vec3::Z, Vec3::X),
            (Vec3::NEG_Z, Vec3::X),
        ] {
            let beside = (xi + d.x as i32, zi + d.z as i32);
            if site.cell(beside.0, beside.1).is_some() {
                continue;
            }
            k.due(when);
            let edge = o + Vec3::new(0.5, 0., 0.5) + d * 0.5 - u * 0.5;
            // Past the corner where the plot turns away.
            let out = f.half
                + match f.make {
                    Make::Hut => 0.30,
                    Make::Classic => 0.14,
                    _ => 0.07,
                };
            let turns = [-1., 1.].map(|s| {
                let c = (xi + (u.x * s) as i32, zi + (u.z * s) as i32);
                let c2 = (c.0 + d.x as i32, c.1 + d.z as i32);
                if site.cell(c.0, c.1).is_none() {
                    out
                } else if site.cell(c2.0, c2.1).is_some() {
                    -out
                } else {
                    0.
                }
            });
            let w = [-turns[0], 1. + turns[1]];
            if stilts {
                let a = edge + Vec3::Y * (f.floor - 0.09);
                k.beam(
                    a,
                    a + u,
                    0.12,
                    0.16,
                    Vec3::Y,
                    Timber,
                    site.wood(xi * 3 + zi * 5),
                );
                continue;
            }
            if f.make == Make::Hut {
                bank(k, site, edge, d, u, turns, xi * 31 + zi * 7 + d.x as i32);
                continue;
            }
            let (s, tint) = match f.style.foundation {
                FoundationKind::BrickFooting => (Brick, Vec3::ONE),
                FoundationKind::ConcreteSlab => (Plaster, Vec3::splat(0.72)),
                _ if f.make == Make::Classic => (Ashlar, hue(f.style.foundation_color, 0.4)),
                _ => (Rubble, hue(f.style.foundation_color, 0.5)),
            };
            let o2 = edge + d * out;
            let deep = site.land.least(o2, o2 + u) - 0.35;
            k.patch(o2, u, Vec3::Y, w, [deep, f.floor - 0.03], d, s, tint);
            // The top course stands out a little and sheds the rain.
            k.due(when + 0.02);
            let lip = if f.make == Make::Classic { 0.05 } else { 0.03 };
            let s2 = if f.make == Make::Classic {
                Marble
            } else {
                Stone
            };
            let low = f.floor - 0.10;
            let a = edge + u * (w[0] - lip) - d * 0.02;
            let b = edge + u * (w[1] + lip) + d * (out + lip);
            let (lo, hi) = (a.min(b).with_y(low), a.max(b).with_y(f.floor - 0.005));
            k.block(lo, hi, s2, tint * 0.98);
        }
    }
}

/// Earth thrown up round a hut, with stones that hold its cover down.
fn bank(k: &mut Kit, site: &Site, edge: Vec3, d: Vec3, u: Vec3, turns: [f32; 2], salt: i32) {
    let f = &site.f;
    let earth = hue(f.style.foundation_color, 0.4);
    let sign = turns.map(|t| if t == 0. { 0. } else { t.signum() });
    k.sheet(
        [6, 5],
        Vec2::new(1.4, 0.9),
        |a, b| {
            // At a corner it meets the bank of the next side.
            let far = 0.02 + 0.80 * b;
            let along = ease(-sign[0] * far, 1. + sign[1] * far, a);
            let p = edge + u * along + d * far;
            let swell = (b * std::f32::consts::PI).sin() * (a * std::f32::consts::PI).sin();
            let lump = 0.05 * ((p.x + p.z) * 7. + salt as f32).sin() * swell;
            let foot = site.land.at(p.x, p.z) - 0.12;
            p + Vec3::Y * (ease(f.floor + 0.10, foot.min(f.floor), b * b) + lump)
        },
        Earth,
        |_, b| earth * (0.90 - 0.18 * b),
    );
    for i in 0..4 {
        let r = |n: i32| site.roll(salt * 5 + i, n);
        let along = (i as f32 + 0.25 + 0.5 * r(1)) / 4.;
        let half = Vec3::new(0.12 + 0.08 * r(2), 0.09 + 0.06 * r(3), 0.11 + 0.05 * r(4));
        let at = edge + u * along + d * (0.24 + 0.12 * r(5)) + Vec3::Y * (f.floor + 0.02);
        k.stone(
            at,
            half,
            (salt * 5 + i) as u64,
            Stone,
            Vec3::splat(0.80 + 0.35 * r(6)),
        );
    }
}

/// Floors by what the room is for.
fn floors(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let n = f.cells.len();
    let stilts = f.style.foundation == FoundationKind::Stilts;
    for (i, (&(x, z), &room)) in f.cells.iter().enumerate() {
        k.due(order(0.10, 0.18, i, n));
        k.sky = if room == RoomKind::Porch { 0.8 } else { 0.55 };
        let o = Vec3::new(f32::from(x), f.floor, f32::from(z));
        let vary = 0.94 + 0.12 * site.roll(i32::from(x), i32::from(z));
        let boards = matches!(room, RoomKind::Bedroom | RoomKind::Study | RoomKind::Porch)
            || (stilts && f.make != Make::Hut);
        let (s, tint): (Surface, Vec3) = match f.make {
            Make::Hut => (
                Earth,
                match room {
                    RoomKind::Kitchen => Vec3::splat(0.72),
                    _ => Vec3::splat(0.92),
                },
            ),
            Make::Daub if !boards => (Earth, hue(f.style.floor_color, 0.3)),
            Make::Classic if !stilts => match room {
                RoomKind::Hall => (Mosaic, Vec3::ONE),
                RoomKind::Porch => (Flags, Vec3::splat(1.15)),
                RoomKind::Kitchen | RoomKind::Storage => (Brick, Vec3::splat(0.95)),
                _ => {
                    // Slabs of two colours in turn.
                    let dark = (x + z) % 2 == 0;
                    (
                        Marble,
                        if dark {
                            Vec3::new(0.52, 0.40, 0.36)
                        } else {
                            Vec3::new(0.95, 0.90, 0.80)
                        },
                    )
                }
            },
            Make::Framed | Make::Brick if !boards => (Flags, Vec3::splat(0.95)),
            _ => (Timber, hue(f.style.floor_color, 0.35)),
        };
        if s == Timber {
            // Boards with gaps, over a dark hollow.
            k.patch(
                o - Vec3::Y * 0.04,
                Vec3::X,
                Vec3::Z,
                [0., 1.],
                [0., 1.],
                Vec3::Y,
                Earth,
                Vec3::splat(0.18),
            );
            let m = if k.fine { 5 } else { 1 };
            for j in 0..m {
                let w = 1. / m as f32;
                let a = o + Vec3::new(0., -0.015, (j as f32 + 0.5) * w);
                let worn = 0.72 + 0.26 * site.roll(i32::from(x) / 2 * 11 + j, i32::from(z));
                k.beam(
                    a,
                    a + Vec3::X,
                    w - 0.008,
                    0.03,
                    Vec3::Y,
                    Timber,
                    tint * worn,
                );
            }
        } else {
            k.patch(
                o,
                Vec3::X,
                Vec3::Z,
                [0., 1.],
                [0., 1.],
                Vec3::Y,
                s,
                tint * vary,
            );
        }
        if stilts {
            k.patch(
                o - Vec3::Y * 0.05,
                Vec3::X,
                Vec3::Z,
                [0., 1.],
                [0., 1.],
                Vec3::NEG_Y,
                Timber,
                Vec3::splat(0.6),
            );
        }
        // Straw or rushes where people sleep on the ground.
        if f.make == Make::Hut && room == RoomKind::Bedroom && k.fine {
            for j in 0..3 {
                let r = |n: i32| site.roll(i32::from(x) * 13 + j, i32::from(z) * 7 + n);
                let c = o + Vec3::new(r(1), 0.012, r(2));
                let turn = Vec2::from_angle(r(3) * 6.3) * 0.34;
                k.sheet(
                    [3, 2],
                    Vec2::new(0.4, 0.6),
                    |a, b| {
                        let (a, b) = (a * 2. - 1., b * 2. - 1.);
                        c + Vec3::new(
                            turn.x * b - turn.y * a * 0.6,
                            0.03 * (1. - a * a) * (1. - b * b),
                            turn.y * b + turn.x * a * 0.6,
                        )
                    },
                    Thatch,
                    |_, _| Vec3::splat(0.8),
                );
            }
        }
    }
    k.sky = 1.;
}

/// Poles, ledgers and planks along the outside while walls and roof go up.
fn scaffold(k: &mut Kit, site: &Site) {
    let f = &site.f;
    let Some((x0, z0, x1, z1)) = site.bp.indoor_cell_bounds() else {
        return;
    };
    let (s, tint, r) = match f.style.scaffold {
        ScaffoldKind::SteelTubular => (Metal, Vec3::splat(1.1), 0.028),
        _ => (Pole, Vec3::ONE, 0.042),
    };
    let pad = 0.75;
    let (x0, x1) = (f32::from(x0) - pad, f32::from(x1) + 1. + pad);
    let (z0, z1) = (f32::from(z0) - pad, f32::from(z1) + 1. + pad);
    let c = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| Vec3::new(x, 0., z));
    k.due(-1.);
    for side in 0..4 {
        let (a, b) = (c[side], c[(side + 1) % 4]);
        let n = (a.distance(b) / 1.9).ceil() as usize;
        let inward = Vec3::Y.cross(b - a).normalize() * -0.42;
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            let top = p + Vec3::Y * (f.plate + 0.7 + 0.3 * site.roll(i as i32, side as i32));
            let foot = p.with_y(site.land.at(p.x, p.z) - 0.2);
            k.rod(foot, top, [r * 1.1, r * 0.9], 6, s, tint);
        }
        for h in [f.floor + 1.0, f.plate - 0.1] {
            let up = Vec3::Y * h;
            let past = (b - a).normalize() * 0.18;
            k.rod(a + up - past, b + up + past, [r, r * 0.9], 6, s, tint);
            for j in 0..2 {
                let off = inward * (0.35 + 0.55 * j as f32) + up + Vec3::Y * 0.06;
                k.beam(
                    a + off,
                    b + off,
                    0.20,
                    0.035,
                    Vec3::Y,
                    Timber,
                    Vec3::splat(0.95 + 0.1 * j as f32),
                );
            }
        }
        k.rod(
            a,
            a.lerp(b, 1. / n as f32) + Vec3::Y * f.plate,
            [r * 0.9, r * 0.8],
            6,
            s,
            tint,
        );
    }
}
