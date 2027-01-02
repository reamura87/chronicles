use super::*;
use chronicles_core::harvest::{
    NodeId, Source,
    load::{Load, Loose},
};
use chronicles_sim::company::Order;

#[path = "duties_food.rs"]
mod food;

struct Camp {
    r: roster::Roster,
    sim: SimulationEngine,
    c: direct::Control,
    v: build::Village,
    f: folk::Folk,
    leader: CharacterId,
    worker: CharacterId,
}

fn point(x: i32, z: i32) -> GroundPoint {
    GroundPoint { x, z }
}

impl Camp {
    fn store(&mut self, origin: GroundPoint) -> BuildingId {
        let mut bp = chronicles_build::generate_house(
            5,
            self.r.era,
            self.r.culture,
            origin,
            chronicles_build::HousePreset::Cottage,
        );
        *bp.cells.values_mut().next().unwrap() = chronicles_build::RoomKind::Storage;
        let id = self.v.ledger.stake(bp).unwrap();
        let b = self.v.ledger.buildings.get_mut(&id).unwrap();
        b.stock.as_mut().unwrap().brought = chronicles_build::bill(&b.blueprint);
        b.progress = 1.;
        id
    }
    fn new() -> Self {
        let (r, mut sim, mut c, _, mut f) = roster::build_procedural_world(4217, 4);
        r.activate();
        let [leader, worker] = [0, 1].map(direct::actor);
        c.area.obstacles.clear();
        c.sites.clear();
        c.removed.clear();
        c.building_obstacles.clear();
        for (who, x) in [(&leader, 0), (&worker, 10)] {
            sim.relocate_debug(who, point(x, 0), &planet::bounds())
                .unwrap();
        }
        assert!(f.company.order(&sim, &leader, &worker, Order::Join, 22));
        Self {
            r,
            sim,
            c,
            v: default(),
            f,
            leader,
            worker,
        }
    }

    fn assign(&mut self, role: Role) {
        assert!(self.f.company.order(
            &self.sim,
            &self.leader,
            &self.worker,
            Order::Assign(role),
            22
        ));
        self.f.escort.clear(1);
    }

    fn tick(&mut self) {
        self.sim.advance();
        advance(
            &mut self.sim,
            &self.r,
            &mut self.f,
            &mut self.c,
            Some(&mut self.v),
            0,
            &tests::state(),
        );
    }

    fn place(&mut self, source: Source, x: i32, z: i32) -> NodeId {
        let n = NodeId {
            seed: terrain::land().0,
            source,
            x,
            z,
        };
        self.c.sites.insert(n);
        self.c.area.obstacles.push(direct::rect(x, z, 5, 5));
        n
    }

    fn worker_at(&self) -> GroundPoint {
        self.sim
            .world()
            .spatial_state(&self.worker)
            .unwrap()
            .position()
    }
}

