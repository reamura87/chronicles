//! Code-only 3D architectural mesh generator and era-adapted construction
//! animator. Produces two meshes per building:
//! - `shell`: foundation, floors, walls, doors, windows, interior furniture,
//!   exterior fixtures, and temporary construction scaffolding.
//! - `roof`: trusses, roof slopes/tiles/thatch/slab, and chimney — kept on its
//!   own child entity so roof cutaway reveals the furnished interior whenever
//!   the player enters or inspects the building.
//!
//! Zero external images, textures, or models: every surface is synthesized in
//! code via `landscape::Batch`.

use crate::landscape::Batch;
use bevy::prelude::*;
use chronicles_build::{
    ArchitecturalStyle, Blueprint, BuildingRecord, Fixture, FixtureKind, FoundationKind,
    RoofProfile, RoomKind, ScaffoldKind, WallAxis, WallEdge, WallKind, mix, style_for,
};

pub struct BuildingMeshes {
    pub shell: Mesh,
    pub roof: Mesh,
}

fn vec3(c: [f32; 3]) -> Vec3 {
    Vec3::from_array(c)
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// Oriented solid box with subtle top/bottom shading matching `hamlet.rs`.
fn box_rot(out: &mut Batch, center: Vec3, size: Vec3, rot: Quat, color: Vec3) {
    if size.x <= 0.002 || size.y <= 0.002 || size.z <= 0.002 {
        return;
    }
    for (n, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ] {
        for sign in [-1.0_f32, 1.0] {
            let normal = rot * (sign * n);
            let shade = 0.88 + 0.12 * normal.y.clamp(-1.0, 1.0) * 0.5 + 0.06;
            for (a, b) in [
                (-1.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (-1.0, -1.0),
                (1.0, 1.0),
                (-1.0, 1.0),
            ] {
                let p = center + rot * ((sign * n + sign * a * u + b * v) * size * 0.5);
                out.vertex(p, normal, color * (shade * (0.96 + 0.04 * b)));
            }
        }
    }
}

fn box_axis(out: &mut Batch, center: Vec3, size: Vec3, color: Vec3) {
    box_rot(out, center, size, Quat::IDENTITY, color);
}

/// Build the full `shell` and `roof` meshes for a building at its current
/// construction progress (`0.0..=1.0`). Local coordinates place cell `(0, 0)`
/// corner at `(0, 0, 0)` and ground anchor at `y = 0`.
pub fn build_meshes(record: &BuildingRecord) -> BuildingMeshes {
    let bp = &record.blueprint;
    let style = style_for(bp.era, bp.culture);
    let w = record.weights();

    let mut shell = Batch::default();
    let mut roof = Batch::default();

    if w.stakes > 0.001 {
        draw_stakes(&mut shell, bp, w.stakes, style.scaffold);
    }
    if w.foundation > 0.001 {
        draw_foundation_and_floors(&mut shell, bp, &style, w.foundation);
    }
    if w.scaffold > 0.001 {
        draw_scaffolding(&mut shell, bp, &style, w.scaffold);
    }
    if w.frame > 0.001 {
        draw_frame(&mut shell, bp, &style, w.frame);
    }
    if w.walls > 0.001 {
        draw_walls(&mut shell, bp, &style, w.walls, w.openings);
    }
    if w.roof_frame > 0.001 || w.roof_cover > 0.001 {
        draw_roof(&mut roof, bp, &style, w.roof_frame, w.roof_cover);
    }
    if w.interior > 0.001 {
        draw_interior_fixtures(&mut shell, bp, &style, w.interior);
    }
    if w.exterior > 0.001 {
        draw_exterior_fixtures(&mut shell, bp, &style, w.exterior);
    }

    // Ensure Bevy never receives an empty mesh (which can skip bounds updates).
    if shell.vertex_count() == 0 {
        box_axis(&mut shell, Vec3::new(0.5, -0.5, 0.5), Vec3::splat(0.02), Vec3::splat(0.4));
    }
    if roof.vertex_count() == 0 {
        box_axis(&mut roof, Vec3::new(0.5, -0.5, 0.5), Vec3::splat(0.02), Vec3::splat(0.4));
    }

    shell.weld();
    roof.weld();
    BuildingMeshes {
        shell: shell.mesh(),
        roof: roof.mesh(),
    }
}

/// Translucent blue-paper 3D preview ghost shown on the terrain during Blueprint Mode.
pub fn build_ghost(bp: &Blueprint, valid: bool) -> Mesh {
    let style = style_for(bp.era, bp.culture);
    let mut out = Batch::default();
    let floor_c = if valid {
        Vec3::new(0.18, 0.58, 0.92)
    } else {
        Vec3::new(0.88, 0.22, 0.20)
    };
    let wall_c = if valid {
        Vec3::new(0.46, 0.82, 1.0)
    } else {
        Vec3::new(1.0, 0.36, 0.32)
    };
    let door_c = Vec3::new(0.35, 0.96, 0.62);

    let fy = style.floor_height.max(0.15);
    for (&(x, z), &room) in &bp.cells {
        let tint = match room {
            RoomKind::Hall => floor_c * 1.05,
            RoomKind::Bedroom => floor_c * Vec3::new(0.95, 0.85, 1.1),
            RoomKind::Kitchen => floor_c * Vec3::new(1.15, 0.92, 0.8),
            RoomKind::Study => floor_c * Vec3::new(0.82, 1.08, 1.05),
            RoomKind::Storage => floor_c * 0.85,
            RoomKind::Porch => floor_c * 0.72,
        };
        box_axis(
            &mut out,
            Vec3::new(f32::from(x) + 0.5, fy * 0.5, f32::from(z) + 0.5),
            Vec3::new(0.94, fy.max(0.12), 0.94),
            tint,
        );
    }

    for (&edge, &kind) in &bp.walls {
        let h = style.wall_height;
        let (cx, cz, sx, sz) = match edge.axis {
            WallAxis::Horizontal => (f32::from(edge.x) + 0.5, f32::from(edge.z), 0.96, 0.10),
            WallAxis::Vertical => (f32::from(edge.x), f32::from(edge.z) + 0.5, 0.10, 0.96),
        };
        match kind {
            WallKind::Solid => {
                box_axis(&mut out, Vec3::new(cx, fy + h * 0.5, cz), Vec3::new(sx, h, sz), wall_c);
            }
            WallKind::Window => {
                box_axis(&mut out, Vec3::new(cx, fy + 0.45, cz), Vec3::new(sx, 0.9, sz), wall_c);
                box_axis(
                    &mut out,
                    Vec3::new(cx, fy + 1.9 + (h - 1.9) * 0.5, cz),
                    Vec3::new(sx, (h - 1.9).max(0.2), sz),
                    wall_c,
                );
            }
            WallKind::Doorway | WallKind::Arch => {
                // Highlight the passable doorway threshold and lintel in green.
                box_axis(
                    &mut out,
                    Vec3::new(cx, fy + 2.08 + (h - 2.08) * 0.5, cz),
                    Vec3::new(sx, (h - 2.08).max(0.16), sz),
                    door_c,
                );
                box_axis(
                    &mut out,
                    Vec3::new(cx, fy + 0.04, cz),
                    Vec3::new(sx.max(0.22), 0.08, sz.max(0.22)),
                    door_c,
                );
            }
        }
    }

    if out.vertex_count() == 0 {
        box_axis(&mut out, Vec3::new(2.0, 0.1, 2.0), Vec3::new(4.0, 0.1, 4.0), floor_c);
    }
    out.weld();
    out.mesh()
}

fn draw_stakes(out: &mut Batch, bp: &Blueprint, t: f32, scaffold: ScaffoldKind) {
    let Some((min_x, min_z, max_x, max_z)) = footprint_cells(bp) else {
        return;
    };
    let h = 0.65 * ease_out(t);
    let stake_c = match scaffold {
        ScaffoldKind::SteelTubular => Vec3::new(0.88, 0.45, 0.12),
        _ => Vec3::new(0.45, 0.31, 0.16),
    };
    let line_c = match scaffold {
        ScaffoldKind::SteelTubular => Vec3::new(0.95, 0.84, 0.18),
        _ => Vec3::new(0.86, 0.82, 0.72),
    };
    let x0 = f32::from(min_x) - 0.35;
    let x1 = f32::from(max_x + 1) + 0.35;
    let z0 = f32::from(min_z) - 0.35;
    let z1 = f32::from(max_z + 1) + 0.35;
    for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
        box_axis(out, Vec3::new(x, h * 0.5 - 0.1, z), Vec3::new(0.08, h + 0.2, 0.08), stake_c);
    }
    let y_line = h * 0.72;
    box_axis(out, Vec3::new((x0 + x1) * 0.5, y_line, z0), Vec3::new(x1 - x0, 0.025, 0.025), line_c);
    box_axis(out, Vec3::new((x0 + x1) * 0.5, y_line, z1), Vec3::new(x1 - x0, 0.025, 0.025), line_c);
    box_axis(out, Vec3::new(x0, y_line, (z0 + z1) * 0.5), Vec3::new(0.025, 0.025, z1 - z0), line_c);
    box_axis(out, Vec3::new(x1, y_line, (z0 + z1) * 0.5), Vec3::new(0.025, 0.025, z1 - z0), line_c);
}

fn draw_foundation_and_floors(
    out: &mut Batch,
    bp: &Blueprint,
    style: &ArchitecturalStyle,
    t: f32,
) {
    let f_color = vec3(style.foundation_color);
    let fl_color = vec3(style.floor_color);
    let frame_c = vec3(style.frame_color);
    let fh = style.floor_height;
    let cells: Vec<((i8, i8), RoomKind)> = bp.cells.iter().map(|(&c, &k)| (c, k)).collect();
    let count = cells.len().max(1) as f32;

    for (idx, ((gx, gz), room)) in cells.into_iter().enumerate() {
        let local = ((t * 1.45) - (idx as f32 / count) * 0.45).clamp(0.0, 1.0);
        if local <= 0.001 {
            continue;
        }
        let rise = ease_out(local);
        let cx = f32::from(gx) + 0.5;
        let cz = f32::from(gz) + 0.5;
        let h_now = fh * rise;

        // Extend below y = 0 so slopes never leave floating corners.
        let skirt = 2.05;
        match style.foundation {
            FoundationKind::Stilts => {
                // Four corner pilings + cross braces + timber deck.
                for (dx, dz) in [(-0.42, -0.42), (0.42, -0.42), (-0.42, 0.42), (0.42, 0.42)] {
                    let post_h = skirt + h_now;
                    box_axis(
                        out,
                        Vec3::new(cx + dx, (h_now - skirt) * 0.5, cz + dz),
                        Vec3::new(0.13, post_h, 0.13),
                        frame_c * (0.85 + 0.2 * mix(bp.seed, i64::from(gx), i64::from(gz), 3)),
                    );
                }
                // Cross joists
                box_axis(
                    out,
                    Vec3::new(cx, h_now - 0.08, cz),
                    Vec3::new(1.0, 0.10, 0.12),
                    frame_c,
                );
                box_axis(
                    out,
                    Vec3::new(cx, h_now - 0.08, cz),
                    Vec3::new(0.12, 0.10, 1.0),
                    frame_c,
                );
            }
            FoundationKind::EarthRing => {
                box_axis(
                    out,
                    Vec3::new(cx, (h_now - skirt) * 0.5, cz),
                    Vec3::new(1.04, skirt + h_now, 1.04),
                    f_color * (0.90 + 0.14 * mix(bp.seed, i64::from(gx), i64::from(gz), 5)),
                );
                // Perimeter fieldstones on outer edges
                for (dx, dz) in [(-0.46, 0.0), (0.46, 0.0), (0.0, -0.46), (0.0, 0.46)] {
                    let s = 0.22 + 0.08 * mix(bp.seed, i64::from(gx) * 3 + dx as i64, i64::from(gz), 9);
                    box_axis(
                        out,
                        Vec3::new(cx + dx, h_now * 0.5, cz + dz),
                        Vec3::new(s, h_now * 0.85 + 0.08, s),
                        f_color * 0.82,
                    );
                }
            }
            FoundationKind::StonePlinth | FoundationKind::BrickFooting => {
                let tint = 0.88 + 0.18 * mix(bp.seed, i64::from(gx), i64::from(gz), 7);
                box_axis(
                    out,
                    Vec3::new(cx, (h_now - skirt) * 0.5, cz),
                    Vec3::new(1.02, skirt + h_now, 1.02),
                    f_color * tint,
                );
                // Decorative masonry bevel band near the floor line.
                if rise > 0.6 {
                    box_axis(
                        out,
                        Vec3::new(cx, h_now - 0.05, cz),
                        Vec3::new(1.06, 0.09, 1.06),
                        f_color * 1.08,
                    );
                }
            }
            FoundationKind::ConcreteSlab => {
                box_axis(
                    out,
                    Vec3::new(cx, (h_now - skirt) * 0.5, cz),
                    Vec3::new(1.04, skirt + h_now, 1.04),
                    f_color,
                );
                // Exposed vertical steel rebar rods while concrete slab is still pouring.
                if t < 0.98 {
                    let rebar = Vec3::new(0.42, 0.26, 0.20);
                    for (dx, dz) in [(-0.38, -0.38), (0.38, 0.38)] {
                        box_axis(
                            out,
                            Vec3::new(cx + dx, h_now + 0.28, cz + dz),
                            Vec3::new(0.03, 0.56, 0.03),
                            rebar,
                        );
                    }
                }
            }
        }

        // Interior/porch floor slab (1 welded box per cell for lean triangle count).
        if rise > 0.55 {
            let prehistoric = style.era == chronicles_mind::era::Era::Paleolithic;
            let room_tint = if prehistoric {
                match room {
                    RoomKind::Kitchen => fl_color * Vec3::new(0.76, 0.72, 0.68), // ash-dusted earth
                    RoomKind::Bedroom => fl_color * Vec3::new(1.06, 0.96, 0.82), // dry grass/soil
                    _ => fl_color * 0.94,
                }
            } else {
                match room {
                    RoomKind::Hall => fl_color,
                    RoomKind::Bedroom => fl_color * Vec3::new(1.06, 0.98, 0.92),
                    RoomKind::Kitchen => fl_color * Vec3::new(0.86, 0.84, 0.82),
                    RoomKind::Study => fl_color * Vec3::new(0.95, 0.92, 1.02),
                    RoomKind::Storage => fl_color * 0.80,
                    RoomKind::Porch => frame_c * 1.15,
                }
            };
            let vary = 0.94 + 0.12 * mix(bp.seed, i64::from(gx) * 5, i64::from(gz), 11);
            box_axis(
                out,
                Vec3::new(cx, h_now + 0.015, cz),
                Vec3::new(if prehistoric { 1.04 } else { 0.98 }, if prehistoric { 0.06 } else { 0.04 }, if prehistoric { 1.04 } else { 0.98 }),
                room_tint * vary,
            );
            if prehistoric {
                // Scatter irregular fieldstones along the perimeter of exterior cells.
                for (dx, dz, salt) in [(-0.48_f32, 0.0_f32, 19_i64), (0.48, 0.0, 23), (0.0, -0.48, 29), (0.0, 0.48, 31)] {
                    let nx = gx + dx.round() as i8;
                    let nz = gz + dz.round() as i8;
                    if bp.cells.contains_key(&(nx, nz)) {
                        continue;
                    }
                    let j = mix(bp.seed, i64::from(gx) * 11 + salt, i64::from(gz), 37);
                    let w = 0.28 + 0.18 * j;
                    let h = 0.16 + 0.12 * (1.0 - j);
                    let stone_c = f_color * (0.72 + 0.30 * j);
                    box_rot(
                        out,
                        Vec3::new(cx + dx * 0.96, h * 0.42, cz + dz * 0.96),
                        Vec3::new(w, h, 0.24 + 0.12 * j),
                        Quat::from_rotation_y((j - 0.5) * 0.9),
                        stone_c,
                    );
                }
            }
        }
    }
}

fn draw_scaffolding(out: &mut Batch, bp: &Blueprint, style: &ArchitecturalStyle, t: f32) {
    let Some((min_x, min_z, max_x, max_z)) = bp.indoor_cell_bounds() else {
        return;
    };
    let h = (style.floor_height + style.wall_height + 0.45) * ease_out(t);
    let pad = 0.58;
    let x0 = f32::from(min_x) - pad;
    let x1 = f32::from(max_x + 1) + pad;
    let z0 = f32::from(min_z) - pad;
    let z1 = f32::from(max_z + 1) + pad;

    let (pole_c, deck_c, thick) = match style.scaffold {
        ScaffoldKind::SaplingPoles => (Vec3::new(0.38, 0.27, 0.14), Vec3::new(0.48, 0.36, 0.20), 0.055),
        ScaffoldKind::TimberPoles => (Vec3::new(0.55, 0.45, 0.22), Vec3::new(0.45, 0.32, 0.16), 0.065),
        ScaffoldKind::TimberPlanks => (Vec3::new(0.42, 0.27, 0.13), Vec3::new(0.62, 0.46, 0.26), 0.08),
        ScaffoldKind::SteelTubular => (Vec3::new(0.62, 0.65, 0.69), Vec3::new(0.88, 0.66, 0.14), 0.055),
    };

    // Vertical standards along the four sides every ~2m.
    let mut xs = Vec::new();
    let mut x = x0;
    while x < x1 - 0.4 {
        xs.push(x);
        x += 2.0;
    }
    xs.push(x1);

    let mut zs = Vec::new();
    let mut z = z0;
    while z < z1 - 0.4 {
        zs.push(z);
        z += 2.0;
    }
    zs.push(z1);

    for &px in &xs {
        for pz in [z0, z1] {
            box_axis(out, Vec3::new(px, h * 0.5, pz), Vec3::new(thick, h, thick), pole_c);
        }
    }
    for &pz in &zs {
        for px in [x0, x1] {
            box_axis(out, Vec3::new(px, h * 0.5, pz), Vec3::new(thick, h, thick), pole_c);
        }
    }

    // Horizontal ledger bars and working plank catwalks at mid & upper levels.
    for frac in [0.48_f32, 0.88] {
        let y = h * frac;
        if y < 0.4 {
            continue;
        }
        box_axis(out, Vec3::new((x0 + x1) * 0.5, y, z0), Vec3::new(x1 - x0, thick, 0.24), deck_c);
        box_axis(out, Vec3::new((x0 + x1) * 0.5, y, z1), Vec3::new(x1 - x0, thick, 0.24), deck_c);
        box_axis(out, Vec3::new(x0, y, (z0 + z1) * 0.5), Vec3::new(0.24, thick, z1 - z0), deck_c);
        box_axis(out, Vec3::new(x1, y, (z0 + z1) * 0.5), Vec3::new(0.24, thick, z1 - z0), deck_c);

        // Modern steel scaffolding gets safety railings above each deck.
        if style.scaffold == ScaffoldKind::SteelTubular {
            let ry = y + 0.45;
            let rail = Vec3::new(0.92, 0.72, 0.14);
            box_axis(out, Vec3::new((x0 + x1) * 0.5, ry, z0), Vec3::new(x1 - x0, 0.04, 0.04), rail);
            box_axis(out, Vec3::new((x0 + x1) * 0.5, ry, z1), Vec3::new(x1 - x0, 0.04, 0.04), rail);
        }
    }
}

fn draw_frame(out: &mut Batch, bp: &Blueprint, style: &ArchitecturalStyle, t: f32) {
    let fy = style.floor_height;
    let wh = style.wall_height;
    let frame_c = vec3(style.frame_color);

    // Collect every structural grid vertex touching at least one wall or porch cell.
    let mut posts: Vec<(i8, i8)> = Vec::new();
    for edge in bp.walls.keys() {
        let (a, b) = match edge.axis {
            WallAxis::Horizontal => ((edge.x, edge.z), (edge.x + 1, edge.z)),
            WallAxis::Vertical => ((edge.x, edge.z), (edge.x, edge.z + 1)),
        };
        posts.push(a);
        posts.push(b);
    }
    // Also add porch outer corner columns.
    for (&(x, z), &kind) in &bp.cells {
        if kind == RoomKind::Porch {
            posts.extend([(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]);
        }
    }
    posts.sort();
    posts.dedup();

    let prehistoric = style.era == chronicles_mind::era::Era::Paleolithic;
    let count = posts.len().max(1) as f32;
    let post_w = (style.wall_thickness * 0.62).max(0.11);
    let bounds = bp.indoor_cell_bounds();
    for (idx, (vx, vz)) in posts.into_iter().enumerate() {
        let local = ((t * 1.65) - (idx as f32 / count) * 0.65).clamp(0.0, 1.0);
        if local <= 0.001 {
            continue;
        }
        let h = wh * ease_out(local);
        if prehistoric {
            let (cx, cz) = bounds.map_or((2.0, 2.0), |(x0, z0, x1, z1)| {
                ((f32::from(x0 + x1 + 1)) * 0.5, (f32::from(z0 + z1 + 1)) * 0.5)
            });
            let to_c = Vec2::new(cx - f32::from(vx), cz - f32::from(vz)).normalize_or_zero();
            let lean = Quat::from_rotation_x(-to_c.y * 0.11) * Quat::from_rotation_z(to_c.x * 0.11);
            let p_mid = Vec3::new(
                f32::from(vx) + to_c.x * 0.08 * ease_out(local),
                fy + h * 0.5,
                f32::from(vz) + to_c.y * 0.08 * ease_out(local),
            );
            box_rot(out, p_mid, Vec3::new(0.10, h + 0.08, 0.10), lean, frame_c * (0.85 + 0.20 * mix(bp.seed, i64::from(vx), i64::from(vz), 47)));
            // Dark rawhide lashing band near top of sapling post.
            if local > 0.78 {
                box_axis(out, p_mid + Vec3::new(0.0, h * 0.40, 0.0), Vec3::new(0.135, 0.075, 0.135), Vec3::new(0.20, 0.13, 0.08));
            }
        } else {
            box_axis(
                out,
                Vec3::new(f32::from(vx), fy + h * 0.5, f32::from(vz)),
                Vec3::new(post_w, h, post_w),
                frame_c,
            );
        }
    }

    // Top plate ring beams appear in the second half of Framing.
    let beam_t = ((t - 0.55) / 0.45).clamp(0.0, 1.0);
    if beam_t > 0.001 {
        let edges: Vec<WallEdge> = bp.walls.keys().copied().collect();
        let ecount = edges.len().max(1) as f32;
        for (idx, edge) in edges.into_iter().enumerate() {
            let local = ((beam_t * 1.5) - (idx as f32 / ecount) * 0.5).clamp(0.0, 1.0);
            if local <= 0.001 {
                continue;
            }
            let len = ease_out(local);
            let (cx, cz, sx, sz) = match edge.axis {
                WallAxis::Horizontal => (
                    f32::from(edge.x) + 0.5 * len,
                    f32::from(edge.z),
                    len,
                    post_w * 1.05,
                ),
                WallAxis::Vertical => (
                    f32::from(edge.x),
                    f32::from(edge.z) + 0.5 * len,
                    post_w * 1.05,
                    len,
                ),
            };
            box_axis(
                out,
                Vec3::new(cx, fy + wh - 0.07, cz),
                Vec3::new(sx, 0.14, sz),
                frame_c,
            );
        }
    }
}

fn draw_walls(
    out: &mut Batch,
    bp: &Blueprint,
    style: &ArchitecturalStyle,
    t_walls: f32,
    t_openings: f32,
) {
    let fy = style.floor_height;
    let wh = style.wall_height;
    let th = style.wall_thickness;
    let wall_c = vec3(style.wall_color);
    let accent_c = vec3(style.wall_accent);
    let frame_c = vec3(style.frame_color);
    let trim_c = vec3(style.trim_color);
    let glass_c = vec3(style.glass_color);

    let edges: Vec<(WallEdge, WallKind)> = bp.walls.iter().map(|(&e, &k)| (e, k)).collect();
    let count = edges.len().max(1) as f32;

    for (idx, (edge, kind)) in edges.into_iter().enumerate() {
        let local = ((t_walls * 1.45) - (idx as f32 / count) * 0.45).clamp(0.0, 1.0);
        if local <= 0.001 {
            continue;
        }
        let h_now = wh * ease_out(local);
        let vary = 0.95 + 0.09 * mix(bp.seed, i64::from(edge.x) * 7 + edge.axis as i64, i64::from(edge.z), 23);
        let c_wall = wall_c * vary;
        let is_horiz = edge.axis == WallAxis::Horizontal;
        let (cx, cz) = if is_horiz {
            (f32::from(edge.x) + 0.5, f32::from(edge.z))
        } else {
            (f32::from(edge.x), f32::from(edge.z) + 0.5)
        };
        let rot = if is_horiz {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
        };
        let place = |out: &mut Batch, local_p: Vec3, size: Vec3, color: Vec3| {
            let world_p = Vec3::new(cx, fy, cz) + rot * local_p;
            box_rot(out, world_p, size, rot, color);
        };

        let prehistoric = style.era == chronicles_mind::era::Era::Paleolithic;
        match kind {
            WallKind::Solid => {
                if prehistoric {
                    // Patched animal-hide & woven reed/bark wattle wall bound with sapling stakes & sinew lashings.
                    let hide_a = c_wall * (0.92 + 0.18 * mix(bp.seed, i64::from(edge.x) * 3, i64::from(edge.z), 61));
                    let hide_b = accent_c * (0.86 + 0.24 * mix(bp.seed, i64::from(edge.x), i64::from(edge.z) * 5, 67));
                    let lash = Vec3::new(0.18, 0.12, 0.07);
                    // Lower woven reed/bark base course
                    let base_h = h_now.min(0.62);
                    place(out, Vec3::new(0.0, base_h * 0.5, 0.0), Vec3::new(0.98, base_h, th + 0.02), hide_b);
                    // Upper stretched stitched animal-hide panel
                    if h_now > 0.55 {
                        let up_h = h_now - 0.55;
                        place(out, Vec3::new(0.0, 0.55 + up_h * 0.5, 0.0), Vec3::new(0.97, up_h, th * 0.90), hide_a);
                        // Slight overlapping hide patch for organic prehistoric texture
                        let px = (mix(bp.seed, i64::from(edge.x), i64::from(edge.z), 71) - 0.5) * 0.34;
                        let ph = (up_h * 0.55).max(0.18);
                        place(out, Vec3::new(px, 0.55 + up_h * 0.48, th * 0.46), Vec3::new(0.42, ph, 0.03), hide_b * 1.08);
                    }
                    // Vertical sapling ribs & horizontal rawhide binding cords
                    for sx in [-0.32_f32, 0.0, 0.32] {
                        place(out, Vec3::new(sx, h_now * 0.5, 0.0), Vec3::new(0.065, h_now, th + 0.045), frame_c * 0.92);
                    }
                    for ry in [0.62_f32, 1.32] {
                        if h_now > ry {
                            place(out, Vec3::new(0.0, ry, 0.0), Vec3::new(1.0, 0.05, th + 0.06), lash);
                        }
                    }
                } else if style.log_courses {
                    let courses = 8;
                    let ch = wh / courses as f32;
                    for c in 0..courses {
                        let y0 = c as f32 * ch;
                        if y0 >= h_now {
                            break;
                        }
                        let ch_now = (h_now - y0).min(ch * 0.90);
                        let lt = 0.88 + 0.20 * mix(bp.seed, c as i64, i64::from(edge.x + edge.z), 31);
                        place(out, Vec3::new(0.0, y0 + ch_now * 0.5, 0.0), Vec3::new(1.06, ch_now, th), c_wall * lt);
                    }
                } else {
                    place(out, Vec3::new(0.0, h_now * 0.5, 0.0), Vec3::new(0.96, h_now, th), c_wall);
                    // Baseboard / wainscoting accent strip
                    let dado = h_now.min(0.45);
                    place(out, Vec3::new(0.0, dado * 0.5, 0.0), Vec3::new(0.97, dado, th + 0.025), accent_c);
                    if style.half_timbered && h_now > 1.2 {
                        place(out, Vec3::new(0.0, wh * 0.52, 0.0), Vec3::new(0.98, 0.09, th + 0.03), frame_c);
                        let brace = Quat::from_rotation_z(0.68);
                        let world_p = Vec3::new(cx, fy + wh * 0.74, cz);
                        box_rot(out, world_p, Vec3::new(0.075, 0.92, th + 0.025), rot * brace, frame_c);
                    }
                }
            }
            WallKind::Window => {
                let sill = 0.90_f32;
                let head = 1.92_f32;
                // Lower wall up to sill
                let low_h = h_now.min(sill);
                place(out, Vec3::new(0.0, low_h * 0.5, 0.0), Vec3::new(0.96, low_h, th), c_wall);
                // Side piers flanking the window (0.14m on each side -> 0.72m wide opening)
                if h_now > sill {
                    let mid_h = (h_now.min(head) - sill).max(0.0);
                    for s in [-0.43_f32, 0.43] {
                        place(out, Vec3::new(s, sill + mid_h * 0.5, 0.0), Vec3::new(0.14, mid_h, th), c_wall);
                    }
                }
                // Upper wall above window lintel
                if h_now > head {
                    let top_h = h_now - head;
                    place(out, Vec3::new(0.0, head + top_h * 0.5, 0.0), Vec3::new(0.96, top_h, th), c_wall);
                }
                // Window frame, mullions, glass or wooden shutters
                if t_openings > 0.05 && h_now >= head {
                    let ot = ease_out(t_openings);
                    place(out, Vec3::new(0.0, sill + 0.03, 0.0), Vec3::new(0.80, 0.07, th + 0.07), trim_c);
                    place(out, Vec3::new(0.0, head - 0.03, 0.0), Vec3::new(0.80, 0.07, th + 0.05), trim_c);
                    for s in [-0.36_f32, 0.36] {
                        place(out, Vec3::new(s, (sill + head) * 0.5, 0.0), Vec3::new(0.06, (head - sill) * ot, th + 0.04), trim_c);
                    }
                    // Mullion crossbars
                    place(out, Vec3::new(0.0, (sill + head) * 0.5, 0.0), Vec3::new(0.04, (head - sill) * ot, 0.05), trim_c);
                    place(out, Vec3::new(0.0, (sill + head) * 0.5, 0.0), Vec3::new(0.72 * ot, 0.04, 0.05), trim_c);
                    if style.glass_windows {
                        // Subtle recessed architectural pane
                        place(out, Vec3::new(0.0, (sill + head) * 0.5, 0.0), Vec3::new(0.68 * ot, (head - sill - 0.1) * ot, 0.025), glass_c);
                    } else {
                        // Open wooden shutters flanking the exterior
                        for s in [-0.46_f32, 0.46] {
                            place(out, Vec3::new(s, (sill + head) * 0.5, th * 0.62), Vec3::new(0.20 * ot, (head - sill - 0.08) * ot, 0.035), trim_c * 1.25);
                        }
                    }
                }
            }
            WallKind::Doorway => {
                let door_h = 2.08_f32.min(wh - 0.12);
                if prehistoric {
                    // Rough forked timber/bone entrance posts + arched branch lintel + draped hide flap tied aside.
                    let jamb_h = h_now.min(door_h);
                    for s in [-0.45_f32, 0.45] {
                        place(out, Vec3::new(s, jamb_h * 0.5, 0.0), Vec3::new(0.11, jamb_h, th + 0.06), frame_c);
                    }
                    if h_now > door_h - 0.25 {
                        place(out, Vec3::new(0.0, door_h - 0.06, 0.0), Vec3::new(1.02, 0.11, th + 0.07), frame_c * 0.92);
                        place(out, Vec3::new(0.0, door_h + (h_now - door_h).max(0.08) * 0.5, 0.0), Vec3::new(0.98, (h_now - door_h).max(0.08), th), c_wall);
                    }
                    // Tied-back animal-hide curtain flap on the left jamb (keeps 0.80 m doorway completely open!).
                    if t_openings > 0.1 {
                        let ot = ease_out(t_openings);
                        let flap_c = vec3(style.fabric_color) * 0.95;
                        place(out, Vec3::new(-0.34, door_h * 0.56, th * 0.62), Vec3::new(0.24 * ot, door_h * 0.72, 0.045), flap_c);
                        place(out, Vec3::new(-0.35, door_h * 0.52, th * 0.65), Vec3::new(0.26 * ot, 0.06, 0.055), Vec3::new(0.18, 0.12, 0.07));
                    }
                } else {
                    // Side jambs at the edges (keep middle 0.80m completely open to walk through!)
                    let jamb_h = h_now.min(door_h);
                    for s in [-0.45_f32, 0.45] {
                        place(out, Vec3::new(s, jamb_h * 0.5, 0.0), Vec3::new(0.10, jamb_h, th + 0.03), trim_c);
                    }
                    // Lintel wall above doorway
                    if h_now > door_h {
                        let top_h = h_now - door_h;
                        place(out, Vec3::new(0.0, door_h + top_h * 0.5, 0.0), Vec3::new(0.96, top_h, th), c_wall);
                        place(out, Vec3::new(0.0, door_h + 0.04, 0.0), Vec3::new(0.96, 0.09, th + 0.05), trim_c);
                    }
                    // Hinged door leaf swung open inside so the doorway looks alive and clearly passable.
                    if t_openings > 0.1 {
                        let ot = ease_out(t_openings);
                        let swing = Quat::from_rotation_y(-1.32);
                        let hinge = Vec3::new(cx, fy, cz) + rot * Vec3::new(-0.39, 0.0, 0.0);
                        let leaf_center = hinge + (rot * swing) * Vec3::new(0.38 * ot, door_h * 0.49, 0.0);
                        box_rot(
                            out,
                            leaf_center,
                            Vec3::new(0.76 * ot, door_h * 0.96, 0.055),
                            rot * swing,
                            trim_c * 1.30,
                        );
                        // Door handle
                        let knob = hinge + (rot * swing) * Vec3::new(0.66 * ot, 1.02, 0.045);
                        box_rot(out, knob, Vec3::splat(0.06), rot * swing, Vec3::new(0.86, 0.68, 0.24));
                    }
                }
            }
            WallKind::Arch => {
                let arch_h = 2.15_f32;
                for s in [-0.46_f32, 0.46] {
                    let ph = h_now.min(arch_h);
                    place(out, Vec3::new(s, ph * 0.5, 0.0), Vec3::new(0.11, ph, th + 0.02), frame_c);
                }
                if h_now > arch_h {
                    let top_h = h_now - arch_h;
                    place(out, Vec3::new(0.0, arch_h + top_h * 0.5, 0.0), Vec3::new(0.96, top_h, th), c_wall);
                    place(out, Vec3::new(0.0, arch_h + 0.04, 0.0), Vec3::new(0.96, 0.09, th + 0.05), frame_c);
                }
            }
        }
    }
}

fn draw_roof(
    out: &mut Batch,
    bp: &Blueprint,
    style: &ArchitecturalStyle,
    t_frame: f32,
    t_cover: f32,
) {
    let Some((min_x, min_z, max_x, max_z)) = bp.indoor_cell_bounds() else {
        return;
    };
    let eave_y = style.floor_height + style.wall_height;
    let ov = style.eave_overhang;
    let x0 = f32::from(min_x) - ov;
    let x1 = f32::from(max_x + 1) + ov;
    let z0 = f32::from(min_z) - ov;
    let z1 = f32::from(max_z + 1) + ov;
    let span_x = (x1 - x0).max(1.0);
    let span_z = (z1 - z0).max(1.0);
    let cx = (x0 + x1) * 0.5;
    let cz = (z0 + z1) * 0.5;
    let rise = style.roof_rise;
    let roof_c = vec3(style.roof_color);
    let roof_a = vec3(style.roof_accent);
    let frame_c = vec3(style.frame_color);
    let wall_c = vec3(style.wall_color);

    let profile = style.resolve_roof(bp.roof);

    match profile {
        RoofProfile::FlatModern => {
            // Modern structural roof joists then cantilevered concrete slab & parapet.
            let beams = ((span_x.ceil() as i32) + 1).max(3);
            for i in 0..beams {
                let f = i as f32 / (beams - 1) as f32;
                let local = ((t_frame * 1.5) - f * 0.5).clamp(0.0, 1.0);
                if local <= 0.001 {
                    continue;
                }
                let px = x0 + f * span_x;
                box_axis(
                    out,
                    Vec3::new(px, eave_y + 0.06, cz),
                    Vec3::new(0.11, 0.12, span_z * ease_out(local)),
                    frame_c,
                );
            }
            if t_cover > 0.001 {
                let c = ease_out(t_cover);
                // Main flat roof slab
                box_axis(
                    out,
                    Vec3::new(cx, eave_y + 0.18, cz),
                    Vec3::new(span_x * c, 0.18, span_z),
                    roof_c,
                );
                // Parapet rim
                let ph = rise.max(0.24) * c;
                box_axis(out, Vec3::new(cx, eave_y + 0.25 + ph * 0.5, z0 + 0.09), Vec3::new(span_x * c, ph, 0.18), roof_a);
                box_axis(out, Vec3::new(cx, eave_y + 0.25 + ph * 0.5, z1 - 0.09), Vec3::new(span_x * c, ph, 0.18), roof_a);
                box_axis(out, Vec3::new(x0 + 0.09, eave_y + 0.25 + ph * 0.5, cz), Vec3::new(0.18, ph, span_z * c), roof_a);
                box_axis(out, Vec3::new(x1 - 0.09, eave_y + 0.25 + ph * 0.5, cz), Vec3::new(0.18, ph, span_z * c), roof_a);
            }
        }
        RoofProfile::DomedYurt => {
            let prehistoric = style.era == chronicles_mind::era::Era::Paleolithic;
            // Curved radial sapling ribs rising to a central smoke-hole crown.
            let ribs = if prehistoric { 8 } else { 10 };
            for r in 0..ribs {
                let f = r as f32 / ribs as f32;
                let local = ((t_frame * 1.6) - f * 0.6).clamp(0.0, 1.0);
                if local <= 0.001 {
                    continue;
                }
                let angle = f * std::f32::consts::TAU;
                let (sa, ca) = angle.sin_cos();
                let rx = span_x * 0.52 * ease_out(local);
                let rz = span_z * 0.52 * ease_out(local);
                let start = Vec3::new(cx + ca * rx, eave_y - 0.05, cz + sa * rz);
                let end = if prehistoric {
                    // Protrude slightly past the open smoke hole like lashed hut poles.
                    Vec3::new(cx - ca * 0.22, eave_y + rise + 0.46, cz - sa * 0.22)
                } else {
                    Vec3::new(cx, eave_y + rise, cz)
                };
                let dir = end - start;
                let mid = start + dir * 0.5;
                let yaw = (-dir.z).atan2(dir.x);
                let pitch = dir.y.atan2(dir.x.hypot(dir.z));
                box_rot(
                    out,
                    mid,
                    Vec3::new(dir.length(), 0.085, 0.085),
                    Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch),
                    frame_c,
                );
            }
            if t_cover > 0.001 {
                if prehistoric {
                    // Octagonal layered conical thatch & stitched-hide dome courses with open smoke hole at apex.
                    let rings = 6;
                    let sides = 8;
                    for i in 0..rings {
                        let f0 = i as f32 / rings as f32;
                        let local = ((t_cover * 1.65) - f0 * 0.65).clamp(0.0, 1.0);
                        if local <= 0.001 {
                            continue;
                        }
                        let shrink = 1.02 - f0 * 0.74;
                        let y = eave_y + rise * f0.powf(0.85) + 0.10;
                        let rx = span_x * 0.52 * shrink * ease_out(local);
                        let rz = span_z * 0.52 * shrink * ease_out(local);
                        let band_h = rise / rings as f32 + 0.14;
                        let col = if i == rings - 1 {
                            roof_a * 0.55 // smoke-darkened crown ring
                        } else if i % 2 == 0 {
                            roof_c
                        } else {
                            roof_a * 1.06
                        };
                        for s in 0..sides {
                            let a0 = (s as f32 / sides as f32) * std::f32::consts::TAU;
                            let a1 = ((s + 1) as f32 / sides as f32) * std::f32::consts::TAU;
                            let p0 = Vec3::new(cx + a0.cos() * rx, y, cz + a0.sin() * rz);
                            let p1 = Vec3::new(cx + a1.cos() * rx, y, cz + a1.sin() * rz);
                            let seg = p1 - p0;
                            let seg_mid = (p0 + p1) * 0.5;
                            let yaw = (-seg.z).atan2(seg.x);
                            let vary = 0.90 + 0.18 * mix(bp.seed, i as i64 * 13 + s as i64, 5, 79);
                            box_rot(
                                out,
                                seg_mid,
                                Vec3::new(seg.length() + 0.24, band_h, 0.34),
                                Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.34),
                                col * vary,
                            );
                        }
                    }
                    // Dark rawhide binding ring framing the smoke vent opening.
                    box_axis(
                        out,
                        Vec3::new(cx, eave_y + rise + 0.18, cz),
                        Vec3::new(0.88, 0.10, 0.14),
                        frame_c * 0.72,
                    );
                    box_axis(
                        out,
                        Vec3::new(cx, eave_y + rise + 0.18, cz),
                        Vec3::new(0.14, 0.10, 0.88),
                        frame_c * 0.72,
                    );
                } else {
                    let rings = 6;
                    for i in 0..rings {
                        let f0 = i as f32 / rings as f32;
                        let local = ((t_cover * 1.6) - f0 * 0.6).clamp(0.0, 1.0);
                        if local <= 0.001 {
                            continue;
                        }
                        let shrink = 1.0 - f0 * 0.82;
                        let y = eave_y + rise * (f0 + 0.5 / rings as f32).sqrt();
                        let col = if i % 2 == 0 { roof_c } else { roof_a };
                        box_axis(
                            out,
                            Vec3::new(cx, y, cz),
                            Vec3::new(span_x * shrink * ease_out(local), rise / rings as f32 + 0.08, span_z * shrink * ease_out(local)),
                            col,
                        );
                    }
                }
            }
        }
        RoofProfile::Hip | RoofProfile::SteepThatch => {
            // Stepped four-sided hipped or steep-thatch courses rising to a ridge.
            let tiers = if profile == RoofProfile::SteepThatch { 9 } else { 7 };
            // Corner hip rafters
            if t_frame > 0.001 {
                let ft = ease_out(t_frame);
                for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let corner = Vec3::new(cx + sx * span_x * 0.48, eave_y, cz + sz * span_z * 0.48);
                    let peak = Vec3::new(cx, eave_y + rise, cz);
                    let dir = peak - corner;
                    let mid = corner + dir * (0.5 * ft);
                    let yaw = (-dir.z).atan2(dir.x);
                    let pitch = dir.y.atan2(dir.x.hypot(dir.z));
                    box_rot(
                        out,
                        mid,
                        Vec3::new(dir.length() * ft, 0.10, 0.10),
                        Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch),
                        frame_c,
                    );
                }
            }
            if t_cover > 0.001 {
                for i in 0..tiers {
                    let f = i as f32 / tiers as f32;
                    let local = ((t_cover * 1.65) - f * 0.65).clamp(0.0, 1.0);
                    if local <= 0.001 {
                        continue;
                    }
                    let shrink = 1.0 - f * 0.88;
                    let th_y = (rise / tiers as f32) * 1.18;
                    let y = eave_y + f * rise + th_y * 0.42;
                    let vary = 0.90 + 0.18 * mix(bp.seed, i as i64, 9, 41);
                    let base = if i % 2 == 0 { roof_c } else { roof_a };
                    // Ridge elongation keeps longer axis ridged instead of sharp pyramid
                    let rx = (span_x * shrink).max((span_x - span_z).max(0.0) + 0.35);
                    let rz = (span_z * shrink).max((span_z - span_x).max(0.0) + 0.35);
                    box_axis(
                        out,
                        Vec3::new(cx, y, cz),
                        Vec3::new(rx * ease_out(local), th_y, rz),
                        base * vary,
                    );
                }
                // Ridge cap beam
                if t_cover > 0.85 {
                    let rx = (span_x - span_z).max(0.0) + 0.55;
                    let rz = (span_z - span_x).max(0.0) + 0.55;
                    box_axis(out, Vec3::new(cx, eave_y + rise + 0.08, cz), Vec3::new(rx, 0.16, rz), roof_a * 0.85);
                }
            }
        }
        RoofProfile::Gable => {
            // Classic pitched gable roof along the longer axis (or Z by default).
            let half_x = span_x * 0.5;
            let slope_len = half_x.hypot(rise);
            let slope_angle = rise.atan2(half_x);
            let rafters = ((span_z.ceil() as i32) + 1).max(3);

            // Rafters + ridge beam
            for i in 0..rafters {
                let f = i as f32 / (rafters - 1) as f32;
                let local = ((t_frame * 1.55) - f * 0.55).clamp(0.0, 1.0);
                if local <= 0.001 {
                    continue;
                }
                let pz = z0 + f * span_z;
                let lt = ease_out(local);
                for s in [-1.0_f32, 1.0] {
                    let mid_x = cx + s * half_x * 0.5;
                    let mid_y = eave_y + rise * 0.5;
                    box_rot(
                        out,
                        Vec3::new(mid_x, mid_y, pz),
                        Vec3::new(slope_len * lt, 0.10, 0.09),
                        Quat::from_rotation_z(-s * slope_angle),
                        frame_c,
                    );
                }
            }
            if t_frame > 0.35 {
                let rt = ease_out((t_frame - 0.35) / 0.65);
                box_axis(
                    out,
                    Vec3::new(cx, eave_y + rise + 0.04, cz),
                    Vec3::new(0.14, 0.14, span_z * rt),
                    frame_c,
                );
            }

            // Gable end triangular infill walls (6 lean courses for crisp solid silhouette).
            if t_cover > 0.05 {
                let strips = 6;
                let ct = ease_out(t_cover);
                for end_z in [f32::from(min_z), f32::from(max_z + 1)] {
                    for s in 0..strips {
                        let f = s as f32 / strips as f32;
                        let w_strip = (f32::from(max_x + 1 - min_x)) * (1.0 - f) * ct;
                        let h_strip = rise / strips as f32 + 0.04;
                        box_axis(
                            out,
                            Vec3::new(cx, eave_y + (f + 0.5 / strips as f32) * rise, end_z),
                            Vec3::new(w_strip, h_strip, style.wall_thickness * 0.85),
                            wall_c * 0.92,
                        );
                    }
                }
                // Sloped roof courses sweeping along Z (1 course per metre for lean vertex count).
                let cols = (span_z.ceil() as i32).max(4);
                let dz = span_z / cols as f32;
                for c in 0..cols {
                    let f = c as f32 / cols as f32;
                    let local = ((t_cover * 1.55) - f * 0.55).clamp(0.0, 1.0);
                    if local <= 0.001 {
                        continue;
                    }
                    let pz = z0 + (c as f32 + 0.5) * dz;
                    let vary = 0.88 + 0.22 * mix(bp.seed, c as i64, 5, 53);
                    let tile_c = if c % 2 == 0 { roof_c } else { roof_a } * vary;
                    for s in [-1.0_f32, 1.0] {
                        let mid_x = cx + s * half_x * 0.5;
                        let mid_y = eave_y + rise * 0.5 + 0.08;
                        box_rot(
                            out,
                            Vec3::new(mid_x, mid_y, pz),
                            Vec3::new(slope_len + 0.16, 0.11, dz * 1.03 * ease_out(local)),
                            Quat::from_rotation_z(-s * slope_angle),
                            tile_c,
                        );
                    }
                }
                // Ridge tile cap
                box_axis(
                    out,
                    Vec3::new(cx, eave_y + rise + 0.14, cz),
                    Vec3::new(0.22, 0.14, span_z * ct + 0.08),
                    roof_a * 0.82,
                );
            }
        }
    }

    // Enclosed interior ceiling deck & joists so looking up inside never shows sky seams.
    if t_cover > 0.05 {
        let ct = ease_out(t_cover);
        let in_x = f32::from(max_x + 1 - min_x).max(1.0);
        let in_z = f32::from(max_z + 1 - min_z).max(1.0);
        let in_cx = f32::from(min_x) + in_x * 0.5;
        let in_cz = f32::from(min_z) + in_z * 0.5;
        let ceil_c = (wall_c * 0.65 + vec3(style.floor_color) * 0.35) * 0.90;
        box_axis(
            out,
            Vec3::new(in_cx, eave_y - 0.03, in_cz),
            Vec3::new(in_x * ct, 0.06, in_z * ct),
            ceil_c,
        );
        let joists = if in_x.max(in_z) >= 6.0 { 4 } else { 3 };
        for i in 0..joists {
            let f = (i as f32 + 0.5) / joists as f32 - 0.5;
            if in_x <= in_z {
                box_axis(
                    out,
                    Vec3::new(in_cx, eave_y - 0.09, in_cz + f * in_z),
                    Vec3::new(in_x * ct, 0.10, 0.11),
                    frame_c,
                );
            } else {
                box_axis(
                    out,
                    Vec3::new(in_cx + f * in_x, eave_y - 0.09, in_cz),
                    Vec3::new(0.11, 0.10, in_z * ct),
                    frame_c,
                );
            }
        }
    }

    // Porch awning roof if porch cells exist outside indoor bounds.
    if t_cover > 0.35 {
        let pt = ease_out((t_cover - 0.35) / 0.65);
        for (&(px, pz), &kind) in &bp.cells {
            if kind != RoomKind::Porch {
                continue;
            }
            box_rot(
                out,
                Vec3::new(f32::from(px) + 0.5, eave_y - 0.10, f32::from(pz) + 0.5),
                Vec3::new(1.08 * pt, 0.10, 1.16),
                Quat::from_rotation_x(0.16),
                roof_a,
            );
        }
    }

    // Chimney rising through the roof above any Chimney fixture.
    if t_cover > 0.45 {
        let ct = ease_out((t_cover - 0.45) / 0.55);
        for f in bp.fixtures.iter().filter(|f| f.kind == FixtureKind::Chimney) {
            let hx = f32::from(f.cell.0) + 0.5;
            let hz = f32::from(f.cell.1) + 0.5;
            let top = eave_y + rise + 0.65;
            let h = (top - eave_y + 0.5) * ct;
            let stone = vec3(style.foundation_color) * 0.85;
            box_axis(out, Vec3::new(hx, eave_y - 0.2 + h * 0.5, hz), Vec3::new(0.46, h, 0.46), stone);
            box_axis(out, Vec3::new(hx, eave_y - 0.2 + h + 0.05, hz), Vec3::new(0.56, 0.10, 0.56), stone * 0.8);
        }
    }
}

