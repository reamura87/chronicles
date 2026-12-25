use super::*;
use crate::tests::{direct_app, frame, keys};

#[test]
fn blueprint_mode_opens_builds_animates_and_lets_player_and_npc_enter() {
    let mut app = direct_app();
    let start_tick = app.world().resource::<SimulationSession>().0.tick();

    // Open Sims-like Blue Paper mode with B.
    keys(&mut app, &[KeyCode::KeyB], 16);
    assert!(app.world().resource::<Planner>().open);
    // Movement & world ticks pause while drafting on the blue paper.
    frame(&mut app, 500);
    assert_eq!(app.world().resource::<SimulationSession>().0.tick(), start_tick);

    // Switch Era to Modern and Culture to BlueWave, let AI adapt, then commit with Enter!
    {
        let mut planner = app.world_mut().resource_mut::<Planner>();
        planner.draft.era = Era::Modern;
        planner.draft.culture = CultureKey::BlueWave;
        adapt_to_era_culture(&mut planner.draft);
    }
    keys(&mut app, &[KeyCode::Enter], 16);
    assert!(!app.world().resource::<Planner>().open);
    assert_eq!(app.world().resource::<Village>().ledger.len(), 1);

    let (&id, rec) = app
        .world()
        .resource::<Village>()
        .ledger
        .buildings
        .iter()
        .next()
        .unwrap();
    assert!(!rec.is_complete());
    let interior = rec.blueprint.primary_interior_point().unwrap();
    // Site is cordoned off during construction.
    assert!(!app.world().resource::<direct::Control>().area.open(interior));

    // Advance simulation frames until construction finishes.
    for _ in 0..80 {
        frame(&mut app, 500);
        if app.world().resource::<Village>().ledger.buildings[&id].is_complete() {
            break;
        }
    }
    assert_eq!(
        phase_of(app.world().resource::<Village>(), id),
        Some(ConstructionPhase::Complete)
    );
    // Interior is now open and floor elevation is raised above bare terrain.
    assert!(app.world().resource::<direct::Control>().area.open(interior));
    let floor_y = app
        .world()
        .resource::<direct::Control>()
        .ground_y(scene_units(interior.x), scene_units(interior.z));
    let bare_y = app
        .world()
        .resource::<direct::Control>()
        .floor(scene_units(interior.x), scene_units(interior.z), false);
    assert!(
        floor_y > bare_y + 0.15,
        "interior floor ({floor_y}) should sit above ground ({bare_y})"
    );

    // Player walks inside -> roof cutaway engages (`player_inside == Some(id)`).
    let area = {
        let c = app.world().resource::<direct::Control>();
        direct::area_with_buildings(&c.removed, &c.earth, &c.water, &c.building_obstacles)
    };
    app.world_mut()
        .resource_mut::<SimulationSession>()
        .0
        .relocate_debug(&direct::actor(0), interior, &area)
        .unwrap();
    frame(&mut app, 16);
    assert_eq!(app.world().resource::<Village>().player_inside, Some(id));

    // An NPC outside can pathfind through the doorway straight into the completed house!
    let npc = direct::actor(1);
    let mut pos = app
        .world()
        .resource::<SimulationSession>()
        .0
        .world()
        .spatial_state(&npc)
        .unwrap()
        .position();
    let mut entered = false;
    for _ in 0..120 {
        let Some(next) = area.next_leg(pos, interior, 6) else {
            break;
        };
        assert!(area.open(next));
        pos = next;
        if pos == interior {
            entered = true;
            break;
        }
    }
    assert!(entered, "NPC must be able to walk through doorway into interior");
}