#[test]
fn a_miner_enters_the_cave_works_the_lower_gallery_and_returns_to_the_store() {
    let mut app = crate::tests::direct_app();
    app.edit_schedule(Update, |s| {
        s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
    });
    let mut a = Camp::new();
    let v = cave::nearby(point(0, 0)).unwrap();
    let mouth = v.point(0., 0.);
    let store = a.store(point(mouth.x + 100, mouth.z + 60));
    // Leave just the deep floor. Going to the same coordinates on the
    // hillside or in either of the two upper passages cannot produce ore.
    for level in 0..2 {
        let layer = v.layer(level);
        for (node, _) in layer.seams() {
            a.sim
                .relocate_debug(&a.leader, node.position(), &planet::bounds())
                .unwrap();
            a.sim
                .mine_deposit(&a.leader, node, |n| layer.ore(n))
                .unwrap();
        }
    }
    a.sim
        .relocate_debug(&a.leader, v.point(-1., 0.), &planet::bounds())
        .unwrap();
    a.sim
        .relocate_debug(&a.worker, mouth, &planet::bounds())
        .unwrap();
    a.assign(Role::CaveMiner);
    let mut levels = [false; 3];
    let mut restored = false;
    let mut receipt = None;
    for _ in 0..2200 {
        let before = a.worker_at();
        a.tick();
        assert!(before.distance_squared(a.worker_at()) <= 17 * 17);
        if let Some(level) = a.f.company.level(&a.worker) {
            levels[level as usize] = true;
            if a.f.escort.tool(1).is_some() {
                let pick = a.f.escort.work(1, &a.c, 0.).unwrap().at;
                let (floor, roof) = a.c.cavern(v.layer(level), pick.x, pick.z);
                assert!(pick.y > floor && pick.y < roof);
            }
            assert!(
                v.layer(level).fits(a.worker_at()),
                "off passage {:?} at {level}",
                v.position(a.worker_at())
            );
            if !restored && let Some(n) = a.f.company.haul(&a.sim, &a.worker).ore {
                assert_eq!(level, 2);
                assert!(a.sim.world().harvest.exhausted(n));
                receipt = Some(n);
                a.f = serde_json::from_str(&serde_json::to_string(&a.f).unwrap()).unwrap();
                assert!(a.f.company.valid(&a.sim));
                restored = true;
            }
        }
        if a.sim
            .world()
            .harvest
            .stored_minerals(store.0)
            .next()
            .is_some()
        {
            break;
        }
    }
    assert!(
        restored && levels == [true; 3],
        "{levels:?}, worker {:?}",
        a.worker_at()
    );
    assert_eq!(a.f.company.level(&a.worker), None);
    let node = receipt.unwrap();
    let kind = v.layer(2).ore(node).unwrap();
    assert!(a.sim.world().harvest.exhausted(node));
    assert_eq!(
        a.sim
            .world()
            .harvest
            .stored_minerals(store.0)
            .collect::<Vec<_>>(),
        [kind]
    );
    let old = a.sim.world().harvest.mineral_count(&a.leader, kind);
    let at = a.worker_at();
    a.sim
        .relocate_debug(&a.leader, at, &planet::bounds())
        .unwrap();
    assert!(build::warehouse::valid(&a.v.ledger, &a.sim));
    app.insert_resource(a.r)
        .insert_resource(SimulationSession(a.sim))
        .insert_resource(a.c)
        .insert_resource(a.f)
        .insert_resource(a.v);
    let bytes = save::encode(app.world()).unwrap();
    save::restore(app.world_mut(), &bytes).unwrap();
    crate::tests::keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyE], 16);
    assert!(
        app.world()
            .resource::<market::Player>()
            .feedback
            .contains(cave::name(kind))
    );
    for _ in 0..2 {
        crate::tests::keys(
            &mut app,
            &[KeyCode::ControlLeft, KeyCode::ShiftLeft, KeyCode::KeyE],
            16,
        );
    }
    let world = app.world().resource::<SimulationSession>().0.world();
    assert_eq!(world.harvest.mineral_count(&a.leader, kind), old + 1);
    assert!(world.harvest.exhausted(node) && world.harvest_valid());
}

#[test]
fn wood_goes_to_the_store_before_a_builder_collects_only_the_shortfall() {
    let mut a = Camp::new();
    let store = a.store(point(90, 0));
    a.place(Source::Tree, 45, 0);
    a.assign(Role::Woodcutter);
    for _ in 0..60 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).materials.wood > 0 {
            break;
        }
    }
    let wood = |a: &Camp| a.sim.world().harvest.stored(store.0).materials.wood;
    assert_eq!(wood(&a), 3);
    assert_eq!(a.sim.world().harvest.load(&a.leader).wood, 0);
    let (_, access) = build::warehouse::nearest(&a.v.ledger, point(0, 0), 360, |_| true).unwrap();
    assert!(a.sim.take_stock(&a.leader, access, None).is_none());
    let at = a.worker_at();
    a.sim
        .relocate_debug(&a.leader, at, &planet::bounds())
        .unwrap();
    let bp = chronicles_build::generate_house(
        7,
        a.r.era,
        a.r.culture,
        point(-100, 0),
        chronicles_build::HousePreset::Cottage,
    );
    let id = a.v.ledger.stake(bp).unwrap();
    let rec = a.v.ledger.buildings.get_mut(&id).unwrap();
    rec.stock.as_mut().unwrap().brought = rec.lacks().less(Load {
        wood: 2,
        ..default()
    });
    a.assign(Role::Settler);
    for _ in 0..80 {
        a.tick();
        if a.v.ledger.buildings[&id].lacks().is_empty() {
            break;
        }
    }
    assert!(a.v.ledger.buildings[&id].lacks().is_empty());
    assert_eq!(wood(&a), 1);
    assert!(a.sim.world().harvest_valid());
}

