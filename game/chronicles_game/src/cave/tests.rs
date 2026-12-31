use super::*;
use crate::inventory::ItemKind;
#[test]
fn daylight_falls_off_through_the_bend_and_does_not_reach_overpasses() {
    let v = first();
    let samples = [0., 12., 18., 24., 34., 44.].map(|s| v.daylight(Vec2::new(s, 0.)));
    assert!(samples.windows(2).all(|w| w[0] > w[1]));
    assert_eq!(samples[0], 1.);
    assert_eq!(samples[5], 0.);
    assert!(v.daylight(Vec2::new(20., 10.)) < samples[2]);
    for level in 1..FLOORS {
        assert_eq!(v.layer(level).daylight(Vec2::ZERO), 0.);
    }
}

#[test]
fn mined_quartz_disappears_from_the_rendered_seam_batch() {
    let v = first().layer(2);
    let (node, _) = v
        .seams()
        .find(|(_, m)| *m == Mineral::Quartz)
        .expect("deep quartz");
    let p = node.position();
    let mut app = crate::tests::direct_app();
    let id = direct::actor(app.world().resource::<market::Player>().index);
    let mut control = app.world_mut().resource_mut::<direct::Control>();
    control.cave = Some(v);
    control.origin = planet::origin(p);
    app.world_mut()
        .resource_mut::<SimulationSession>()
        .0
        .relocate_debug(&id, p, &planet::bounds())
        .unwrap();
    let mut chunks = landscape::Chunks::default();
    chunks.stone = Some(default());
    app.insert_resource(chunks)
        .init_resource::<Assets<Mesh>>()
        .add_systems(Last, display);
    let render = |app: &mut App| {
        app.world_mut().run_schedule(Last);
        let w = app.world_mut();
        let mut query = w.query::<(&Mesh3d, &Name)>();
        let (mesh, _) = query
            .iter(w)
            .find(|(_, n)| n.as_str() == "Mineable veins")
            .unwrap();
        let handle = mesh.0.id();
        let mesh = w.resource::<Assets<Mesh>>().get(handle).unwrap();
        let bevy::render::mesh::VertexAttributeValues::Float32x2(uv) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0).unwrap()
        else {
            panic!("missing mineral class")
        };
        assert_eq!(mesh.count_vertices(), uv.len());
        (
            handle,
            uv.iter().filter(|v| (1.0..1.5).contains(&v[0])).count(),
        )
    };
    let mut last = render(&mut app);
    assert!(last.1 > 0);
    app.insert_resource(timber::Timber::with_debug_axe());
    use bevy::ecs::system::RunSystemOnce;
    let hit = |In(click): In<bool>,
               mut tool: ResMut<timber::Timber>,
               mut c: ResMut<direct::Control>,
               mut player: ResMut<market::Player>,
               mut session: ResMut<SimulationSession>| {
        tool.handle_input(
            &mut c,
            &mut player,
            &mut session.0,
            click,
            false,
            false,
            false,
        );
        if click {
            tool.advance_swing(1.2, &mut c);
        }
    };
    for _ in 0..3 {
        app.world_mut().run_system_once_with(hit, true).unwrap();
        let next = render(&mut app);
        assert!(next.1 < last.1);
        // Settlement on the next input frame must not respawn the batch.
        app.world_mut().run_system_once_with(hit, false).unwrap();
        assert_eq!(render(&mut app), next);
        last = next;
    }
    assert_eq!(
        ItemKind::Ore(Mineral::Quartz).count(
            &app.world().resource::<SimulationSession>().0,
            None,
            0
        ),
        1
    );
}
fn first() -> Cave {
    nearby(GroundPoint { x: 0, z: 0 }).expect("dry cave near the estuary")
}

#[test]
fn mining_preview_places_the_miner_on_a_reachable_side_of_the_requested_ore() {
    let cave = first();
    for (v, quartz) in [(cave, false), (cave.layer(2), true)] {
        let p = v.preview_deposit(quartz).unwrap();
        assert!(v.fits(p));
        assert!(v.seams().any(|(node, kind)| {
            node.in_reach(p) && node.position() != p && (kind == Mineral::Quartz) == quartz
        }));
    }
}

