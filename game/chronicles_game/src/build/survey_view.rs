//! Terrain-following planning ink, separate from the permanent masonry.
//! Changing the brush or moving the mouse re-batches only the current stroke.
use super::grid::{PAD, WIDTH};
use super::*;
use crate::build::{
    kit::Kit,
    surface::{Materials, Surface::*},
};
use bevy::pbr::NotShadowCaster;

#[derive(Component)]
pub(in crate::build) enum Layer {
    Land(Cell),
    Grid,
    Cursor,
}

#[derive(Default)]
pub(in crate::build) struct Cache {
    built: Option<(u64, IVec2, Cell)>,
    paper: Option<(u64, IVec2, Cell, u64)>,
    cursor: Option<(Brush, Option<Cell>, Option<Cell>)>,
    ink: Handle<StandardMaterial>,
    heights: Vec<f32>,
}

fn point(c: &direct::Control, (a, b): Cell) -> Vec3 {
    let x = a - c.origin.x;
    let z = b - c.origin.y;
    Vec3::new(x as f32, c.vertex(x, z), z as f32)
}
const UV: [Vec2; 4] = [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X];
fn corners((x, z): Cell) -> [Cell; 4] {
    [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)]
}

/// A corner shared by one or three road tiles is a turn. Move it
/// towards the midpoint of the two boundary edges (quadratic B-spline
/// subdivision). Both chunks at a seam use exactly the same stencil.
fn shoulder((x, z): Cell, road: impl Fn(Cell) -> bool) -> Vec2 {
    let mut sum = IVec2::ZERO;
    let mut count = 0;
    for i in [-1, 0] {
        for j in [-1, 0] {
            if road((x + i, z + j)) {
                sum += IVec2::new(2 * i + 1, 2 * j + 1);
                count += 1;
            }
        }
    }
    match count {
        1 => sum.as_vec2() * 0.25,
        3 => sum.as_vec2() * -0.25,
        _ => Vec2::ZERO,
    }
}

fn stone_road(k: &mut Kit, c: &direct::Control, d: &District, at: Cell, p: [Vec3; 4]) {
    let paved = |q| d.at(q).is_some_and(|kind| kind.street() || kind.gate());
    let shifts = corners(at).map(|q| shoulder(q, paved));
    let colour = Vec3::splat(0.92);
    let up = Vec3::Y * 0.035;
    // Straight interiors use just the terrain's two triangles.
    let draw = |k: &mut Kit, points: [Vec3; 4]| {
        let uv = points.map(|v| Vec2::new(v.x, v.z));
        k.quad(points.map(|v| v + up), uv, Flags, colour);
    };
    if shifts.iter().all(|s| *s == Vec2::ZERO) {
        draw(k, [p[3], p[0], p[1], p[2]]);
        return;
    }
    let surface = |xz: Vec2| Vec3::new(xz.x, c.floor(xz.x, xz.y, false), xz.y);
    let turn = std::array::from_fn::<_, 4, _>(|i| surface(p[i].xz() + shifts[i]));
    let mid = std::array::from_fn::<_, 4, _>(|i| surface((p[i].xz() + p[(i + 1) % 4].xz()) * 0.5));
    let centre = surface(p[0].xz() + Vec2::splat(0.5));
    for i in 0..4 {
        draw(k, [mid[(i + 3) % 4], turn[i], mid[i], centre]);
    }
}