#[test]
fn a_builder_can_found_a_remote_settlement_and_walls_block_after_rebasing() {
    let mut a = Camp::new();
    let v = cave::nearby(point(0, 0)).unwrap();
    let p = v.point(-2., 0.);
    a.sim
        .relocate_debug(&a.leader, p, &planet::bounds())
        .unwrap();
    a.sim
        .relocate_debug(&a.worker, v.point(-3., 0.), &planet::bounds())
        .unwrap();
    a.assign(Role::Settler);
    for _ in 0..961 {
        a.tick();
        if !a.v.ledger.is_empty() {
            break;
        }
    }
    let b =
        a.v.ledger
            .buildings
            .values_mut()
            .next()
            .expect("dry site near cave");
    assert!(!a.c.area.bounds.contains(b.blueprint.origin));
    assert!(!v.mouth_clear(b.blueprint.origin));
    b.stock.as_mut().unwrap().brought = b.lacks();
    b.progress = 1.;
    assert!(build::warehouse::is_store(b));
    let wall = b.walk_obstacles()[0];
    let (&(i, j), _) = b.blueprint.cells.first_key_value().unwrap();
    let floor = point(
        b.blueprint.origin.x + i32::from(i) * 10 + 5,
        b.blueprint.origin.z + i32::from(j) * 10 + 5,
    );
    a.c.origin = planet::origin(p);
    build::rebuild_walk_area(&mut a.c, &a.v);
    let here = a.c.local(floor);
    let g = IVec2::new(floor.x.div_euclid(10), floor.z.div_euclid(10));
    let y = a.c.remote.floor(g, here.x, here.y).unwrap();
    assert_eq!(a.c.ground_y(here.x, here.y), y);
    assert!(a.c.building_floors.is_empty());
    let from = point(wall.min.x - 1, wall.min.z);
    assert!(a.c.remote.blocks(from, wall.min));
    assert!(!a.c.remote.blocks(wall.min, wall.min));
}

#[test]
fn a_distant_crew_quarries_without_loading_the_players_catalogue() {
    let mut a = Camp::new();
    let p = cave::nearby(point(0, 0)).unwrap().point(0., 0.);
    let origin = IVec2::new(p.x.div_euclid(160), p.z.div_euclid(160));
    let rock = (-4..=4)
        .find_map(|x| {
            (-4..=4).find_map(|z| {
                a.c.rocks((origin + IVec2::new(x, z)) * 16)
                    .first()
                    .map(|r| r.id())
            })
        })
        .expect("exposed stone in the hills");
    let post = point(rock.x - 12, rock.z);
    let store = a.store(point(post.x - 150, post.z + 30));
    for id in [&a.leader, &a.worker] {
        a.sim.relocate_debug(id, post, &planet::bounds()).unwrap();
    }
    a.assign(Role::Miner);
    a.sim
        .relocate_debug(&a.leader, point(0, 0), &planet::bounds())
        .unwrap();
    for _ in 0..120 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).materials.stone > 0 {
            break;
        }
    }
    assert!(a.c.sites.is_empty());
    assert_eq!(
        a.sim.world().harvest.stored(store.0).materials.stone,
        Source::Boulder.yield_amount().stone
    );
    assert_eq!(a.c.removed.len(), 1);
    assert!(a.sim.world().harvest_valid());
}

