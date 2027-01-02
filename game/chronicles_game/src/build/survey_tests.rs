use super::*;
use crate::tests::{direct_app, keys};
use chronicles_core::Tread;

fn editor() -> App {
    let mut app = direct_app();
    keys(&mut app, &[KeyCode::KeyB], 16);
    keys(&mut app, &[KeyCode::KeyV], 16);
    assert!(app.world().resource::<Planner>().board.active);
    app
}

#[test]
fn move_mirror_and_undo_a_stair_without_changing_the_deck() {
    let mut app = editor();
    keys(&mut app, &[KeyCode::KeyV], 16);
    let mut bp = Blueprint::blank(
        GroundPoint { x: 0, z: 0 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        3,
    );
    for x in 0..12 {
        for z in 0..12 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    bp.walls.insert(WallEdge::south(3, 11), WallKind::Doorway);
    app.world_mut().resource_mut::<Planner>().draft = bp;
    for key in [KeyCode::KeyJ, KeyCode::KeyJ, KeyCode::KeyM, KeyCode::KeyR] {
        keys(&mut app, &[key], 16);
    }
    let mut p = app.world_mut().resource_mut::<Planner>();
    assert_eq!(p.tool, Tool::Stair(StairShape::L, true));
    let (v, c) = (Village::default(), direct::Control::default());
    let at = |x, z| draft::Spot::at(Vec2::new(x, z)).unwrap();
    let tool = p.tool;
    p.does(tool, at(6.5, 6.5), at(6.5, 6.5), &v, &c);
    let first = p.draft.stair.unwrap();
    assert_eq!(first.up, Facing::West);
    assert_eq!(first.aside, Facing::South);
    p.change_floor(FloorAction::Up, &v, &c);
    let porch = Tool::Room(RoomKind::Porch);
    p.does(porch, at(12.5, 5.5), at(14.5, 7.5), &v, &c);
    p.does(
        Tool::Thing(FixtureKind::Bench),
        at(14.5, 6.5),
        at(14.5, 6.5),
        &v,
        &c,
    );
    p.draft.validate().unwrap();
    let upper = p.draft.upper.clone();
    p.does(
        Tool::Stair(StairShape::U, false),
        at(8.5, 4.5),
        at(8.5, 4.5),
        &v,
        &c,
    );
    assert_eq!(p.draft.stair.unwrap().shape, StairShape::U);
    assert_eq!(p.draft.upper, upper);
    p.undo();
    assert_eq!(p.draft.stair, Some(first));
    p.does(Tool::Erase, at(12.5, 5.5), at(14.5, 7.5), &v, &c);
    p.draft.validate().unwrap();
    assert_eq!(p.draft.projected_cells().count(), 144);
    p.draft.columns(|_, _, _| panic!("orphaned post"));
}

#[test]
fn edit_a_deck_by_keyboard_then_restore_automatic_fittings_and_undo() {
    let mut app = editor();
    keys(&mut app, &[KeyCode::KeyV], 16);
    let mut bp = Blueprint::blank(
        GroundPoint { x: 0, z: 0 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        5,
    );
    for x in 0..12 {
        for z in 0..12 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    bp.walls.insert(WallEdge::south(4, 11), WallKind::Doorway);
    bp.add_storey().unwrap();
    app.world_mut().resource_mut::<Planner>().draft = bp;
    keys(&mut app, &[KeyCode::PageUp], 16);
    let (v, c) = (Village::default(), direct::Control::default());
    let at = |x, z| draft::Spot::at(Vec2::new(x, z)).unwrap();
    let mut p = app.world_mut().resource_mut::<Planner>();
    p.does(
        Tool::Room(RoomKind::Porch),
        at(12.5, 4.5),
        at(14.5, 7.5),
        &v,
        &c,
    );
    let auto = p.draft.clone();
    keys(&mut app, &[KeyCode::KeyP], 16);
    let mut p = app.world_mut().resource_mut::<Planner>();
    let tool = p.tool;
    assert_eq!(tool, Tool::Post);
    p.does(tool, at(14.95, 4.95), at(14.95, 4.95), &v, &c);
    assert_ne!(p.draft, auto);
    keys(&mut app, &[KeyCode::KeyG], 16);
    let mut p = app.world_mut().resource_mut::<Planner>();
    let tool = p.tool;
    assert_eq!(tool, Tool::Guard);
    p.does(tool, at(14.95, 4.5), at(14.95, 6.5), &v, &c);
    let manual = p.draft.clone();
    let rails = manual.storey(1).rails();
    for z in 4..7 {
        assert!(!rails.contains(&WallEdge::east(14, z)));
    }
    assert!(rails.contains(&WallEdge::east(14, 7)));
    // Drag back from a missing edge towards an existing one.
    p.does(tool, at(14.95, 6.5), at(14.95, 4.5), &v, &c);
    assert_eq!(p.draft.storey(1).rails(), auto.storey(1).rails());
    p.does(tool, at(14.95, 6.5), at(14.95, 6.5), &v, &c);
    p.does(tool, at(14.95, 6.5), at(14.95, 4.5), &v, &c);
    assert_eq!(p.draft.storey(1).rails(), auto.storey(1).rails());
    p.does(tool, at(14.95, 6.5), at(14.95, 4.5), &v, &c);
    assert_eq!(p.draft, manual);
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyP], 16);
    assert_eq!(app.world().resource::<Planner>().draft, auto);
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyZ], 16);
    assert_eq!(app.world().resource::<Planner>().draft, manual);
}