#[test]
fn mouth_readout_follows_the_corner_and_expands_without_moving() {
    let mut app = crate::tests::direct_app();
    app.init_resource::<studio::Editor>()
        .init_resource::<creation::Creation>()
        .init_resource::<overlay::Panel>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_systems(Last, guide);
    let world = app.world_mut();
    let corner = world.spawn((overlay::Corner, Node::default())).id();
    let actor = direct::actor(world.resource::<market::Player>().index);
    let at = first().point(-1., 0.);
    world
        .resource_mut::<SimulationSession>()
        .0
        .relocate_debug(&actor, at, &planet::bounds())
        .unwrap();
    world.resource_mut::<direct::Control>().fast = 0;
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Period);
    world.run_schedule(Last);
    let stack = world.get::<Children>(corner).unwrap()[0];
    let node = world.get::<Node>(stack).unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.top, Val::Percent(100.));
    assert_eq!(node.right, Val::Px(0.));
    let row = world.get::<Children>(stack).unwrap()[0];
    let label = world.get::<Children>(row).unwrap()[1];
    let compact = &world.get::<Text>(label).unwrap().0;
    assert!(compact.starts_with("Mulut gua  0 m"), "{compact}");
    assert_eq!(compact.lines().count(), 1);

    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world.resource_mut::<overlay::Panel>().shown = true;
    world.run_schedule(Last);
    assert!(world.get::<Text>(label).unwrap().contains("Masuk dari"));
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Period);
    world.run_schedule(Last);
    assert!(world.get_entity(stack).is_err());
}

#[test]
fn a_single_walk_reaches_the_tunnel_passes_under_the_hill_and_returns() {
    let cave = first();
    let mut engine = preview_engine(true);
    let player = direct::initialize(&mut engine);
    let id = direct::actor(player.index);
    let start = cave.point(-1., 0.);
    let mut c = direct::Control {
        origin: planet::origin(start),
        direction: GroundPoint {
            x: cave.axis.x,
            z: cave.axis.y,
        },
        ..default()
    };
    engine
        .relocate_debug(&id, start, &planet::bounds())
        .unwrap();
    let mut last: Option<f32> = None;
    for i in 0..=210 {
        let pos = engine.world().spatial_state(&id).unwrap().position();
        assert_eq!(pos, cave.point(-1. + i as f32 * 0.1, 0.));
        c.origin = planet::origin(pos);
        let q = c.local(pos);
        let y = c.own_ground(q.x, q.y);
        assert_eq!(c.cave.is_some(), i >= 10);
        if let Some(prev) = last {
            assert!((y - prev).abs() < 0.6);
        }
        if i >= 180 {
            assert!(c.floor(q.x, q.y, false) - y > 6.5);
        }
        last = Some(y);
        if i < 210 {
            c.walk(0, &mut engine, 0.05);
        }
    }
    c.direction = GroundPoint {
        x: -cave.axis.x,
        z: -cave.axis.y,
    };
    c.walk(0, &mut engine, 10.5);
    assert_eq!(engine.world().spatial_state(&id).unwrap().position(), start);
    assert_eq!(c.cave, None);
}

#[test]
fn every_seam_has_a_reachable_working_face_from_the_entrance() {
    let mut checked = 0;
    for x in -4..5 {
        for z in -4..5 {
            let Some(c) = at(IVec2::new(x, z) * CELL) else {
                continue;
            };
            checked += 1;
            let mut seen = std::collections::BTreeSet::new();
            let mut queue = std::collections::VecDeque::from([(0u8, 0, 0)]);
            let mut control = direct::Control::default();
            while let Some((level, s, t)) = queue.pop_front() {
                if !seen.insert((level, s, t)) {
                    continue;
                }
                let v = c.layer(level);
                let p = v.point(s as f32, t as f32);
                assert!(v.fits(p));
                control.cave = Some(v);
                for (x, y) in [(s - 1, t), (s + 1, t), (s, t - 1), (s, t + 1)] {
                    let next = v.point(x as f32, y as f32);
                    if let Some(Some(w)) = control.cave_step(p, next) {
                        if w.level != level {
                            assert_eq!(w.level.abs_diff(level), 1);
                            assert_eq!(control.cave_step(next, p), Some(Some(v)));
                            let q = v.uv_hand(v.position(next));
                            let joint = if v.level.min(w.level) == 0 {
                                network::FIRST
                            } else {
                                network::SECOND
                            };
                            assert!((q.y - joint.y).abs() <= 1. && (q.x - joint.x).abs() < 7.);
                        }
                        queue.push_back((w.level, x, y));
                    }
                }
            }
            let mut sites = std::collections::BTreeSet::new();
            for level in 0..FLOORS {
                let v = c.layer(level);
                assert!(seen.iter().filter(|&&(l, _, _)| l == level).count() > 800);
                assert!(v.seams().count() >= 10);
                for (node, kind) in v.seams() {
                    assert!(sites.insert(node), "{v:?} duplicate {node:?}");
                    assert_eq!(deposit(node), Some(kind));
                    assert!(v.fits(node.position()));
                    assert_eq!(v.layer((level + 1) % FLOORS).ore(node), None);
                    if kind == Mineral::Gold {
                        assert!(v.depth(v.position(node.position())) >= 24.);
                    }
                    let q = v.position(node.position()).round().as_ivec2();
                    assert!(
                        (-2..=2).any(|i| (-2..=2).any(|j| seen.contains(&(
                            level,
                            q.x + i,
                            q.y + j
                        )) && node
                            .in_reach(v.point((q.x + i) as f32, (q.y + j) as f32)))),
                        "{v:?} unreachable {kind:?} at {q:?}"
                    );
                }
            }
            for (site, kind) in c.old_outcrops() {
                assert!(valid_deposit(site, kind));
            }
            for s in 0..=16 {
                for t in [-6, 6] {
                    let p = metres(c.point(s as f32, t as f32));
                    assert_eq!(c.column(p, 32.).floor, 32., "open lip at {s} {t}");
                }
            }
        }
    }
    assert!(checked > 2);
}