fn permanent(k: &mut Kit, c: &direct::Control, d: &District, at: Cell, kind: Land) {
    let p = corners(at).map(|t| point(c, t));
    let y = p.iter().map(|v| v.y).fold(f32::MIN, f32::max);
    let base = p.iter().map(|v| v.y).fold(f32::MAX, f32::min);
    let o = Vec3::new(p[0].x + 0.5, y, p[0].z + 0.5);
    let (x, z) = at;
    if kind.street() || kind.gate() {
        stone_road(k, c, d, at, p);
    }
    let stone = Vec3::splat(0.94);
    match kind {
        Land::Wall => {
            k.block(
                o + Vec3::new(-0.5, base - y - 0.15, -0.5),
                o + Vec3::new(0.5, 2.6, 0.5),
                Rubble,
                stone,
            );
            k.block(
                o + Vec3::new(-0.54, 2.6, -0.54),
                o + Vec3::new(0.54, 2.8, 0.54),
                Ashlar,
                Vec3::ONE,
            );
            if (x + z) % 2 == 0 {
                k.block(
                    o + Vec3::new(-0.42, 2.8, -0.42),
                    o + Vec3::new(0.42, 3.32, 0.42),
                    Ashlar,
                    stone,
                );
            }
        }
        Land::Gate | Land::ClosedGate => {
            let along = if [x - 1, x + 1]
                .iter()
                .any(|&a| d.at((a, z)).is_some_and(Land::barrier))
            {
                Vec3::X
            } else {
                Vec3::Z
            };
            for side in [-1., 1.] {
                let a = o + along * (0.49 * side);
                k.block(
                    a + Vec3::new(-0.08, base - y - 0.1, -0.08),
                    a + Vec3::new(0.08, 2.42, 0.08),
                    Timber,
                    stone,
                );
            }
            if kind == Land::ClosedGate {
                let front = along.cross(Vec3::Y);
                let width = along * 0.49 + front.abs() * 0.08;
                k.block(
                    o - width + Vec3::Y * (base - y - 0.05),
                    o + width + Vec3::Y * 2.4,
                    Timber,
                    stone,
                );
                for height in [0.6, 1.8] {
                    let cross = o + Vec3::Y * height;
                    k.beam(
                        cross - along * 0.5,
                        cross + along * 0.5,
                        0.22,
                        0.1,
                        Vec3::Y,
                        Timber,
                        Vec3::splat(0.62),
                    );
                }
            }
            let a = o + Vec3::Y * 2.54;
            k.beam(
                a - along * 0.62,
                a + along * 0.62,
                0.34,
                0.24,
                Vec3::Y,
                Timber,
                stone,
            );
        }
        Land::Field | Land::Pen(_) => {
            // Corner pegs mark reservations until farmers raise a fence or till the soil.
            for (i, (a, b)) in [(-1, -1), (-1, 1), (1, 1), (1, -1)].into_iter().enumerate() {
                if d.at((x + a, z)) != Some(kind) && d.at((x, z + b)) != Some(kind) {
                    let u = p[i];
                    k.block(
                        u - Vec3::new(0.025, 0.08, 0.025),
                        u + Vec3::new(0.025, 0.33, 0.025),
                        Pole,
                        Vec3::ONE,
                    );
                }
            }
        }
        _ => {}
    }
}
fn tint(kind: Land) -> Vec3 {
    match kind {
        Land::Road => Vec3::new(0.74, 0.74, 0.66),
        Land::House => Vec3::new(0.1, 0.51, 1.),
        Land::Store => Vec3::new(0.91, 0.46, 0.10),
        Land::Wall | Land::ClosedGate => Vec3::new(0.95, 0.26, 0.15),
        Land::Gate => Vec3::new(1., 0.86, 0.18),
        Land::Field => Vec3::new(0.33, 0.92, 0.13),
        Land::Pen(_) => Vec3::new(0.09, 0.86, 0.67),
        Land::Clear => Vec3::new(0.95, 0.15, 0.49),
    }
}