#[test]
fn switching_levels_preserves_both_edits_and_history() {
    let mut app = editor();
    keys(&mut app, &[KeyCode::KeyV], 16);
    let mut bp = Blueprint::blank(
        GroundPoint { x: 10, z: 30 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        7,
    );
    for i in 0..13 {
        for j in 0..12 {
            bp.paint_cell(i, j, RoomKind::Hall);
        }
    }
    bp.walls.insert(WallEdge::south(5, 11), WallKind::Doorway);
    app.world_mut().resource_mut::<Planner>().draft = bp.clone();
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::PageUp], 16);
    let mut p = app.world_mut().resource_mut::<Planner>();
    assert_eq!(p.level, 1, "{}", p.status);
    let at = draft::Spot::at(Vec2::new(11.5, 6.5)).unwrap();
    p.does(
        Tool::Thing(FixtureKind::Desk),
        at,
        at,
        &Village::default(),
        &direct::Control::default(),
    );
    assert!(p.draft.fixtures.is_empty());
    assert_eq!(p.draft.storey(1).fixtures[0].cell, (11, 6));
    // A cupboard or a missing floor may never cut off the stairwell.
    let (x, z) = p.draft.stair.unwrap().accesses()[1];
    let landing = draft::Spot::at(Vec2::new(f32::from(x) + 0.5, f32::from(z) + 0.5)).unwrap();
    for tool in [Tool::Erase, Tool::Thing(FixtureKind::Shelf)] {
        p.does(
            tool,
            landing,
            landing,
            &Village::default(),
            &direct::Control::default(),
        );
        assert_eq!(p.draft.storey(1).fixtures.len(), 1);
        assert!(p.draft.level_cells(1).contains_key(&(x, z)));
    }
    let corner = draft::Spot::at(Vec2::new(12.5, 11.5)).unwrap();
    p.does(
        Tool::Erase,
        corner,
        corner,
        &Village::default(),
        &direct::Control::default(),
    );
    assert!(p.draft.cells.contains_key(&(12, 11)));
    assert!(!p.draft.level_cells(1).contains_key(&(12, 11)));
    keys(&mut app, &[KeyCode::PageDown], 16);
    assert_eq!(app.world().resource::<Planner>().level, 0);
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyZ], 16);
    let p = app.world().resource::<Planner>();
    assert_eq!(p.level, 1);
    assert!(p.draft.level_cells(1).contains_key(&(12, 11)));
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::PageDown], 16);
    assert_eq!(app.world().resource::<Planner>().draft, bp);
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyZ], 16);
    assert_eq!(
        app.world()
            .resource::<Planner>()
            .draft
            .storey(1)
            .fixtures
            .len(),
        1
    );
}