#[test]
fn the_ramp_edges_match_and_the_overpass_stays_separate() {
    let c = first();
    for (level, bend) in [(0, network::FIRST), (1, network::SECOND)] {
        let upper = c.layer(level);
        let lower = c.layer(level + 1);
        for x in -7..=7 {
            let g = metres(c.waypoint(bend + Vec2::X * x as f32));
            let (a, b) = (upper.column(g, 100.), lower.column(g, 100.));
            assert!(
                (a.floor - b.floor).abs() < 0.001 && (a.roof - b.roof).abs() < 0.001,
                "{bend:?} offset {x}"
            );
        }
        let sign = if level == 0 { 1. } else { -1. };
        let mut walk = direct::Control {
            cave: Some(upper),
            ..default()
        };
        let mut p = c.waypoint(bend - Vec2::Y * sign * 12.);
        for d in (-119..=120).chain((-120..120).rev()) {
            let next = c.waypoint(bend + Vec2::Y * sign * (d as f32 * 0.1));
            walk.cave = walk.cave_step(p, next).unwrap();
            let v = walk.cave.unwrap();
            assert_eq!(v.level, level + u8::from(d >= 0));
            let q = walk.local(next);
            let (y, r) = walk.cavern(v, q.x, q.y);
            assert!(r - y > 2.6);
            p = next;
        }
        assert_eq!(walk.cave, Some(upper));
    }
    let p = c.point(2., 0.);
    let mut floor = 100.;
    for level in 0..FLOORS {
        let v = c.layer(level);
        assert!(v.fits(p));
        let col = v.column(metres(p), 100.);
        assert!(col.roof <= floor);
        floor = col.floor;
    }
    assert_eq!(Cave::restore(p, FLOORS), None);
}

#[test]
fn biome_and_cover_change_deposit_frequencies() {
    use Mineral::*;
    use biome::Zone::*;
    let abundance = |zone, depth, kind| {
        (0..1000)
            .filter(|i| deposits::mineral(zone, depth, *i as f32 / 1000.) == kind)
            .count()
    };
    assert_eq!(abundance(Alpine, 15., Gold), 0);
    assert!(abundance(Alpine, 59., Gold) > abundance(Alpine, 37., Gold));
    assert!(abundance(Temperate, 12., Coal) > abundance(Temperate, 59., Coal));
    assert!(abundance(Temperate, 12., Coal) > abundance(Desert, 12., Coal));
    assert!(abundance(Badlands, 16., Copper) > abundance(Tundra, 16., Copper));
    assert!(abundance(Tundra, 38., Quartz) > abundance(Badlands, 38., Quartz));
}

#[test]
fn deep_save_retains_the_correct_sheet_at_an_overpass() {
    let v = first().layer(2);
    let p = v.point(2., 0.);
    let mut app = crate::tests::direct_app();
    let actor = direct::actor(app.world().resource::<market::Player>().index);
    app.world_mut()
        .resource_mut::<SimulationSession>()
        .0
        .relocate_debug(&actor, p, &planet::bounds())
        .unwrap();
    let mut c = app.world_mut().resource_mut::<direct::Control>();
    c.origin = planet::origin(p);
    c.cave = Some(v);
    let bytes = save::encode(app.world()).unwrap();
    app.world_mut().resource_mut::<direct::Control>().cave = None;
    save::restore(app.world_mut(), &bytes).unwrap();
    assert_eq!(app.world().resource::<direct::Control>().cave, Some(v));
}