fn drawing(c: &direct::Control, b: &Board, d: &District, h: &[f32], cursor: bool) -> Mesh {
    let mut k = Kit::new(1., false, false);
    let (a, r) = b.anchor;
    let pos = |(x, z): Cell| {
        Vec3::new(
            (x - c.origin.x) as f32,
            h[((x - a + PAD) * (WIDTH + 1) + z - r + PAD) as usize],
            (z - c.origin.y) as f32,
        )
    };
    let inside = |cell: Cell| b.inside(cell);
    let tile = |k: &mut Kit, t, lift: f32, color| {
        if inside(t) {
            // A replacement or deletion must be visible on the parapet.
            let lift = lift
                + match d.at(t) {
                    Some(Land::Wall) => 3.36,
                    Some(l) if l.gate() => 2.7,
                    _ => 0.,
                };
            k.quad(
                corners(t).map(|q| pos(q) + Vec3::Y * lift),
                UV,
                Flags,
                color,
            );
        }
    };
    if cursor {
        k.sky = 0.67;
        if let Some(bend) = b.via {
            tile(&mut k, bend, 0.22, Vec3::new(1., 0.56, 0.05));
        }
        if let Some(to) = b.hover {
            if b.no_route() {
                tile(&mut k, to, 0.20, Vec3::new(1., 0.06, 0.03));
            }
            b.stroke(b.brush, b.from.unwrap_or(to), to, |p| {
                if matches!(b.brush, Brush::House | Brush::Store) && b.reserved(d, p) {
                    return;
                }
                tile(&mut k, p, 0.18, Vec3::new(0.82, 1., 1.))
            });
        }
        return k.mesh();
    }
    k.sky = 0.58;
    let future = b.preview.as_ref().map(|plan| &plan.ground);
    for x in a - PAD..a + SIDE + PAD {
        for z in r - PAD..r + SIDE + PAD {
            if !b.inside((x, z)) {
                continue;
            }
            let p = (x, z);
            let painted = b.sketch.paint.get(&p).copied().filter(|_| {
                b.preview
                    .as_ref()
                    .is_none_or(|plan| !plan.unused.contains(&p))
            });
            let land = match painted {
                Some(Land::House | Land::Store) if future.is_some() => future.and_then(|f| f.at(p)),
                Some(l) => Some(future.and_then(|f| f.at(p)).unwrap_or(l)),
                None => future.unwrap_or(d).at(p),
            };
            let color = match b.sketch.elevation.get(&p) {
                Some(&dy) if dy < 0 => Some(Vec3::new(0.03, 0.78, 1.)),
                Some(_) => Some(Vec3::new(0.85, 0.49, 0.2)),
                None => land.map(tint),
            };
            if let Some(color) = color {
                tile(&mut k, p, 0.09, color);
            }
        }
    }
    let surface = |uv: Vec2| {
        let (x, z) = (uv.x.floor() as i32, uv.y.floor() as i32);
        let (u, v) = (uv.x - x as f32, uv.y - z as f32);
        let p = corners((a + x, r + z)).map(pos);
        // Use the same diagonal as the ground mesh.
        if u + v <= 1. {
            p[0] * (1. - u - v) + p[3] * u + p[1] * v
        } else {
            p[2] * (u + v - 1.) + p[1] * (1. - u) + p[3] * (1. - v)
        }
    };
    let grid_pos = |i: i32, j: i32| surface(b.frame.world(Vec2::new(i as f32, j as f32)));
    // Draw the actual floors in their own frame rather than tinting
    // the larger set of terrain tiles touched by the foundations.
    let visible =
        |uv: Vec2| uv.min_element() >= -PAD as f32 && uv.max_element() < (SIDE + PAD) as f32;
    let on_board = |uv: Vec2| b.inside((a + uv.x.floor() as i32, r + uv.y.floor() as i32));
    let position = |bp: &Blueprint, x: f32, z: f32| {
        Vec2::new((bp.origin.x - a * 10) as f32, (bp.origin.z - r * 10) as f32) * 0.1
            + axis(bp).rotate(Vec2::from_array(bp.plan_point(x, z)))
    };
    if let Some(plan) = &b.preview {
        for bp in &plan.buildings {
            let color = tint(
                if bp.cells.values().all(|&kind| kind == RoomKind::Storage) {
                    Land::Store
                } else {
                    Land::House
                },
            );
            for &(i, j) in bp.cells.keys() {
                let p = UV.map(|offset| position(bp, i as f32 + offset.x, j as f32 + offset.y));
                if on_board((p[0] + p[2]) * 0.5) && p.iter().all(|&v| visible(v)) {
                    k.quad(p.map(|v| surface(v) + Vec3::Y * 0.09), UV, Flags, color);
                }
            }
        }
    }
    let mut strip = |start: Vec3, end: Vec3, width: f32, color: Vec3| {
        let start = start + Vec3::Y * 0.13;
        let end = end + Vec3::Y * 0.13;
        let side = Vec3::Y.cross(end - start) * width;
        k.quad(
            [start - side, end - side, end + side, start + side],
            UV,
            Flags,
            color,
        );
    };
    for i in (0..=SIDE).step_by(b.snap() as usize) {
        let mut x = grid_pos(i, 0);
        let mut z = grid_pos(0, i);
        for j in 1..=SIDE {
            let w = if i % 5 == 0 { 0.033 } else { 0.014 };
            let u = grid_pos(i, j);
            let v = grid_pos(j, i);
            strip(x, u, w, Vec3::new(0.54, 0.77, 1.));
            strip(z, v, w, Vec3::new(0.54, 0.77, 1.));
            (x, z) = (u, v);
        }
    }
    if let Some(plan) = &b.preview {
        for bp in &plan.buildings {
            for (edge, kind) in &bp.walls {
                let p = position(bp, edge.x as f32, edge.z as f32);
                let delta = if edge.axis == WallAxis::Horizontal {
                    Vec2::X
                } else {
                    Vec2::Y
                };
                let q = position(bp, edge.x as f32 + delta.x, edge.z as f32 + delta.y);
                let (w, col) = if kind.is_passable() {
                    (0.16, Vec3::new(1., 0.84, 0.07))
                } else {
                    (0.075, Vec3::ONE)
                };
                if visible(p) && visible(q) && on_board((p + q) * 0.5 - Vec2::splat(0.001)) {
                    strip(surface(p), surface(q), w, col);
                }
            }
        }
    }
    k.mesh()
}