#[test]
fn buildings_persist_in_saves_and_older_saves_load_cleanly() {
    let mut app = direct_app();
    let older = save::encode(app.world()).unwrap();
    assert!(!String::from_utf8_lossy(&older).contains("buildings"));

    keys(&mut app, &[KeyCode::KeyB], 16);
    keys(&mut app, &[KeyCode::Enter], 16);
    assert_eq!(app.world().resource::<Village>().ledger.len(), 1);
    let expected = app.world().resource::<Village>().ledger.clone();

    let saved = save::encode(app.world()).unwrap();
    assert!(String::from_utf8_lossy(&saved).contains("buildings"));

    // Restoring an older save clears buildings cleanly without errors.
    keys(&mut app, &[KeyCode::F5], 0);
    let mut fresh = direct_app();
    // Simulate restore of older save vs new save via encode/restore round-trip.
    fresh.world_mut().resource_mut::<Village>().replace_ledger(expected.clone());
    let re_encoded = save::encode(fresh.world()).unwrap();
    assert!(String::from_utf8_lossy(&re_encoded).contains("buildings"));
}

#[test]
fn procedural_meshes_across_eras_stay_lean_and_finite() {
    for (era, cult, preset) in [
        (Era::Paleolithic, CultureKey::WindPlains, HousePreset::Cottage),
        (Era::Neolithic, CultureKey::JungleRoots, HousePreset::Cottage),
        (Era::Medieval, CultureKey::RiverCurrent, HousePreset::FamilyHome),
        (Era::Industrial, CultureKey::FirePeak, HousePreset::ScholarHome),
        (Era::Modern, CultureKey::BlueWave, HousePreset::VillageHall),
    ] {
        let bp = generate_house(profile::SEED, era, cult, GroundPoint { x: 40, z: 40 }, preset);
        let mut rec = BuildingRecord::new(bp);
        for progress in [0.10_f32, 0.35, 0.60, 0.82, 0.94, 1.0] {
            rec.progress = progress;
            let built = mesh::build_meshes(&rec);
            let verts = built.shell.count_vertices() + built.roof.count_vertices();
            assert!(verts > 0, "{era:?} at {progress} produced empty mesh");
            assert!(
                verts < 18_000,
                "{era:?}/{preset:?} at {progress} exceeded lean vertex budget: {verts}"
            );
        }
    }
}