#[test]
fn warehouse_food_can_only_be_withdrawn_once_and_from_close_up() {
    let mut a = Camp::new();
    let fruit = build::fruit_near(&a.c, &a.sim, point(0, 0), |_| false)
        .or_else(|| {
            build::loose_near(&a.c, point(0, 0), Loose::Fruit)
                .and_then(|p| build::fruit_near(&a.c, &a.sim, p, |_| false))
        })
        .unwrap();
    let p = fruit.position();
    for id in [&a.worker, &a.leader] {
        a.sim.relocate_debug(id, p, &planet::bounds()).unwrap();
    }
    let store = a.store(point(p.x + 90, p.z));
    let before = a.sim.world().resources.carried(&a.leader).food;
    a.assign(Role::Forager);
    for _ in 0..60 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).food > 0 {
            break;
        }
    }
    assert_eq!(a.sim.world().harvest.stored(store.0).food, 1);
    build::warehouse::use_store(&mut a.sim, &a.v, &a.leader, true);
    assert_eq!(a.sim.world().resources.carried(&a.leader).food, before);
    let at = a.worker_at();
    a.sim
        .relocate_debug(&a.leader, at, &planet::bounds())
        .unwrap();
    assert!(build::warehouse::use_store(&mut a.sim, &a.v, &a.leader, false).contains("1 makanan"));
    for _ in 0..2 {
        build::warehouse::use_store(&mut a.sim, &a.v, &a.leader, true);
    }
    assert_eq!(a.sim.world().resources.carried(&a.leader).food, before + 1);
    assert_eq!(a.sim.world().harvest.stored(store.0).food, 0);
}

#[test]
fn workers_walk_swing_and_deliver_once_without_taking_a_personal_supply() {
    for (role, source) in [
        (Role::Woodcutter, Source::Tree),
        (Role::Miner, Source::Boulder),
    ] {
        let mut a = Camp::new();
        let n = a.place(source, 66, 0);
        let other = a.place(source, 12, -11);
        a.sim.gather(&a.worker, other, &a.c.sites).unwrap();
        a.c.removed.insert(other);
        a.assign(role);
        let mut swings = 0;
        let mut carried = false;
        for _ in 0..48 {
            a.tick();
            if let Some(tool) = a.f.escort.tool(1) {
                assert_eq!(tool, source);
                assert!(n.in_reach(a.worker_at()));
                assert!(!a.c.removed.contains(&n));
                swings += 1;
            }
            carried |= a.f.escort.cargo(1).is_some();
            if !a.sim.world().harvest.carried(&a.leader).is_empty() {
                break;
            }
        }
        assert!(swings > 1 && carried);
        assert!(a.c.removed.contains(&n));
        for id in [&a.worker, &a.leader] {
            assert_eq!(a.sim.world().harvest.carried(id), source.yield_amount());
        }
        assert!(a.sim.world().harvest_valid());
    }
}

#[test]
fn workers_leave_the_players_partly_chopped_tree_alone() {
    let mut a = Camp::new();
    a.assign(Role::Woodcutter);
    let n = a.place(Source::Tree, 30, 0);
    let mut timber = timber::Timber::default();
    timber.tree_hits.insert(n, 1);
    assert!(timber.reserves(n));
    let mut world = World::new();
    world.insert_resource(timber);
    let mut params = bevy::ecs::system::SystemState::<CompanyState>::new(&mut world);
    let state = params.get(&world);
    for _ in 0..14 {
        a.sim.advance();
        advance(
            &mut a.sim,
            &a.r,
            &mut a.f,
            &mut a.c,
            Some(&mut a.v),
            0,
            &state,
        );
    }
    assert!(!a.c.removed.contains(&n));
    assert!(a.f.escort.steps[1].task.target.is_none());
}