#[cfg(test)]
#[test]
fn road_edges_share_the_same_rounded_boundary_across_chunks() {
    let c = direct::Control::default();
    let mut s = Sketch::default();
    for cell in [(15, 9), (16, 9), (16, 10)] {
        s.put(cell, Land::Road);
    }
    let d = s
        .compose(
            &District::default(),
            Era::Medieval,
            CultureKey::RiverCurrent,
            1,
        )
        .unwrap()
        .ground;
    let shape = |cell| {
        let mut kit = Kit::new(1., false, true);
        permanent(&mut kit, &c, &d, cell, Land::Road);
        kit.mesh()
    };
    let left = shape((15, 9));
    let right = shape((16, 9));
    let shift = shoulder((16, 10), |q| d.at(q) == Some(Land::Road));
    assert_eq!(shift, Vec2::new(-0.25, 0.25));
    for mesh in [left, right] {
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("road mesh")
        };
        assert!(points.iter().any(|v| v[0] == 15.75 && v[2] == 10.25));
        assert!(points.len() <= 16);
    }
}

#[cfg(test)]
#[test]
fn the_grid_and_masonry_are_batched_as_finite_meshes() {
    use bevy::render::mesh::VertexAttributeValues;
    let c = direct::Control::default();
    let mut b = Board {
        anchor: (-15, -15),
        ..default()
    };
    b.turn(45);
    b.hover = Some((3, 1));
    let heights = vec![1.; ((WIDTH + 1) * (WIDTH + 1)) as usize];
    let d = District::default();
    let mut k = Kit::new(1., false, true);
    for (i, kind) in [
        Land::Wall,
        Land::Gate,
        Land::Road,
        Land::Field,
        Land::Pen((8, 0)),
    ]
    .into_iter()
    .enumerate()
    {
        permanent(&mut k, &c, &d, (i as i32 + 4, 0), kind);
    }
    for mesh in [
        k.mesh(),
        drawing(&c, &b, &d, &heights, false),
        drawing(&c, &b, &d, &heights, true),
    ] {
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions")
        };
        assert!(!pos.is_empty() && pos.iter().flatten().all(|v| v.is_finite()));
    }
}