#[test]
fn an_unfunded_wall_cannot_spend_or_leave_a_partial_road() {
    let mut app = editor();
    let who = direct::actor(0);
    let before = app
        .world()
        .resource::<SimulationSession>()
        .0
        .world()
        .harvest
        .load(&who);
    let mut p = app.world_mut().resource_mut::<Planner>();
    p.board
        .edit(&District::default(), Brush::Wall, (8, 0), (24, 0));
    p.board
        .edit(&District::default(), Brush::Road, (8, 1), (8, 5));
    keys(&mut app, &[KeyCode::Enter], 16);
    let p = app.world().resource::<Planner>();
    assert!(p.open && p.status.contains("Bawa bahan"), "{}", p.status);
    assert!(app.world().resource::<Village>().ledger.district.is_empty());
    assert_eq!(
        app.world()
            .resource::<SimulationSession>()
            .0
            .world()
            .harvest
            .load(&who),
        before
    );
}

#[test]
fn a_gate_is_walkable_between_colliders_in_both_navigation_indices() {
    let mut app = editor();
    let c = app.world().resource::<direct::Control>();
    let (x, z) = (8..24)
        .flat_map(|i| (-15..15).map(move |j| (i, j)))
        .find(|&(x, z)| (-1..=1).all(|i| c.area.open(spot((x + i, z)))))
        .unwrap();
    let mut s = Sketch::default();
    s.put((x - 1, z), Land::Wall);
    s.put((x, z), Land::Gate);
    s.put((x + 1, z), Land::Wall);
    let plan = s
        .compose(
            &District::default(),
            Era::Medieval,
            CultureKey::RiverCurrent,
            42,
        )
        .unwrap();
    let mut v = Village::default();
    v.ledger.district = plan.ground;
    let mut c = app.world_mut().resource_mut::<direct::Control>();
    rebuild_walk_area(&mut c, &v);
    assert!(c.area.open(spot((x, z))));
    assert_eq!(c.lanes.at(spot((x, z))), Tread::Laid);
    let mut board = Board::default();
    board.edit(&v.ledger.district, Brush::Gate, (x, z), (x, z));
    let shut = board
        .sketch
        .compose(
            &v.ledger.district,
            Era::Medieval,
            CultureKey::RiverCurrent,
            42,
        )
        .unwrap();
    assert!(shut.materials.is_empty());
    assert_eq!(shut.ground.at((x, z)), Some(Land::ClosedGate));
    assert!(shut.ground.walls().any(|r| r.contains(spot((x, z)))));
    board.edit(&v.ledger.district, Brush::Gate, (x, z), (x, z));
    assert_eq!(board.sketch.paint[&(x, z)], Land::Gate);
    for i in [-1, 1] {
        let wall = spot((x + i, z));
        assert!(!c.area.open(wall));
        assert!(c.remote.blocks(spot((x, z)), wall));
    }
}

#[test]
fn drag_snap_undo_and_switch_preserve_the_house_and_use_world_coordinates() {
    let mut app = editor();
    let house = app.world().resource::<Planner>().draft.clone();
    keys(&mut app, &[KeyCode::KeyG], 16);
    let (a, b) = {
        let mut planner = app.world_mut().resource_mut::<Planner>();
        let board = &mut planner.board;
        let (a, b) = board.anchor;
        board.edit(&District::default(), Brush::Road, (a, b), (a + 4, b + 4));
        assert_eq!(board.sketch.paint.len(), 20);
        (a, b)
    };
    keys(&mut app, &[KeyCode::ArrowRight], 16);
    assert_eq!(app.world().resource::<Planner>().board.anchor, (a + 2, b));
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyZ], 16);
    assert!(app.world().resource::<Planner>().board.sketch.empty());
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyY], 16);
    keys(&mut app, &[KeyCode::Escape], 16);
    let p = app.world().resource::<Planner>();
    assert!(p.open && !p.board.active);
    assert_eq!(p.board.sketch.paint[&(a, b)], Land::Road);
    assert_eq!(p.draft, house);
}

