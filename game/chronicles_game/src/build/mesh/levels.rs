//! Explicit stepped buildings. Only the outside and the exposed roofs are
//! kept in the street mesh. Detailed upper rooms are built on entry.
use super::*;

/// Adjacent boards share a beam and a continuous texture. Split only at
/// gaps such as a stairwell or courtyard. Kit::fit handles bends later.
pub(super) fn strips(
    f: &Frame,
    hole: impl Fn((i8, i8)) -> bool,
    mut emit: impl FnMut(i8, i8, f32),
) {
    const SIDE: usize = chronicles_build::MAX_GRID as usize;
    let mut rows = [0_u32; SIDE];
    for &(x, z) in f.cells.keys() {
        if (x as usize) < SIDE && (z as usize) < SIDE && !hole((x, z)) {
            rows[z as usize] |= 1 << x;
        }
    }
    for (z, mut row) in rows.into_iter().enumerate() {
        while row != 0 {
            let x = row.trailing_zeros();
            let n = (row >> x).trailing_ones();
            row &= !(((1 << n) - 1) << x);
            emit(x as i8, z as i8, n as f32);
        }
    }
}

pub(super) fn boards(k: &mut Kit, up: &Upper, tint: Vec3) {
    let site = &up.site;
    strips(
        &site.f,
        |c| up.hole(c),
        |x, z, len| {
            let p = Vec3::new(f32::from(x), site.f.floor, f32::from(z));
            if k.bare || !k.fine {
                k.patch(
                    p,
                    Vec3::X,
                    Vec3::Z,
                    [0., len],
                    [0., 1.],
                    Vec3::Y,
                    Timber,
                    tint,
                );
                return;
            }
            for j in 0..5 {
                let a = p + Vec3::new(0., -0.015, 0.1 + 0.2 * j as f32);
                let worn = 0.74 + 0.24 * site.roll(i32::from(x) * 11 + j, i32::from(z) + 50);
                k.beam(
                    a,
                    a + Vec3::X * len,
                    0.194,
                    0.03,
                    Vec3::Y,
                    Timber,
                    tint * worn,
                );
            }
        },
    );
}