const CHUNK: i32 = 16;
fn chunk((x, z): Cell) -> Cell {
    (x.div_euclid(CHUNK), z.div_euclid(CHUNK))
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(in crate::build) fn show(
    mut commands: Commands,
    p: Res<Planner>,
    v: Res<Village>,
    c: Res<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: Option<ResMut<Assets<StandardMaterial>>>,
    drawn: Query<(Entity, &Layer)>,
    mut cache: Local<Cache>,
) {
    let b = &p.board;
    let d = &v.ledger.district;
    let open = p.open && b.active;
    let epoch = v.layout_epoch;
    if d.is_empty() || c.cave.is_some() {
        if cache.built.take().is_some() {
            for (e, l) in &drawn {
                if matches!(l, Layer::Land(_)) {
                    commands.entity(e).despawn();
                }
            }
        }
    } else if let Some(mats) = mats
        && let Some(at) = roster::with_active(|r| {
            let id = &r.entries.get(player.index)?.id;
            session
                .0
                .world()
                .spatial_state(id)
                .map(|state| state.position())
        })
    {
        let center = chunk((at.x.div_euclid(10), at.z.div_euclid(10)));
        let stamp = (epoch, c.origin, center);
        if cache.built != Some(stamp) {
            let refresh = cache.built.is_none_or(|s| s.0 != epoch || s.1 != c.origin);
            cache.built = Some(stamp);
            let mut kept = std::collections::BTreeSet::new();
            for (e, l) in &drawn {
                if let Layer::Land(id) = *l {
                    if refresh || (id.0 - center.0).abs().max((id.1 - center.1).abs()) > 7 {
                        commands.entity(e).despawn();
                    } else {
                        kept.insert(id);
                    }
                }
            }
            let mut pieces = std::collections::BTreeMap::new();
            for (cell, kind) in d.near(
                (center.0 * CHUNK + CHUNK / 2, center.1 * CHUNK + CHUNK / 2),
                8 * CHUNK,
            ) {
                let key = chunk(cell);
                if kept.contains(&key) || (key.0 - center.0).abs().max((key.1 - center.1).abs()) > 7
                {
                    continue;
                }
                let k = pieces
                    .entry(key)
                    .or_insert_with(|| Kit::new(1., false, true));
                permanent(k, &c, d, cell, kind);
            }
            for (id, k) in pieces {
                commands.spawn((
                    Layer::Land(id),
                    stand::mesh_pair(meshes.add(k.mesh()), &mats),
                ));
            }
        }
    }
    if !open {
        if cache.paper.take().is_some() {
            for (e, l) in &drawn {
                if !matches!(l, Layer::Land(_)) {
                    commands.entity(e).despawn();
                }
            }
            cache.cursor = None;
        }
        return;
    }
    let Some(inks) = inks.as_mut() else {
        return;
    };
    let stamp = (epoch, c.origin, b.anchor, b.revision);
    let hover = (b.brush, b.from, b.hover);
    let grid = cache.paper != Some(stamp);
    if !grid && cache.cursor == Some(hover) {
        return;
    }
    if !inks.contains(&cache.ink) {
        cache.ink = inks.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
    }
    if cache
        .paper
        .is_none_or(|s| (s.0, s.1, s.2) != (epoch, c.origin, b.anchor))
    {
        cache.heights.clear();
        let (x, z) = b.anchor;
        for i in x - PAD..=x + SIDE + PAD {
            for j in z - PAD..=z + SIDE + PAD {
                cache.heights.push(point(&c, (i, j)).y);
            }
        }
    }
    cache.paper = Some(stamp);
    cache.cursor = Some(hover);
    for (e, l) in &drawn {
        if matches!(l, Layer::Cursor) || grid && matches!(l, Layer::Grid) {
            commands.entity(e).despawn();
        }
    }
    for (layer, cursor) in [(Layer::Grid, false), (Layer::Cursor, true)] {
        if (cursor && (b.hover.is_some() || b.via.is_some())) || (!cursor && grid) {
            let mesh = drawing(&c, b, d, &cache.heights, cursor);
            commands.spawn((
                layer,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(cache.ink.clone()),
                NotShadowCaster,
            ));
        }
    }
}
