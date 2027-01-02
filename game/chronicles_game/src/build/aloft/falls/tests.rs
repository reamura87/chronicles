use super::*;
use chronicles_mind::culture::CultureKey;

fn tower(catch: bool) -> Blueprint {
    let mut bp = Blueprint::blank(
        GroundPoint { x: 0, z: 0 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        6,
    );
    for x in 1..=12 {
        for z in 1..=12 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    bp.walls.insert(WallEdge::south(4, 12), WallKind::Doorway);
    bp.place_stair(Flight::manual(
        (3, 3),
        Facing::East,
        StairShape::Straight,
        false,
    ))
    .unwrap();
    for k in 1..=3 {
        if k > 1 {
            bp.add_storey().unwrap();
        }
        if k != 3 && !(k == 2 && catch) {
            continue;
        }
        let mut up = bp.storey(k);
        for x in 13..=if k == 3 { 15 } else { 17 } {
            for z in 5..9 {
                up.paint_cell(x, z, RoomKind::Porch);
            }
        }
        up.walls.insert(WallEdge::east(12, 6), WallKind::Doorway);
        bp.project_storey(k, up).unwrap();
    }
    bp.validate().unwrap();
    bp
}

fn walker(bp: &Blueprint, i: usize) -> Aloft {
    let area = WalkArea {
        bounds: bp.footprint_rect(30).unwrap(),
        obstacles: bp.walk_obstacles(),
    };
    let mut a = Aloft::new(BuildingId(7), bp, 0., i, &area).unwrap();
    a.high = 3.;
    a
}

#[test]
fn a_helper_cannot_reach_through_a_ceiling_or_between_buildings() {
    let bp = tower(true);
    let mut control = direct::Control::default();
    assert!(control.shared_floor(0, 1).is_some());
    control.aloft = Some(Box::new(walker(&bp, 0)));
    assert!(control.shared_floor(0, 1).is_none());
    control.occupants.insert(1, walker(&bp, 1));
    assert!(control.shared_floor(0, 1).is_some());
    control.occupants.get_mut(&1).unwrap().high = 2.;
    assert!(control.shared_floor(0, 1).is_none());
    let helper = control.occupants.get_mut(&1).unwrap();
    helper.high = 3.;
    helper.house = BuildingId(8);
    assert!(control.shared_floor(0, 1).is_none());
}

#[test]
fn an_opening_lands_on_the_first_surface_and_closed_rails_block() {
    for catch in [false, true] {
        let mut bp = tower(catch);
        let edge = WallEdge::east(15, 6);
        let from = bp.world_point(159, 65);
        let to = bp.world_point(160, 65);
        assert!(!walker(&bp, 0).area().open(to));
        bp.flip_guards(3, [edge]).unwrap();
        let mut a = walker(&bp, 0);
        assert!(a.area().open(to));
        a.walked(from, to);
        let f = a.fall.unwrap();
        assert_eq!(f.ground, !catch);
        assert_eq!(f.landing, if catch { 2. } else { 0. });
        assert_eq!(a.floor_at(world(to)), Some(3. * bp.rise()));
        let mut c = direct::Control::default();
        c.building_floors.push(([-100., -100., 100., 100.], 0.));
        assert_eq!(a.advance(&c, f.duration() * 0.5), None);
        let y = a.floor_at(world(to)).unwrap();
        assert!((y - (f.start - 0.25 * f.distance())).abs() < 0.001);
        let impact = a.advance(&c, f.duration()).unwrap();
        assert!(if catch { impact < 0.5 } else { impact == 1. });
        assert_eq!(a.advance(&c, 2.), None);
        assert!(!a.falling());
        assert_eq!(a.storey(), if catch { 2 } else { 0 });
    }
}

#[test]
fn an_open_stair_side_catches_a_fall_on_the_treads() {
    let mut bp = tower(false);
    let edge = WallEdge::north(4, 3);
    let from = bp.world_point(45, 29);
    let to = bp.world_point(45, 30);
    assert!(!walker(&bp, 0).area().open(to));
    bp.flip_guards(3, [edge]).unwrap();
    bp.validate().unwrap();
    let mut a = walker(&bp, 0);
    assert!(a.area().open(to));
    a.walked(from, to);
    let f = a.fall.unwrap();
    assert!(f.landing > 2. && f.landing < 3.);
    assert_eq!(
        f.landing,
        2. + bp.flight_from(2).unwrap().height(4.5, 3.).unwrap()
    );
    let c = direct::Control::default();
    let depth = a.advance(&c, 2.).unwrap();
    assert!(depth > 0. && depth < 1. / 3.);
    assert_eq!(a.high, f.landing);
    // Moving the stair removes an old gap, and the landing remains open.
    bp.place_stair_from(
        2,
        Flight::manual((6, 7), Facing::South, StairShape::L, false),
    )
    .unwrap();
    assert_eq!(bp.gaps_on(3).count(), 0);
    bp.validate().unwrap();
}

#[test]
fn walking_off_an_edge_then_reloading_in_midair_preserves_one_impact() {
    let mut app = crate::tests::direct_app();
    let mut bp = tower(true);
    bp.flip_guards(3, [WallEdge::east(15, 6)]).unwrap();
    let mut a = walker(&bp, 0);
    let edge = bp.world_point(159, 65);
    let mut village = app.world_mut().resource_mut::<Village>();
    let id = village.ledger.start_construction(bp).unwrap();
    village.ledger.buildings.get_mut(&id).unwrap().progress = 1.;
    a.house = id;
    let mut control = app
        .world_mut()
        .remove_resource::<direct::Control>()
        .unwrap();
    control.aloft = Some(Box::new(a));
    control.direction = GroundPoint { x: 1, z: 0 };
    let mut sim = app
        .world_mut()
        .remove_resource::<SimulationSession>()
        .unwrap();
    let mut f = folk::Folk::new(&sim.0);
    assert!(
        sim.0
            .relocate_debug(&direct::actor(0), edge, &planet::bounds())
            .unwrap()
    );
    control.walk(0, &mut sim.0, 0.25);
    assert!(control.aloft.as_ref().unwrap().falling());
    assert_eq!(
        sim.0
            .world()
            .spatial_state(&direct::actor(0))
            .unwrap()
            .position()
            .x,
        edge.x + 1
    );
    control.advance_falls(&mut sim.0, Some(&mut f), 0.1);
    app.insert_resource(sim)
        .insert_resource(control)
        .insert_resource(f);
    let bytes = save::encode(app.world()).unwrap();
    save::restore(app.world_mut(), &bytes).unwrap();
    let mut control = app
        .world_mut()
        .remove_resource::<direct::Control>()
        .unwrap();
    let mut sim = app
        .world_mut()
        .remove_resource::<SimulationSession>()
        .unwrap();
    let mut f = app.world_mut().remove_resource::<folk::Folk>().unwrap();
    assert_eq!(control.aloft.as_ref().unwrap().fall.unwrap().elapsed, 0.1);
    control.advance_falls(&mut sim.0, Some(&mut f), 2.);
    assert_eq!(control.storey(), Some((id, 2)));
    assert_eq!(f.society.get(f.mind(0)).unwrap().body.wounds.len(), 1);
    app.insert_resource(sim)
        .insert_resource(control)
        .insert_resource(f);
    let landed = save::encode(app.world()).unwrap();
    save::restore(app.world_mut(), &landed).unwrap();
    let c = app.world().resource::<direct::Control>();
    assert_eq!(c.storey(), Some((id, 2)));
    assert!(!c.aloft.as_ref().unwrap().falling());
}

#[test]
fn player_and_npc_receive_one_wound_each_only_on_contact() {
    let mut sim = preview_engine(true);
    direct::initialize(&mut sim);
    let mut folk = folk::Folk::new(&sim);
    let mut c = direct::Control::default();
    c.building_floors.push(([-100., -100., 100., 100.], 0.));
    for i in 0..2 {
        let mut bp = tower(i == 1);
        bp.flip_guards(3, [WallEdge::east(15, 6)]).unwrap();
        let mut a = walker(&bp, i);
        a.walked(bp.world_point(159, 65), bp.world_point(160, 65));
        if i == 0 {
            c.aloft = Some(Box::new(a));
        } else {
            c.occupants.insert(i, a);
        }
    }
    let wounds = |f: &folk::Folk, i| {
        f.society
            .get(f.mind(i))
            .unwrap()
            .body
            .wounds
            .iter()
            .filter(|w| w.cause == Cause::Fall)
            .map(|w| w.depth)
            .collect::<Vec<_>>()
    };
    sim.execute(SimulationCommand::Pause).unwrap();
    c.advance_falls(&mut sim, Some(&mut folk), 2.);
    sim.execute(SimulationCommand::Resume).unwrap();
    c.advance_falls(&mut sim, Some(&mut folk), 0.1);
    for i in 0..2 {
        assert!(wounds(&folk, i).is_empty());
    }
    for _ in 0..3 {
        c.advance_falls(&mut sim, Some(&mut folk), 1.);
    }
    for i in 0..2 {
        assert_eq!(wounds(&folk, i).len(), 1);
        assert!(
            sim.world()
                .character_life(&direct::actor(i))
                .unwrap()
                .health
                < 100
        );
        assert!(
            sim.world()
                .health_conditions(&direct::actor(i))
                .unwrap()
                .values()
                .any(|condition| condition.is_active())
        );
    }
    assert!(wounds(&folk, 0)[0] > wounds(&folk, 1)[0]);
    assert!(folk.condition(0).fall.critical() && c.lies);
    assert!(folk.condition(0).fracture > 0.);
    assert_eq!(folk.condition(1).fracture, 0.);
    assert!(!folk.condition(1).faint);
}

#[test]
fn a_companion_walks_each_landing_then_can_step_through_a_real_gap() {
    let mut bp = tower(false);
    bp.flip_guards(3, [WallEdge::east(15, 6)]).unwrap();
    let mut c = direct::Control {
        aloft: Some(Box::new(walker(&bp, 0))),
        ..default()
    };
    let mut at = bp.flight_from(0).unwrap().landings(&bp)[0];
    for _ in 0..30 {
        let Some(next) = c.stair_goal(1, at, true) else {
            break;
        };
        let a = c.occupants.get_mut(&1).unwrap();
        assert!(a.area().open(next));
        a.walked(at, next);
        assert!(!a.falling());
        at = next;
    }
    let a = c.occupants.get_mut(&1).unwrap();
    assert_eq!(a.high, 3.);
    let from = bp.world_point(155, 65);
    let to = bp.world_point(175, 65);
    let pace = a.stair_pace(from, to, 16);
    assert_eq!(pace, 5);
    a.walked(from, from.road_step(to, pace));
    assert!(a.falling());
    assert!(!c.aloft.as_ref().unwrap().falling());
}

#[test]
fn remote_balcony_and_stair_collisions_use_the_house_frame() {
    let mut bp = tower(false);
    bp.origin.x = terrain::LIMIT + 200;
    bp.turn_to(90);
    bp.flip_guards(3, [WallEdge::east(15, 6), WallEdge::north(5, 3)])
        .unwrap();
    let outside = WalkArea {
        bounds: tower(false).footprint_rect(1).unwrap(),
        obstacles: vec![],
    };
    let mut a = Aloft::new(BuildingId(1), &bp, 0., 0, &outside).unwrap();
    assert!(a.area().open(bp.flight_from(0).unwrap().landings(&bp)[0]));
    a.high = 2.7;
    assert!(a.climbs_lip(bp.world_point(55, 31), bp.world_point(55, 29)));
    a.high = 3.;
    a.walked(bp.world_point(159, 65), bp.world_point(161, 65));
    assert!(a.falling());
}