#[test]
fn two_workers_reserve_different_nodes_and_stop_on_reassignment() {
    let mut a = Camp::new();
    let who = direct::actor(2);
    a.sim
        .relocate_debug(&who, point(-10, 0), &planet::bounds())
        .unwrap();
    a.assign(Role::Woodcutter);
    assert!(a.f.company.order(&a.sim, &a.leader, &who, Order::Join, 22));
    assert!(
        a.f.company
            .order(&a.sim, &a.leader, &who, Order::Assign(Role::Woodcutter), 22)
    );
    a.place(Source::Tree, 45, 0);
    a.place(Source::Tree, 75, 0);
    a.tick();
    assert!(a.f.escort.steps[1].task.target.is_some());
    assert!(a.f.escort.steps[2].task.target.is_none());
    a.tick();
    assert!(a.f.escort.steps[2].task.target.is_some());
    assert_ne!(
        a.f.escort.steps[1].task.target,
        a.f.escort.steps[2].task.target
    );
    let p = a.worker_at();
    a.sim
        .relocate_debug(&a.leader, point(p.x, p.z + 10), &planet::bounds())
        .unwrap();
    a.assign(Role::Companion);
    assert!(a.f.escort.steps[1].task.target.is_none());
}

#[test]
fn gatherer_picks_real_fruit_and_packs_one_serving() {
    let mut a = Camp::new();
    let fruit = build::fruit_near(&a.c, &a.sim, point(0, 0), |_| false)
        .or_else(|| {
            build::loose_near(&a.c, point(0, 0), Loose::Fruit)
                .and_then(|p| build::fruit_near(&a.c, &a.sim, p, |_| false))
        })
        .unwrap();
    let p = fruit.position();
    a.sim
        .relocate_debug(&a.leader, point(p.x - 10, p.z), &planet::bounds())
        .unwrap();
    a.sim
        .relocate_debug(&a.worker, p, &planet::bounds())
        .unwrap();
    a.assign(Role::Forager);
    let before = a.sim.world().resources.carried(&a.leader).food;
    for _ in 0..8 {
        a.tick();
        if a.sim.world().resources.carried(&a.leader).food > before {
            break;
        }
    }
    assert!(a.sim.world().harvest.is_picked(fruit, a.sim.tick()));
    assert_eq!(a.sim.world().resources.carried(&a.leader).food, before + 1);
}

#[test]
fn village_work_stakes_once_and_finishes_an_order_with_the_leader_away() {
    let mut a = Camp::new();
    a.assign(Role::Settler);
    for _ in 0..120 {
        a.tick();
        if !a.v.ledger.is_empty() {
            break;
        }
    }
    assert_eq!(a.v.ledger.len(), 1);
    assert!(!a.f.company.may_stake(&a.worker));
    let b = a.v.ledger.buildings.values_mut().next().unwrap();
    assert_eq!(b.reach(), 0.);
    let bill = chronicles_build::bill(&b.blueprint);
    assert!(bill.wood >= 3);
    b.stock.as_mut().unwrap().brought = bill.less(Load {
        wood: 3,
        ..default()
    });
    let n = a.place(Source::Tree, 54, 0);
    a.sim
        .relocate_debug(&a.leader, point(780, 0), &planet::bounds())
        .unwrap();
    let mut worked = false;
    for _ in 0..240 {
        a.tick();
        if a.f.escort.hammer(1) {
            worked = true;
            a.v.ledger
                .advance_with_labour(TICK_SECONDS, |b| a.f.escort.hands(&a.f, &a.sim, b));
        }
    }
    assert!(a.c.removed.contains(&n));
    assert!(worked);
    assert_eq!(a.v.ledger.len(), 1);
    let b = a.v.ledger.buildings.values().next().unwrap();
    assert!(b.is_complete());
    assert_eq!(b.stock.unwrap().brought, bill);
}

#[test]
fn guard_returns_to_the_post_and_patrol_turns_without_chasing_the_leader() {
    for role in [Role::Guard, Role::Patrol] {
        let mut a = Camp::new();
        a.assign(role);
        a.sim
            .relocate_debug(&a.leader, point(780, 0), &planet::bounds())
            .unwrap();
        a.sim
            .relocate_debug(&a.worker, point(60, 0), &planet::bounds())
            .unwrap();
        let mut sides = [false; 2];
        for _ in 0..120 {
            a.tick();
            let p = a.worker_at();
            assert!(p.x < 200);
            sides[0] |= p.z < -40;
            sides[1] |= p.z > 40;
        }
        if role == Role::Guard {
            assert!(a.worker_at().distance_squared(point(0, 0)) <= 17 * 17);
        } else {
            assert_eq!(sides, [true, true]);
        }
    }
}