#[test]
fn soil_is_balanced_across_the_whole_sketch_and_rejection_is_atomic() {
    let mut app = editor();
    let grade = app.world().resource::<direct::Control>().earth.clone();
    {
        let mut p = app.world_mut().resource_mut::<Planner>();
        p.board
            .edit(&District::default(), Brush::Fill, (8, 0), (8, 0));
        p.board
            .edit(&District::default(), Brush::Dig, (11, 0), (11, 0));
        p.board
            .edit(&District::default(), Brush::Road, (0, 0), (0, 0));
    }
    keys(&mut app, &[KeyCode::Enter], 16);
    assert!(app.world().resource::<Planner>().open);
    assert!(app.world().resource::<Village>().ledger.is_empty());
    assert_eq!(app.world().resource::<direct::Control>().earth, grade);
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyZ], 16);
    keys(&mut app, &[KeyCode::Enter], 16);
    let p = app.world().resource::<Planner>();
    assert!(!p.open, "{}", p.status);
    let earth = &app.world().resource::<direct::Control>().earth;
    assert_eq!(earth.soil(), grade.soil());
    assert_eq!(earth.vertex(8, 0), grade.vertex(8, 0) + 0.25);
    assert_eq!(earth.vertex(11, 0), grade.vertex(11, 0) - 0.25);
}

#[test]
fn a_road_and_field_survive_without_a_single_house() {
    let mut app = editor();
    let sites = {
        let c = app.world().resource::<direct::Control>();
        let v = app.world().resource::<Village>();
        let sim = &app.world().resource::<SimulationSession>().0;
        (8..22)
            .flat_map(|x| (-10..10).map(move |z| (x, z)))
            .filter(|&at| ground_ok(c, v, sim, at, Land::Field, None).is_ok())
            .take(2)
            .collect::<Vec<_>>()
    };
    let (road, field) = (sites[0], sites[1]);
    {
        let mut p = app.world_mut().resource_mut::<Planner>();
        p.board.edit(&District::default(), Brush::Road, road, road);
        p.board
            .edit(&District::default(), Brush::Field, field, field);
    }
    keys(&mut app, &[KeyCode::Enter], 16);
    let p = app.world().resource::<Planner>();
    assert!(!p.open, "{}", p.status);
    let bytes = save::encode(app.world()).unwrap();
    let mut fresh = direct_app();
    save::restore(fresh.world_mut(), &bytes).unwrap();
    let c = fresh.world().resource::<direct::Control>();
    let d = &fresh.world().resource::<Village>().ledger.district;
    assert_eq!(d.at(road), Some(Land::Road));
    assert_eq!(d.at(field), Some(Land::Field));
    assert!(c.water.field(field.0, field.1).is_some());
    assert!(c.paving.0.contains(&road));
    assert!(c.paving.1.contains(&road));
    assert_eq!(c.lanes.at(spot(road)), Tread::Laid);
}

#[test]
fn digging_after_drawing_a_road_cannot_leave_an_impassable_grade() {
    let app = editor();
    let c = app.world().resource::<direct::Control>();
    let v = app.world().resource::<Village>();
    let draft = &app.world().resource::<Planner>().draft;
    let mut sketch = Sketch::default();
    sketch.put((8, 0), Land::Road);
    sketch.raise((8, 0), -12);
    let result = plan_on_land(&sketch, draft, v, c);
    assert!(matches!(result,Err(why) if why.contains("memutus jalan")));
    assert_eq!(c.earth.steps(8, 0), 0);
}

#[test]
fn keyboard_turns_and_aligns_the_grid_without_moving_existing_work() {
    let mut app = editor();
    let centre = {
        let mut p = app.world_mut().resource_mut::<Planner>();
        let (x, z) = p.board.anchor;
        let at = (x + 20, z + 20);
        p.board.edit(
            &District::default(),
            Brush::Road,
            (x + 14, z + 14),
            (x + 26, z + 26),
        );
        p.board.hover = Some(at);
        at
    };
    let before = app.world().resource::<Planner>().board.sketch.clone();
    keys(&mut app, &[KeyCode::KeyT], 16);
    let angle = app.world().resource::<Planner>().board.degrees();
    assert_eq!(angle, 45);
    keys(&mut app, &[KeyCode::KeyR], 16);
    assert_eq!(app.world().resource::<Planner>().board.degrees(), 60);
    keys(&mut app, &[KeyCode::ShiftLeft, KeyCode::KeyR], 16);
    assert_eq!(app.world().resource::<Planner>().board.degrees(), 45);
    keys(&mut app, &[KeyCode::Home], 16);
    keys(&mut app, &[KeyCode::KeyC], 16);
    let b = &app.world().resource::<Planner>().board;
    assert_eq!(b.degrees(), 0);
    assert_eq!(b.brush, Brush::Contour);
    assert_eq!(b.sketch, before);
    assert_eq!(b.sketch.paint.get(&centre), Some(&Land::Road));
}