#[test]
fn pick_requires_three_impacts_and_depletion_survives_save_and_reload() {
    let v = first();
    let (node, kind) = v.seams().next().unwrap();
    let uv = v.position(node.position());
    let p = v.point(uv.x, uv.y - uv.y.signum() * 0.95);
    assert!(v.fits(p));
    let mut app = crate::tests::direct_app();
    let mut session = app
        .world_mut()
        .remove_resource::<SimulationSession>()
        .unwrap();
    let mut c = app
        .world_mut()
        .remove_resource::<direct::Control>()
        .unwrap();
    let mut player = app.world_mut().remove_resource::<market::Player>().unwrap();
    let id = direct::actor(player.index);
    session.0.relocate_debug(&id, p, &planet::bounds()).unwrap();
    c.cave = Some(v);
    c.origin = planet::origin(p);
    let mut t = timber::Timber::default();
    t.handle_input(
        &mut c,
        &mut player,
        &mut session.0,
        true,
        false,
        false,
        false,
    );
    assert!(t.active_act().is_none());
    t.debug_axe = true;
    for i in 0..3 {
        t.handle_input(
            &mut c,
            &mut player,
            &mut session.0,
            true,
            false,
            false,
            false,
        );
        assert!(t.active_act().is_some());
        assert_eq!(t.mining_progress(node), i);
        t.advance_swing(1.2, &mut c);
        assert_eq!(t.mining_progress(node), i + 1);
        t.handle_input(
            &mut c,
            &mut player,
            &mut session.0,
            false,
            false,
            false,
            false,
        );
        assert_eq!(
            ItemKind::Ore(kind).count(&session.0, None, 0),
            u32::from(i == 2)
        );
        assert_eq!(t.mining_progress(node), (i + 1) % 3);
    }
    assert!(session.0.mine_deposit(&id, node, deposit).is_err());
    assert!(session.0.world().harvest_valid());
    app.insert_resource(c)
        .insert_resource(player)
        .insert_resource(session);
    let bytes = save::encode(app.world()).unwrap();
    app.world_mut().resource_mut::<direct::Control>().cave = None;
    save::restore(app.world_mut(), &bytes).unwrap();
    assert_eq!(app.world().resource::<direct::Control>().cave, Some(v));
    let engine = &app.world().resource::<SimulationSession>().0;
    assert_eq!(ItemKind::Ore(kind).count(engine, None, 0), 1);
    assert!(engine.world().harvest.exhausted(node));
    assert_eq!(v.nearest(engine, p), None);
}

#[test]
fn mountain_belts_have_dry_reachable_caves_with_ore_and_continuous_pastures() {
    for seed in [4217, 7385, 91238] {
        terrain::elsewhere(Some(seed));
        let v = Cave::highland().unwrap_or_else(|| panic!("no upland cave for {seed}"));
        assert!(v.highland_approach());
        assert_eq!(at(v.mouth), Some(v));
        assert_eq!(Cave::highland(), Some(v));
        assert!(v.seams().count() > 0);
        let start = v.point(-4., 0.);
        let mut c = direct::Control {
            origin: planet::origin(start),
            ..default()
        };
        let mut p = start;
        for step in (-39..=210).chain((-40..210).rev()) {
            let q = v.point(step as f32 / 10., 0.);
            c.cave = c.cave_step(p, q).expect("entrance path");
            assert_eq!(c.cave.is_some(), step >= 0);
            p = q;
        }
        assert_eq!(p, start);
        let mut exposed = 0;
        let mut meadow = 0;
        for x in (-48..=48).step_by(4) {
            for z in (-48..=48).step_by(4) {
                let p = v.mouth + IVec2::new(x, z);
                let s = c.surface(p);
                let h = highlands::habitat(&c, p, s.site);
                exposed += usize::from(h.rock > 0.55);
                meadow += usize::from(h.grass > 0.15);
                assert!(s.site.bed.is_finite());
            }
        }
        assert!(exposed > 0, "no crags at {seed}");
        if seed == 4217 {
            assert!(meadow > 0, "no upland pasture");
        }
        terrain::elsewhere(None);
    }
}

#[test]
fn walkable_mountain_above_the_estuary_survives_origin_changes() {
    let mut c = direct::Control::default();
    let inland = if land().is_classic() {
        Vec2::NEG_Y
    } else {
        -land().geo().coast_dir
    };
    let mut summit = 0_f32;
    for s in (400..4200).step_by(32) {
        let at = (inland * s as f32).round().as_ivec2();
        let p = GroundPoint {
            x: at.x * 10,
            z: at.y * 10,
        };
        c.origin = planet::origin(p);
        let q = c.local(p);
        let y = c.vertex(q.x as i32, q.y as i32);
        if !c.afloat(q.x, q.y) {
            assert!((c.own_ground(q.x, q.y) - y).abs() < 0.17);
            summit = summit.max(y);
        }
    }
    assert!(summit > 220., "summit {summit}");
}