fn draw_interior_fixtures(
    out: &mut Batch,
    bp: &Blueprint,
    style: &ArchitecturalStyle,
    t: f32,
) {
    let fy = style.floor_height + 0.03;
    let prehistoric = style.era == chronicles_mind::era::Era::Paleolithic;
    let wood = vec3(style.furniture_wood);
    let fabric = vec3(style.fabric_color);
    let stone = vec3(style.foundation_color);
    let items: Vec<&Fixture> = bp.fixtures.iter().filter(|f| !f.kind.is_exterior()).collect();
    let count = items.len().max(1) as f32;

    for (idx, item) in items.into_iter().enumerate() {
        let local = ((t * 1.6) - (idx as f32 / count) * 0.6).clamp(0.0, 1.0);
        if local <= 0.01 {
            continue;
        }
        let s = ease_out(local);
        let origin = Vec3::new(f32::from(item.cell.0) + 0.5, fy, f32::from(item.cell.1) + 0.5);
        let rot = Quat::from_rotation_y(item.facing.yaw());
        let part = |out: &mut Batch, p: Vec3, sz: Vec3, col: Vec3| {
            box_rot(out, origin + rot * (p * s), sz * s, rot, col);
        };

        if prehistoric {
            let straw = Vec3::new(0.56, 0.44, 0.22);
            let pelt_dark = fabric * 0.68;
            match item.kind {
                FixtureKind::Bed => {
                    // Woven dry-grass mat + thick layered fur pelt + rolled hide bolster.
                    part(out, Vec3::new(0.0, 0.045, 0.0), Vec3::new(0.84, 0.09, 0.92), straw);
                    part(out, Vec3::new(0.0, 0.11, 0.06), Vec3::new(0.76, 0.07, 0.78), fabric);
                    part(out, Vec3::new(0.0, 0.15, -0.28), Vec3::new(0.62, 0.14, 0.22), pelt_dark);
                }
                FixtureKind::Hearth => {
                    // Circular ring of campfire stones + charred logs + glowing embers + 3-stick roasting tripod.
                    for i in 0..8 {
                        let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                        let r = 0.34;
                        box_rot(
                            out,
                            origin + Vec3::new(a.cos() * r, 0.09 * s, a.sin() * r),
                            Vec3::new(0.18, 0.18, 0.16) * s,
                            Quat::from_rotation_y(a),
                            stone * (0.78 + 0.20 * (i % 2) as f32),
                        );
                    }
                    part(out, Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.56, 0.08, 0.56), Vec3::new(0.14, 0.12, 0.11));
                    box_rot(out, origin + Vec3::new(0.0, 0.12 * s, 0.0), Vec3::new(0.46, 0.08, 0.09) * s, Quat::from_rotation_y(0.55), wood * 0.45);
                    box_rot(out, origin + Vec3::new(0.0, 0.13 * s, 0.0), Vec3::new(0.46, 0.08, 0.09) * s, Quat::from_rotation_y(-0.62), wood * 0.40);
                    part(out, Vec3::new(0.0, 0.17, 0.0), Vec3::new(0.24, 0.14, 0.24), Vec3::new(0.98, 0.42, 0.08));
                    part(out, Vec3::new(0.0, 0.27, 0.0), Vec3::new(0.14, 0.18, 0.14), Vec3::new(1.0, 0.78, 0.20));
                    for i in 0..3 {
                        let a = (i as f32 / 3.0) * std::f32::consts::TAU + 0.4;
                        let tilt = Quat::from_rotation_y(-a) * Quat::from_rotation_z(0.32);
                        box_rot(out, origin + Vec3::new(a.cos() * 0.22, 0.56 * s, a.sin() * 0.22), Vec3::new(0.05, 1.18, 0.05) * s, tilt, wood * 0.85);
                    }
                }
                FixtureKind::Table => {
                    // Low flat river-stone / split-log slab with clay bowl & flint scraper.
                    part(out, Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.42, 0.44, 0.36), stone * 0.82);
                    part(out, Vec3::new(0.0, 0.46, 0.0), Vec3::new(0.84, 0.10, 0.62), wood * 0.96);
                    part(out, Vec3::new(-0.18, 0.56, 0.04), Vec3::new(0.18, 0.10, 0.18), Vec3::new(0.58, 0.33, 0.20));
                    part(out, Vec3::new(0.18, 0.54, -0.05), Vec3::new(0.16, 0.06, 0.08), Vec3::new(0.36, 0.35, 0.33));
                }
                FixtureKind::Chair => {
                    // Rough tree-stump stool.
                    part(out, Vec3::new(0.0, 0.21, 0.0), Vec3::new(0.38, 0.42, 0.38), wood * 0.86);
                    part(out, Vec3::new(0.0, 0.43, 0.0), Vec3::new(0.36, 0.04, 0.36), wood * 1.24);
                }
                FixtureKind::Chest => {
                    // Woven reed storage basket + tied hide bundle.
                    part(out, Vec3::new(-0.12, 0.24, -0.08), Vec3::new(0.44, 0.46, 0.40), straw * 0.92);
                    part(out, Vec3::new(-0.12, 0.48, -0.08), Vec3::new(0.48, 0.06, 0.44), straw * 0.72);
                    part(out, Vec3::new(0.24, 0.18, 0.10), Vec3::new(0.28, 0.34, 0.28), pelt_dark);
                }
                FixtureKind::Desk | FixtureKind::Shelf => {
                    // Sapling hide-drying rack & stone knapping shelf.
                    part(out, Vec3::new(-0.32, 0.70, -0.18), Vec3::new(0.07, 1.40, 0.07), wood);
                    part(out, Vec3::new(0.32, 0.70, -0.18), Vec3::new(0.07, 1.40, 0.07), wood);
                    part(out, Vec3::new(0.0, 1.32, -0.18), Vec3::new(0.76, 0.07, 0.07), wood * 0.92);
                    part(out, Vec3::new(0.0, 0.88, -0.18), Vec3::new(0.56, 0.82, 0.05), fabric * 1.05);
                    part(out, Vec3::new(0.0, 0.24, 0.12), Vec3::new(0.68, 0.36, 0.30), stone * 0.90);
                }
                FixtureKind::Rug => {
                    part(out, Vec3::new(0.0, 0.015, 0.0), Vec3::new(0.92, 0.03, 0.86), pelt_dark);
                    part(out, Vec3::new(0.0, 0.022, 0.04), Vec3::new(0.62, 0.025, 0.58), fabric * 1.08);
                }
                FixtureKind::Lamp => {
                    // Stone fat-oil brazier on a crude wooden stand.
                    part(out, Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.11, 0.84, 0.11), wood * 0.82);
                    part(out, Vec3::new(0.0, 0.88, 0.0), Vec3::new(0.28, 0.14, 0.28), stone * 0.85);
                    part(out, Vec3::new(0.0, 1.00, 0.0), Vec3::new(0.15, 0.16, 0.15), Vec3::new(1.0, 0.68, 0.16));
                }
                _ => {}
            }
            continue;
        }

        match item.kind {
            FixtureKind::Bed => {
                // Frame, legs, headboard, mattress, blanket, pillow
                part(out, Vec3::new(0.0, 0.16, 0.0), Vec3::new(0.76, 0.12, 0.86), wood);
                part(out, Vec3::new(0.0, 0.38, -0.39), Vec3::new(0.78, 0.52, 0.08), wood * 0.88);
                part(out, Vec3::new(0.0, 0.27, 0.02), Vec3::new(0.70, 0.14, 0.78), Vec3::new(0.90, 0.88, 0.82));
                part(out, Vec3::new(0.0, 0.30, 0.14), Vec3::new(0.72, 0.13, 0.52), fabric);
                part(out, Vec3::new(0.0, 0.37, -0.24), Vec3::new(0.50, 0.10, 0.20), Vec3::new(0.96, 0.95, 0.92));
            }
            FixtureKind::Table => {
                part(out, Vec3::new(0.0, 0.68, 0.0), Vec3::new(0.78, 0.07, 0.62), wood);
                for (lx, lz) in [(-0.32, -0.24), (0.32, -0.24), (-0.32, 0.24), (0.32, 0.24)] {
                    part(out, Vec3::new(lx, 0.33, lz), Vec3::new(0.07, 0.66, 0.07), wood * 0.85);
                }
                // Center bowl / vase
                part(out, Vec3::new(0.0, 0.76, 0.0), Vec3::new(0.18, 0.10, 0.18), fabric * 1.15);
            }
            FixtureKind::Chair => {
                part(out, Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.42, 0.06, 0.42), wood);
                part(out, Vec3::new(0.0, 0.68, -0.18), Vec3::new(0.42, 0.48, 0.06), wood * 0.9);
                for (lx, lz) in [(-0.17, -0.17), (0.17, -0.17), (-0.17, 0.17), (0.17, 0.17)] {
                    part(out, Vec3::new(lx, 0.21, lz), Vec3::new(0.05, 0.42, 0.05), wood * 0.82);
                }
            }
            FixtureKind::Hearth => {
                if style.era >= chronicles_mind::era::Era::Modern {
                    // Modern sleek kitchen counter & stove top
                    part(out, Vec3::new(0.0, 0.42, -0.12), Vec3::new(0.84, 0.84, 0.56), Vec3::new(0.82, 0.83, 0.84));
                    part(out, Vec3::new(0.0, 0.86, -0.12), Vec3::new(0.86, 0.05, 0.58), Vec3::new(0.24, 0.25, 0.27));
                    part(out, Vec3::new(-0.18, 0.90, -0.12), Vec3::new(0.24, 0.03, 0.24), Vec3::new(0.14, 0.15, 0.17));
                } else {
                    // Stone hearth & warm glowing fire embers
                    part(out, Vec3::new(0.0, 0.12, -0.12), Vec3::new(0.84, 0.24, 0.64), stone);
                    part(out, Vec3::new(0.0, 0.72, -0.34), Vec3::new(0.82, 1.24, 0.22), stone * 0.9);
                    part(out, Vec3::new(-0.32, 0.46, -0.14), Vec3::new(0.16, 0.64, 0.44), stone * 0.86);
                    part(out, Vec3::new(0.32, 0.46, -0.14), Vec3::new(0.16, 0.64, 0.44), stone * 0.86);
                    part(out, Vec3::new(0.0, 0.84, -0.16), Vec3::new(0.86, 0.16, 0.52), wood * 0.72);
                    // Glowing fire core
                    part(out, Vec3::new(0.0, 0.29, -0.10), Vec3::new(0.34, 0.16, 0.24), Vec3::new(0.98, 0.42, 0.08));
                    part(out, Vec3::new(0.0, 0.40, -0.10), Vec3::new(0.18, 0.18, 0.14), Vec3::new(1.0, 0.76, 0.18));
                }
            }
            FixtureKind::Desk => {
                part(out, Vec3::new(0.0, 0.72, -0.10), Vec3::new(0.82, 0.06, 0.50), wood);
                for lx in [-0.34_f32, 0.34] {
                    part(out, Vec3::new(lx, 0.35, -0.10), Vec3::new(0.07, 0.70, 0.46), wood * 0.84);
                }
                // Books/scrolls (or slim laptop/lamp in Modern era)
                part(out, Vec3::new(-0.18, 0.78, -0.12), Vec3::new(0.22, 0.06, 0.16), fabric);
                part(out, Vec3::new(0.20, 0.82, -0.16), Vec3::new(0.14, 0.14, 0.14), Vec3::new(0.96, 0.86, 0.56));
            }
            FixtureKind::Shelf => {
                part(out, Vec3::new(0.0, 0.86, -0.26), Vec3::new(0.82, 1.72, 0.32), wood * 0.9);
                for row in 0..4 {
                    let y = 0.32 + row as f32 * 0.36;
                    part(out, Vec3::new(0.0, y - 0.12, -0.24), Vec3::new(0.76, 0.04, 0.30), wood * 1.1);
                    for b in 0..4 {
                        let bx = -0.24 + b as f32 * 0.16;
                        let col = match (row + b) % 4 {
                            0 => fabric,
                            1 => Vec3::new(0.72, 0.58, 0.30),
                            2 => Vec3::new(0.26, 0.44, 0.58),
                            _ => Vec3::new(0.58, 0.24, 0.20),
                        };
                        part(out, Vec3::new(bx, y + 0.01, -0.22), Vec3::new(0.11, 0.22, 0.18), col);
                    }
                }
            }
            FixtureKind::Rug => {
                part(out, Vec3::new(0.0, 0.012, 0.0), Vec3::new(0.92, 0.024, 0.92), fabric);
                part(out, Vec3::new(0.0, 0.018, 0.0), Vec3::new(0.66, 0.022, 0.66), fabric * 1.25 + Vec3::splat(0.10));
            }
            FixtureKind::Lamp => {
                part(out, Vec3::new(0.0, 0.58, 0.0), Vec3::new(0.08, 1.16, 0.08), wood * 0.78);
                part(out, Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.26, 0.08, 0.26), wood * 0.7);
                part(out, Vec3::new(0.0, 1.22, 0.0), Vec3::new(0.24, 0.24, 0.24), Vec3::new(1.0, 0.88, 0.54));
            }
            FixtureKind::Chest => {
                part(out, Vec3::new(0.0, 0.24, -0.14), Vec3::new(0.68, 0.44, 0.42), wood * 0.86);
                part(out, Vec3::new(0.0, 0.48, -0.14), Vec3::new(0.70, 0.08, 0.44), wood * 0.98);
                part(out, Vec3::new(0.0, 0.36, 0.08), Vec3::new(0.10, 0.12, 0.04), Vec3::new(0.84, 0.68, 0.26));
            }
            _ => {}
        }
    }
}