#[test]
fn the_route_under_the_cursor_is_the_one_used_by_residents_after_loading() {
    let mut app = editor();
    let c = app.world().resource::<direct::Control>();
    let v = app.world().resource::<Village>();
    let sim = &app.world().resource::<SimulationSession>().0;
    let (x, z) = (8..22)
        .flat_map(|x| (-14..14).map(move |z| (x, z)))
        .find(|&(a, b)| {
            (a..=a + 4).all(|i| {
                (b..=b + 2).all(|j| ground_ok(c, v, sim, (i, j), Land::Field, None).is_ok())
            })
        })
        .unwrap();
    let mut board = Board {
        anchor: (x - 20, z - 20),
        active: true,
        brush: Brush::Contour,
        ..default()
    };
    let mut mouse = ButtonInput::default();
    let bend = (x + 2, z + 2);
    let target = (x + 4, z);
    let scene = (v, c, sim);
    mouse.press(MouseButton::Left);
    assert!(!board.pointer(&mouse, false, Some(bend), 0., true, scene));
    assert_eq!(board.via, Some(bend));
    mouse.reset_all();
    mouse.press(MouseButton::Left);
    board.pointer(&mouse, false, Some((x, z)), 0., false, scene);
    mouse.clear();
    board.pointer(&mouse, false, Some(target), 0., false, scene);
    let mut preview = std::collections::BTreeSet::new();
    board.stroke(board.brush, (x, z), target, |cell| {
        preview.insert(cell);
    });
    assert!(preview.contains(&bend) && preview.contains(&target) && preview.contains(&(x, z)));
    mouse.release(MouseButton::Left);
    assert!(board.pointer(&mouse, false, Some(target), 0., false, scene));
    assert_eq!(
        board
            .sketch
            .paint
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        preview
    );
    app.world_mut().resource_mut::<Planner>().board = board;
    keys(&mut app, &[KeyCode::Enter], 16);
    let p = app.world().resource::<Planner>();
    assert!(!p.open, "{}", p.status);
    let bytes = save::encode(app.world()).unwrap();
    let mut fresh = direct_app();
    save::restore(fresh.world_mut(), &bytes).unwrap();
    let c = fresh.world().resource::<direct::Control>();
    for tile in preview {
        assert_eq!(c.lanes.at(spot(tile)), Tread::Laid);
        assert!(c.paving.1.contains(&tile));
    }
}

#[test]
fn a_house_faces_the_nearest_street_with_the_original_rooms_and_can_be_undone() {
    let mut app = editor();
    keys(&mut app, &[KeyCode::KeyV], 16);
    let mut house = Blueprint::blank(
        GroundPoint { x: 420, z: 420 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        45,
    );
    for i in 1..5 {
        for j in 2..6 {
            house.paint_cell(i, j, RoomKind::Hall);
        }
    }
    house.walls.insert(WallEdge::south(3, 5), WallKind::Doorway);
    house.fixtures.push(Fixture {
        cell: (1, 2),
        kind: FixtureKind::Chair,
        facing: Facing::East,
    });
    let mut road = Sketch::default();
    for i in 25..67 {
        road.put((i, i - 7), Land::Road);
        road.put((i, i - 8), Land::Road);
    }
    app.world_mut().resource_mut::<Village>().ledger.district = road
        .compose(&District::default(), house.era, house.culture, 42)
        .unwrap()
        .ground;
    app.world_mut().resource_mut::<Planner>().draft = house.clone();
    keys(&mut app, &[KeyCode::KeyF], 16);
    let p = &app.world().resource::<Planner>().draft;
    assert_eq!(p.bearing.degrees(), 225);
    assert_eq!(p.cells, house.cells);
    assert_eq!(p.walls, house.walls);
    assert_eq!(p.fixtures, house.fixtures);
    let middle = house.world_point(30, 40);
    assert_eq!(p.world_point(30, 40), middle);
    keys(&mut app, &[KeyCode::KeyR], 16);
    assert_eq!(
        app.world().resource::<Planner>().draft.bearing.degrees(),
        240
    );
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyZ], 16);
    keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyZ], 16);
    assert_eq!(app.world().resource::<Planner>().draft, house);
}