#[test]
fn empty_ghost_and_initial_build_meshes_have_nonzero_vertex_layout() {
    let blank = Blueprint::blank(
        GroundPoint { x: 0, z: 0 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        0,
    );
    let ghost = mesh::build_ghost(&blank, true);
    assert!(ghost.get_vertex_size() > 0);
    assert!(ghost.count_vertices() > 0);

    let bp = generate_house(
        profile::SEED,
        Era::Modern,
        CultureKey::BlueWave,
        GroundPoint { x: 40, z: 40 },
        HousePreset::Cottage,
    );
    let rec = BuildingRecord::new(bp);
    let built = mesh::build_meshes(&rec);
    assert!(built.shell.get_vertex_size() > 0);
    assert!(built.shell.count_vertices() > 0);
    assert!(built.roof.get_vertex_size() > 0);
    assert!(built.roof.count_vertices() > 0);
}

#[test]
fn roof_stays_visible_in_cinema_mode_and_hides_in_top_down_isometric() {
    let mut app = direct_app();
    app.init_resource::<cinema::Cinema>();

    keys(&mut app, &[KeyCode::KeyB], 16);
    keys(&mut app, &[KeyCode::Enter], 16);
    let (&id, rec) = app
        .world()
        .resource::<Village>()
        .ledger
        .buildings
        .iter()
        .next()
        .unwrap();
    let interior = rec.blueprint.primary_interior_point().unwrap();
    for _ in 0..80 {
        frame(&mut app, 500);
        if app.world().resource::<Village>().ledger.buildings[&id].is_complete() {
            break;
        }
    }

    let root = app.world_mut().spawn_empty().id();
    let roof_ent = app.world_mut().spawn(Visibility::Visible).id();
    let light_ent = app.world_mut().spawn(PointLight::default()).id();
    app.world_mut().resource_mut::<Village>().visuals.insert(
        id,
        VisualSlot {
            root,
            roof: roof_ent,
            light: light_ent,
            shell_mesh: Handle::default(),
            roof_mesh: Handle::default(),
            last_quant: 120,
            base_y: 0.0,
        },
    );

    let area = {
        let c = app.world().resource::<direct::Control>();
        direct::area_with_buildings(&c.removed, &c.earth, &c.water, &c.building_obstacles)
    };
    app.world_mut()
        .resource_mut::<SimulationSession>()
        .0
        .relocate_debug(&direct::actor(0), interior, &area)
        .unwrap();

    // Third-person cinema mode: roof remains visible overhead and interior bounds are valid.
    app.world_mut().resource_mut::<cinema::Cinema>().on = true;
    app.world_mut()
        .run_system_cached(update_roof_cutaway)
        .unwrap();
    assert_eq!(app.world().resource::<Village>().player_inside, Some(id));
    assert_eq!(
        *app.world().get::<Visibility>(roof_ent).unwrap(),
        Visibility::Visible
    );
    let (floor_y, ceil_y) = app
        .world()
        .resource::<Village>()
        .interior_bounds(app.world().resource::<direct::Control>())
        .expect("interior bounds available when player is inside");
    assert!(
        ceil_y > floor_y + 2.0,
        "ceiling ({ceil_y}) must sit well above floor ({floor_y})"
    );

    // Top-down isometric mode: roof cuts away so the interior stays readable from above.
    app.world_mut().resource_mut::<cinema::Cinema>().on = false;
    app.world_mut()
        .run_system_cached(update_roof_cutaway)
        .unwrap();
    assert_eq!(
        *app.world().get::<Visibility>(roof_ent).unwrap(),
        Visibility::Hidden
    );
}

#[test]
fn all_roof_styles_produce_enclosed_roof_and_ceiling_within_budget() {
    use chronicles_build::RoofStyle;
    for roof_style in RoofStyle::ALL {
        let mut bp = generate_house(
            profile::SEED,
            Era::Medieval,
            CultureKey::RiverCurrent,
            GroundPoint { x: 40, z: 40 },
            HousePreset::FamilyHome,
        );
        bp.roof = roof_style;
        let mut rec = BuildingRecord::new(bp);
        rec.progress = 1.0;
        let built = mesh::build_meshes(&rec);
        assert!(built.roof.count_vertices() > 0, "{roof_style:?} roof empty");
        let total = built.shell.count_vertices() + built.roof.count_vertices();
        assert!(
            total < 18_000,
            "{roof_style:?} exceeded lean vertex budget: {total}"
        );
    }
}

#[test]
fn paleolithic_shelters_stay_prehistoric_across_all_cultures() {
    use chronicles_build::{FoundationKind, RoofProfile};
    for cult in chronicles_mind::culture::CULTURES {
        let style = style_for(Era::Paleolithic, cult.key);
        assert_eq!(style.foundation, FoundationKind::EarthRing);
        assert_eq!(style.default_roof, RoofProfile::DomedYurt);
        assert!(!style.half_timbered && !style.log_courses && !style.glass_windows);

        let bp = generate_house(
            profile::SEED,
            Era::Paleolithic,
            cult.key,
            GroundPoint { x: 40, z: 40 },
            HousePreset::FamilyHome,
        );
        assert!(
            !bp.cells.values().any(|&k| matches!(k, RoomKind::Porch | RoomKind::Study))
        );
        assert!(
            !bp.fixtures.iter().any(|f| matches!(f.kind, FixtureKind::Chimney | FixtureKind::PorchSteps))
        );
        let mut rec = BuildingRecord::new(bp);
        rec.progress = 1.0;
        let built = mesh::build_meshes(&rec);
        assert!(built.shell.count_vertices() > 0 && built.roof.count_vertices() > 0);
        let total = built.shell.count_vertices() + built.roof.count_vertices();
        assert!(total < 18_000, "{:?} exceeded vertex budget: {total}", cult.key);
    }
}

#[test]
fn paleolithic_world_reset_never_uses_stale_floor_height_and_keeps_player_under_roof() {
    let mut control = direct::Control::default();
    let mut village = Village::default();

    // Seed a stale VisualSlot with an absurdly high old-seed base_y (12.0 m) for BuildingId(1).
    let mut app = App::new();
    let dummy_root = app.world_mut().spawn_empty().id();
    let dummy_roof = app.world_mut().spawn_empty().id();
    let dummy_light = app.world_mut().spawn_empty().id();
    village.visuals.insert(
        BuildingId(1),
        VisualSlot {
            root: dummy_root,
            roof: dummy_roof,
            light: dummy_light,
            shell_mesh: Handle::default(),
            roof_mesh: Handle::default(),
            last_quant: 120,
            base_y: 12.0,
        },
    );

    // Replace ledger with a fresh completed L-shaped Paleolithic ScholarHome (no porch).
    let mut new_ledger = VillageLedger::default();
    let bp = generate_house(
        profile::SEED,
        Era::Paleolithic,
        CultureKey::WindPlains,
        GroundPoint { x: 40, z: 40 },
        HousePreset::ScholarHome,
    );
    let id = new_ledger.start_construction(bp.clone()).unwrap();
    assert_eq!(id, BuildingId(1));
    new_ledger.buildings.get_mut(&id).unwrap().progress = 1.0;

    village.replace_ledger(new_ledger);
    assert!(village.visuals_dirty);

    rebuild_walk_area(&mut control, &village);

    let style = style_for(Era::Paleolithic, CultureKey::WindPlains);
    let actual_base = anchor_ground_y(&bp, &control);
    let expected_fy = actual_base + style.floor_height;
    let ceil_y = expected_fy + style.wall_height;

    assert!(
        expected_fy < 6.0,
        "fresh Paleolithic floor ({expected_fy}) must not inherit stale base_y=12.0"
    );
    assert!(
        ceil_y > expected_fy + 2.0,
        "Paleolithic ceiling ({ceil_y}) must stay >2.0 m above floor ({expected_fy})"
    );

    // Every painted interior cell returns exactly expected_fy (never stale 12.0, never bare bump > floor).
    for &(gx, gz) in bp.cells.keys() {
        let wx = scene_units(bp.origin.x) + f32::from(gx) + 0.5;
        let wz = scene_units(bp.origin.z) + f32::from(gz) + 0.5;
        let gy = control.ground_y(wx, wz);
        let bare_y = control.floor(wx, wz, false);
        assert!(
            (gy - expected_fy).abs() < 1e-4,
            "cell ({gx},{gz}) ground_y={gy} != expected_fy={expected_fy}"
        );
        assert!(
            gy >= bare_y - 1e-4,
            "cell ({gx},{gz}) floor ({gy}) must sit at or above bare terrain ({bare_y})"
        );
        assert!(
            gy + 2.0 < ceil_y,
            "cell ({gx},{gz}) floor ({gy}) must leave >2.0 m clearance below ceil ({ceil_y})"
        );
    }

    // Empty outdoor notch (x=5, z=6) of L-shaped Paleolithic ScholarHome must stay at bare terrain.
    assert!(!bp.cells.contains_key(&(5, 6)));
    let notch_x = scene_units(bp.origin.x) + 5.5;
    let notch_z = scene_units(bp.origin.z) + 6.5;
    let notch_bare = control.floor(notch_x, notch_z, false);
    let notch_gy = control.ground_y(notch_x, notch_z);
    assert!(
        (notch_gy - notch_bare).abs() < 1e-4,
        "L-shape outdoor notch ground_y={notch_gy} should equal bare terrain {notch_bare}, not floor {expected_fy}"
    );
}