#[cfg(test)]
#[test]
fn a_large_floor_keeps_openings_without_one_beam_per_cell() {
    use chronicles_build::{Facing, Fixture, FixtureKind};
    use chronicles_mind::{culture::CultureKey, era::Era};
    let mut bp = Blueprint::blank(
        chronicles_core::GroundPoint { x: 0, z: 0 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        17,
    );
    for x in 0..20 {
        for z in 0..20 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    bp.walls.insert(
        chronicles_build::WallEdge::north(9, 0),
        chronicles_build::WallKind::Doorway,
    );
    bp.add_storey().unwrap();
    let mut up = bp.storey(1);
    let steps = bp.stair.unwrap().cells();
    up.fixtures.push(Fixture {
        cell: (10, 10),
        kind: FixtureKind::Lamp,
        facing: Facing::South,
    });
    let mut count = 0;
    let mut total = 0;
    strips(
        &Frame::new(&up),
        |c| steps.contains(&c),
        |x, z, n| {
            count += 1;
            total += n as i32;
            assert!((x..x + n as i8).all(|i| !steps.contains(&(i, z))));
        },
    );
    assert_eq!(total, 396);
    assert!(count <= 24);
    bp.replace_storey(1, up).unwrap();
    let lights = home::lights(&bp);
    assert_eq!(lights.len(), 1);
    assert!(lights[0].0.y > bp.rise());
}

#[cfg(test)]
#[test]
fn connected_balcony_rails_share_a_single_upright() {
    use chronicles_build::WallEdge;
    use chronicles_mind::{culture::CultureKey, era::Era};
    let mut bp = Blueprint::blank(
        chronicles_core::GroundPoint { x: 0, z: 0 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        17,
    );
    for x in 0..12 {
        for z in 0..12 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    bp.walls
        .insert(WallEdge::south(4, 11), chronicles_build::WallKind::Doorway);
    bp.add_storey().unwrap();
    let mut deck = bp.storey(1);
    for z in 4..8 {
        deck.paint_cell(12, z, RoomKind::Porch);
    }
    deck.connect_decks((12, 4), (12, 7));
    bp.project_storey(1, deck).unwrap();
    let edges = bp.storey(1).rails();
    bp.flip_guards(1, edges).unwrap();
    let vertices = |bp: &Blueprint| {
        let plan = bp.storey(1);
        let site = Site {
            bp: &plan,
            land: &Land::flat(),
            f: Frame::new(&plan),
            seed: bp.seed,
        };
        let mut k = Kit::new(1., false, false);
        k.bare = true;
        walls::balustrade(&mut k, &site);
        k.mesh().count_vertices()
    };
    bp.flip_guards(1, [WallEdge::east(12, 4)]).unwrap();
    let one = vertices(&bp);
    bp.flip_guards(1, [WallEdge::east(12, 7)]).unwrap();
    assert_eq!(vertices(&bp), 2 * one);
    bp.flip_guards(1, [WallEdge::east(12, 7)]).unwrap();
    bp.flip_guards(1, [WallEdge::east(12, 5)]).unwrap();
    let joined = vertices(&bp);
    assert!(one < joined && joined < 2 * one);
}

/// Close the floor below each setback. The upper floor covers the rest.
/// Work directly from the two neighbouring footprints, never their bounds.
pub(super) fn setback(k: &mut Kit, site: &Site, i: usize) {
    if !k.due(0.77) {
        return;
    }
    let bp = site.bp;
    let below = bp.level_cells(i as u8 - 1);
    let above = bp.level_cells(i as u8);
    let height = bp.rise() * (i - 1) as f32;
    k.up = (height, Vec3::ZERO, Vec3::ONE);
    let base = site.f.plate;
    let tint = hue(site.f.style.roof_color, 0.4) * 0.86;
    let skin = match site.f.make {
        Make::Classic => Clay,
        Make::Framed | Make::Daub => Timber,
        _ => Stone,
    };
    for (&(x, z), room) in below {
        if !room.is_indoor() || above.contains_key(&(x, z)) {
            continue;
        }
        let p = Vec3::new(f32::from(x), base, f32::from(z));
        let top = p + Vec3::Y * chronicles_build::storeys::BETWEEN;
        k.patch(
            top,
            Vec3::X,
            Vec3::Z,
            [0., 1.],
            [0., 1.],
            Vec3::Y,
            skin,
            tint,
        );
        if !k.bare {
            k.patch(
                p,
                Vec3::X,
                Vec3::Z,
                [0., 1.],
                [0., 1.],
                Vec3::NEG_Y,
                Timber,
                site.wood(300),
            );
        }
        for (dx, dz) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
            if below.get(&(x + dx, z + dz)).is_some_and(|r| r.is_indoor()) {
                continue;
            }
            let d = Vec3::new(f32::from(dx), 0., f32::from(dz));
            let u = d.cross(Vec3::Y);
            let e = p + Vec3::new(0.5, 0., 0.5) + d * 0.5;
            let mid = e + Vec3::Y * (chronicles_build::storeys::BETWEEN * 0.5);
            let end = u * (0.5 + site.f.half);
            k.beam(
                mid - end,
                mid + end,
                2. * site.f.half,
                chronicles_build::storeys::BETWEEN,
                Vec3::Y,
                skin,
                tint,
            );
        }
    }
}

/// Posts stand on the terrain or on the last occupied floor below.
/// They stay with the ground shell when the upper rooms are loaded.
pub(super) fn supports(k: &mut Kit, site: &Site) {
    draw_posts(k, site, None);
}

fn draw_posts(k: &mut Kit, site: &Site, selected: Option<u8>) {
    if site.bp.upper.is_empty() || !k.due(0.52) {
        return;
    }
    let rise = site.bp.rise();
    site.bp.columns(|(x, z), from, to| {
        if selected.is_some_and(|level| level != to) {
            return;
        }
        let foot = Vec3::new(f32::from(x), site.f.floor, f32::from(z));
        let bearing = foot + Vec3::Y * (rise * f32::from(to));
        if selected.is_some() {
            // A small cap visible from above, only in the floor editor.
            k.block(
                bearing - Vec3::new(0.13, 0., 0.13),
                bearing + Vec3::new(0.13, 0.06, 0.13),
                Stone,
                Vec3::ONE,
            );
        }
        let top = bearing - Vec3::Y * 0.10;
        let bottom = if from == 0 {
            foot.with_y(site.land.at(foot.x, foot.z) - 0.16)
        } else {
            foot + Vec3::Y * (rise * f32::from(from))
        };
        let tone = site.wood(i32::from(x) * 23 + i32::from(z));
        k.beam(bottom, top, 0.20, 0.20, Vec3::X, Timber, tone);
        if !k.bare {
            k.beam(
                bottom,
                bottom + Vec3::Y * 0.42,
                0.32,
                0.32,
                Vec3::X,
                Stone,
                Vec3::ONE,
            );
            k.beam(top - Vec3::Y * 0.18, top, 0.34, 0.34, Vec3::X, Timber, tone);
        }
    });
}

pub(super) fn cover(k: &mut Kit, site: &Site) {
    if !site.bp.cells.values().any(|r| *r == RoomKind::Porch) {
        roof::raise(k, site);
        return;
    }
    // Keep the upper deck open to the sky.
    let mut plan = site.bp.clone();
    plan.cells.retain(|_, r| r.is_indoor());
    plan.prune_orphaned_walls();
    if !plan.cells.is_empty() {
        roof::raise(
            k,
            &Site {
                bp: &plan,
                f: Frame::new(&plan),
                land: site.land,
                seed: site.seed,
            },
        );
    }
}

pub(super) fn deck(k: &mut Kit, site: &Site, street: bool) {
    if !site.bp.upper_view() || !site.f.cells.values().any(|r| *r == RoomKind::Porch) {
        return;
    }
    if street && k.due(0.6) {
        strips(
            &site.f,
            |c| site.f.cells[&c].is_indoor(),
            |x, z, len| {
                let p = Vec3::new(f32::from(x), site.f.floor, f32::from(z));
                k.patch(
                    p,
                    Vec3::X,
                    Vec3::Z,
                    [0., len],
                    [0., 1.],
                    Vec3::Y,
                    Timber,
                    site.wood(300),
                );
            },
        );
    }
    walls::balustrade(k, site);
    if !k.bare && site.bp.fixtures.iter().any(|item| item.kind.is_exterior()) {
        home::outside(k, &mut Kit::new(0., false, false), site);
    }
}

pub(super) fn exterior(k: &mut Kit, site: &Site) {
    let bp = site.bp;
    for i in 1..usize::from(bp.floors) {
        setback(k, site, i);
        let plan = bp.storey(i as u8);
        let up = Upper::new(site, &plan);
        up.raise(k, site, i);
        deck(k, &up.site, true);
        if i + 1 == usize::from(bp.floors) {
            cover(k, &up.site);
        }
    }
}

/// Draw just the working floor and the surface that can support additions.
/// Construction geometry for hidden storeys is never requested on hover.
pub(in crate::build) fn cutaway(bp: &Blueprint, land: &Land, level: u8) -> BuildingMeshes {
    let site = Site {
        bp,
        land,
        f: Frame::new(bp),
        seed: bp.seed,
    };
    let mut k = Kit::new(1., false, true);
    let mut hidden = Kit::new(0., false, false);
    if level == 0 {
        ground(&mut k, &site);
        supports(&mut k, &site);
        floors(&mut k, &site);
        walls::raise(&mut k, &site);
        walls::steps(&mut k, &site);
        if let Some(f) = bp.flight() {
            aloft::stairs(&mut k, &site, &f, false);
        }
        home::outside(&mut k, &mut hidden, &site);
        k.fit(bp);
        home::furnish(&mut k, &site);
    } else {
        let i = usize::from(level);
        let plan = bp.storey(level);
        let up = Upper::new(&site, &plan);
        draw_posts(&mut k, &site, Some(level));
        setback(&mut k, &site, i);
        up.raise(&mut k, &site, i);
        up.boards(&mut k, &site, i);
        deck(&mut k, &up.site, false);
        up.access(&mut k, &site, bp.flight_from(level));
        k.fit(bp);
        home::furnish(&mut k, &up.site);
    }
    BuildingMeshes {
        shell: k.mesh(),
        roof: hidden.mesh(),
    }
}