#[test]
fn the_rotated_floor_camera_and_cursor_share_the_mesh_frame() {
    let mut c = direct::Control::default();
    let mut v = Village::default();
    let mut bp = generate_house(
        12,
        Era::Medieval,
        CultureKey::RiverCurrent,
        GroundPoint { x: 120, z: 100 },
        HousePreset::ScholarHome,
    );
    bp.turn_to(37);
    let y = anchor_ground_y(&bp, &c) + style_for(bp.era, bp.culture).floor_height;
    let id = v.ledger.settle(bp.clone()).unwrap();
    let empty = Entity::PLACEHOLDER;
    let mut slot = stand::VisualSlot::new(empty, empty, empty, anchor_ground_y(&bp, &c));
    slot.sight = Some(sight::Sight::new(&bp));
    v.visuals.insert(id, slot);
    v.visuals_dirty = false;
    rebuild_walk_area(&mut c, &v);
    let at = c.local(bp.origin);
    let t = placed(&bp, Vec3::new(at.x, 0., at.y));
    for (&(i, j), kind) in &bp.cells {
        let q = t.transform_point(Vec3::new(f32::from(i) + 0.5, 0., f32::from(j) + 0.5));
        let cursor = inverse_axis(axis(&bp)).rotate(q.xz() - at);
        assert_eq!(draft::Spot::at(cursor).unwrap().cell, (i, j));
        assert!((c.ground_y(q.x, q.z) - y).abs() < 0.001);
        assert_eq!(c.roofs.covers(bp.cell_center(i, j)), kind.is_indoor());
        if kind.is_indoor() {
            assert!(v.room(&c, q).is_some());
        }
    }
    let corner = t.transform_point(Vec3::new(-1., 0., -1.));
    assert_eq!(
        c.remote.floor(
            c.global(corner.x.floor() as i32, corner.z.floor() as i32),
            corner.x,
            corner.z
        ),
        None
    );
}
#[test]
fn rotated_block_preserves_the_roof_and_wall_geometry_at_both_detail_levels() {
    let mut b = Board {
        anchor: (-20, -20),
        ..default()
    };
    b.turn(45);
    b.edit(&District::default(), Brush::House, (0, -6), (0, 5));
    b.turn(0);
    let plan = b
        .sketch
        .compose(
            &District::default(),
            Era::Medieval,
            CultureKey::RiverCurrent,
            41,
        )
        .unwrap();
    assert_eq!(plan.buildings.len(), 1);
    let bp = &plan.buildings[0];
    assert_eq!(bp.bearing.degrees(), 45);
    let local = bp.local_plan();
    let land = frame::Land::flat();
    for far in [false, true] {
        let build = |plan: &Blueprint| {
            if far {
                mesh::raise_far(plan, &land)
            } else {
                mesh::raise(plan, &land, 1., false, true)
            }
        };
        let a = build(&local);
        let b = build(bp);
        for (a, b) in [(&a.shell, &b.shell), (&a.roof, &b.roof)] {
            assert!(a.count_vertices() > 3);
            assert_eq!(
                a.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3(),
                b.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3()
            );
        }
    }
    let mut edited = bp.clone();
    let &(x, z) = bp.cells.keys().next().unwrap();
    let p = draft::Spot::at(Vec2::new(x as f32 + 0.5, z as f32 + 0.5)).unwrap();
    draft::apply(
        &mut edited,
        Tool::Room(RoomKind::Study),
        p,
        p,
        Facing::South,
    )
    .unwrap();
    assert_eq!(edited.cells[&(x, z)], RoomKind::Study);
    assert_eq!(edited.cell_center(x, z), bp.cell_center(x, z));
    assert_eq!(edited.bearing, bp.bearing);
}