fn draw_exterior_fixtures(
    out: &mut Batch,
    bp: &Blueprint,
    style: &ArchitecturalStyle,
    t: f32,
) {
    let fh = style.floor_height;
    let prehistoric = style.era == chronicles_mind::era::Era::Paleolithic;
    let wood = vec3(style.frame_color);
    let stone = vec3(style.foundation_color);
    let items: Vec<&Fixture> = bp.fixtures.iter().filter(|f| f.kind.is_exterior()).collect();
    let count = items.len().max(1) as f32;

    for (idx, item) in items.into_iter().enumerate() {
        let local = ((t * 1.5) - (idx as f32 / count) * 0.5).clamp(0.0, 1.0);
        if local <= 0.01 {
            continue;
        }
        let s = ease_out(local);
        let origin = Vec3::new(f32::from(item.cell.0) + 0.5, 0.0, f32::from(item.cell.1) + 0.5);
        let rot = Quat::from_rotation_y(item.facing.yaw());
        let part = |out: &mut Batch, p: Vec3, sz: Vec3, col: Vec3| {
            box_rot(out, origin + rot * (p * s), sz * s, rot, col);
        };

        if prehistoric {
            match item.kind {
                FixtureKind::Lantern => {
                    // Standing wooden pitch torch / stone fire basket outside hut door.
                    part(out, Vec3::new(0.38, 0.72, -0.32), Vec3::new(0.08, 1.44, 0.08), wood);
                    part(out, Vec3::new(0.38, 1.42, -0.32), Vec3::new(0.20, 0.18, 0.20), Vec3::new(0.24, 0.18, 0.13));
                    part(out, Vec3::new(0.38, 1.58, -0.32), Vec3::new(0.14, 0.20, 0.14), Vec3::new(1.0, 0.66, 0.16));
                }
                FixtureKind::Bench => {
                    // Fallen bark log resting on two boulders.
                    part(out, Vec3::new(-0.32, 0.16, 0.0), Vec3::new(0.22, 0.28, 0.28), stone * 0.85);
                    part(out, Vec3::new(0.32, 0.16, 0.0), Vec3::new(0.22, 0.28, 0.28), stone * 0.85);
                    part(out, Vec3::new(0.0, 0.34, 0.0), Vec3::new(0.92, 0.20, 0.26), wood * 1.15);
                }
                FixtureKind::Planter => {
                    // Stacked firewood logs & wild fern tuft.
                    part(out, Vec3::new(-0.14, 0.11, 0.0), Vec3::new(0.56, 0.14, 0.16), wood * 1.05);
                    part(out, Vec3::new(-0.12, 0.22, -0.06), Vec3::new(0.50, 0.13, 0.14), wood * 0.90);
                    part(out, Vec3::new(0.22, 0.20, 0.06), Vec3::new(0.28, 0.34, 0.26), Vec3::new(0.20, 0.42, 0.14));
                }
                _ => {}
            }
            continue;
        }

        match item.kind {
            FixtureKind::PorchSteps => {
                let steps = ((fh / 0.18).ceil() as i32).clamp(2, 5);
                let step_h = fh / steps as f32;
                let step_d = 0.72 / steps as f32;
                let mat = if matches!(style.foundation, FoundationKind::Stilts) {
                    wood * 1.15
                } else {
                    stone * 1.06
                };
                for k in 0..steps {
                    let h = fh - k as f32 * step_h;
                    let z = -0.36 + (k as f32 + 0.5) * step_d;
                    part(out, Vec3::new(0.0, h * 0.5, z), Vec3::new(0.86, h, step_d * 0.98), mat);
                }
            }
            FixtureKind::Lantern => {
                part(out, Vec3::new(0.38, 0.92, -0.32), Vec3::new(0.09, 1.84, 0.09), wood);
                part(out, Vec3::new(0.38, 1.76, -0.16), Vec3::new(0.07, 0.07, 0.36), wood);
                part(out, Vec3::new(0.38, 1.58, -0.02), Vec3::new(0.18, 0.24, 0.18), Vec3::new(1.0, 0.82, 0.38));
            }
            FixtureKind::Planter => {
                part(out, Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.68, 0.44, 0.48), stone * 0.95);
                part(out, Vec3::new(0.0, 0.46, 0.0), Vec3::new(0.58, 0.14, 0.38), Vec3::new(0.24, 0.18, 0.12));
                part(out, Vec3::new(-0.14, 0.64, 0.0), Vec3::new(0.28, 0.30, 0.28), Vec3::new(0.18, 0.46, 0.16));
                part(out, Vec3::new(0.14, 0.68, 0.04), Vec3::new(0.30, 0.34, 0.26), Vec3::new(0.22, 0.54, 0.18));
            }
            FixtureKind::Bench => {
                part(out, Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.86, 0.07, 0.34), wood * 1.2);
                part(out, Vec3::new(-0.34, 0.21, 0.0), Vec3::new(0.08, 0.42, 0.30), wood);
                part(out, Vec3::new(0.34, 0.21, 0.0), Vec3::new(0.08, 0.42, 0.30), wood);
            }
            _ => {}
        }
    }
}

fn footprint_cells(bp: &Blueprint) -> Option<(i8, i8, i8, i8)> {
    let mut min_x = i8::MAX;
    let mut max_x = i8::MIN;
    let mut min_z = i8::MAX;
    let mut max_z = i8::MIN;
    for &(x, z) in bp.cells.keys() {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    (min_x <= max_x).then_some((min_x, min_z, max_x, max_z))
}