#[test]
fn wings_share_the_hip_and_leave_the_courtyard_uncovered() {
    for u in [false, true] {
        let mut sketch = Sketch::default();
        for x in 0..9 {
            for z in 0..8 {
                if x < 3 || z < 3 || (u && x >= 6) {
                    sketch.put((x, z), Land::House);
                }
            }
        }
        let plan = sketch
            .compose(
                &District::default(),
                Era::Medieval,
                CultureKey::RiverCurrent,
                77,
            )
            .unwrap();
        let bp = &plan.buildings[0];
        let f = frame::Frame::new(bp);
        assert!(f.joined);
        let land = frame::Land::flat();
        for far in [false, true] {
            let m = if far {
                mesh::raise_far(bp, &land)
            } else {
                mesh::raise(bp, &land, 1., false, true)
            };
            let count = m.roof.count_vertices() + m.shell.count_vertices();
            assert!(
                count < if far { 24_000 } else { 110_000 },
                "wings {u} far {far} {count}"
            );
            let p = m
                .roof
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let ids = m.roof.indices().unwrap().iter().collect::<Vec<_>>();
            // Intersect an upright ray with the projected triangles of the
            // roof. A missing tile or an accidental span over a notch fails.
            let covered = |x: f32, z: f32| {
                let q = Vec2::new(x, z);
                ids.chunks_exact(3).any(|t| {
                    let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(p[t[i]]).xz() - q);
                    let area = (b - a).perp_dot(c - a);
                    area < -1e-6
                        && a.perp_dot(b) <= 0.
                        && b.perp_dot(c) <= 0.
                        && c.perp_dot(a) <= 0.
                })
            };
            for &(x, z) in bp.cells.keys() {
                assert!(covered(x as f32 + 0.37, z as f32 + 0.43));
            }
            assert!(!covered(4.23, 6.27));
            let ridge = f.plate + f.lift + 1.5 * f.pitch.tan();
            assert!(
                p.iter()
                    .any(|&[x, y, z]| x == 3. && z == 1.5 && (y - ridge).abs() < 0.001)
            );
        }
    }
}

#[test]
fn curved_house_aligns_pick_floor_shelter_and_mesh() {
    let mut sketch = Sketch::default();
    for (z, start) in [0, 1, 2, 3, 3, 2, 1, 0].into_iter().enumerate() {
        let z = z as i32 + 10;
        sketch.put((start + 9, z), Land::Road);
        for x in start + 10..start + 15 {
            sketch.put((x, z), Land::House);
        }
    }
    let plan = sketch
        .compose(
            &District::default(),
            Era::Medieval,
            CultureKey::RiverCurrent,
            29,
        )
        .unwrap();
    let mut bp = plan.buildings[0].clone();
    assert!(bp.frontage.is_some());
    let land = frame::Land::flat();
    for far in [false, true] {
        let m = if far {
            mesh::raise_far(&bp, &land)
        } else {
            mesh::raise(&bp, &land, 1., false, true)
        };
        let count = m.roof.count_vertices() + m.shell.count_vertices();
        assert!(
            count < if far { 24_000 } else { 110_000 },
            "bend far {far} {count}"
        );
        for piece in [&m.roof, &m.shell] {
            let p = piece
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let norm = piece
                .attribute(Mesh::ATTRIBUTE_NORMAL)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(p.iter().all(|&v| Vec3::from(v).is_finite()));
            assert!(norm.iter().all(|&v| Vec3::from(v).is_normalized()));
            assert!(piece.indices().unwrap().iter().all(|i| i < p.len()));
            assert!(p.iter().any(|&[x, _, z]| x > 6. && (3.0..=5.).contains(&z)));
        }
    }
    for degrees in [0, 37] {
        bp.turn_to(degrees);
        let mut v = Village::default();
        let mut c = direct::Control::default();
        let base = anchor_ground_y(&bp, &c);
        let y = base + style_for(bp.era, bp.culture).floor_height;
        let id = v.ledger.settle(bp.clone()).unwrap();
        let empty = Entity::PLACEHOLDER;
        let mut slot = stand::VisualSlot::new(empty, empty, empty, base);
        slot.sight = Some(sight::Sight::new(&bp));
        v.visuals.insert(id, slot);
        v.visuals_dirty = false;
        rebuild_walk_area(&mut c, &v);
        let at = c.local(bp.origin);
        for &(i, j) in bp.cells.keys() {
            let p = Vec2::new(i as f32 + 0.5, j as f32 + 0.5);
            let q = at + axis(&bp).rotate(shape(&bp, p));
            let spot =
                draft::Spot::at(unshape(&bp, inverse_axis(axis(&bp)).rotate(q - at))).unwrap();
            assert_eq!(spot.cell, (i, j));
            assert!((c.ground_y(q.x, q.y) - y).abs() < 0.001);
            assert!(v.room(&c, Vec3::new(q.x, y, q.y)).is_some());
            assert!(c.roofs.covers(bp.cell_center(i, j)));
        }
        let cut = bp.bearing.world(bp.origin, 5, 35);
        assert!(!c.roofs.covers(cut));
        let (x, z) = bp.exterior_entries()[0].inside;
        let p = bp.cell_center(x, z);
        assert!(!bp.walk_obstacles().iter().any(|r| r.contains(p)));
    }
}

#[test]
fn reloaded_diagonal_stakes_can_be_furnished_without_changing_their_bearing() {
    let mut app = direct_app();
    let mut bp = Blueprint::blank(
        GroundPoint { x: 0, z: 0 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        41,
    );
    for x in 0..4 {
        for z in 0..4 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    bp.walls.insert(WallEdge::north(1, 0), WallKind::Doorway);
    bp.turn_to(41);
    let c = app.world().resource::<direct::Control>();
    let v = app.world().resource::<Village>();
    let (pos, at) = (6..23)
        .flat_map(|x| (-14..14).map(move |z| (x, z)))
        .find_map(|(x, z)| {
            bp.origin = GroundPoint {
                x: x * 10,
                z: z * 10,
            };
            let p = bp.cell_center(1, -1);
            (c.area.open(p) && site_clear(&bp, c, v).is_ok()).then_some((bp.origin, p))
        })
        .unwrap();
    bp.origin = pos;
    let area = direct::area_with_buildings(&c.removed, &c.earth, &c.water, &c.building_obstacles);
    app.world_mut()
        .resource_mut::<SimulationSession>()
        .0
        .relocate_debug(&direct::actor(0), at, &area)
        .unwrap();
    let id = app
        .world_mut()
        .resource_mut::<Village>()
        .ledger
        .stake(bp.clone())
        .unwrap();
    let data = save::encode(app.world()).unwrap();
    let mut fresh = direct_app();
    save::restore(fresh.world_mut(), &data).unwrap();
    keys(&mut fresh, &[KeyCode::KeyB], 16);
    let mut planner = fresh.world_mut().resource_mut::<Planner>();
    assert_eq!(planner.editing, Some(id));
    assert_eq!(planner.draft.bearing, bp.bearing);
    let target = bp.cell_center(2, 2);
    let picked = inverse_axis(axis(&bp))
        .rotate(Vec2::new((target.x - pos.x) as f32, (target.z - pos.z) as f32) * 0.1);
    let spot = draft::Spot::at(picked).unwrap();
    draft::apply(
        &mut planner.draft,
        Tool::Thing(FixtureKind::Chair),
        spot,
        spot,
        Facing::East,
    )
    .unwrap();
    keys(&mut fresh, &[KeyCode::Enter], 16);
    let edited = &fresh.world().resource::<Village>().ledger.buildings[&id].blueprint;
    assert_eq!(edited.bearing, bp.bearing);
    assert_eq!(edited.walls, bp.walls);
    assert_eq!(edited.cell_center(2, 2), target);
    assert_eq!(edited.fixtures[0].cell, (2, 2));
}

#[test]
fn generated_houses_are_staked_as_normal_supply_sites() {
    let mut app = editor();
    let mut p = app.world_mut().resource_mut::<Planner>();
    let origin = p.draft.origin;
    let (x, z) = (origin.x.div_euclid(10), origin.z.div_euclid(10));
    p.board
        .edit(&District::default(), Brush::House, (x, z), (x + 3, z + 3));
    keys(&mut app, &[KeyCode::Enter], 16);
    let p = app.world().resource::<Planner>();
    assert!(!p.open, "{}", p.status);
    let v = app.world().resource::<Village>();
    let b = v.ledger.buildings.values().next().unwrap();
    assert!(b.is_plan() && !b.lacks().is_empty());
    assert_eq!(b.blueprint.cells.len(), 16);
}
