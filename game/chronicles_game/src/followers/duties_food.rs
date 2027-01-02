use super::*;
use chronicles_core::BiologicalNeedKind;
use chronicles_mind::soul::Need;
use chronicles_sim::{SimulationCommand, company::Pasture};

#[test]
fn workers_respect_the_planned_field_and_pen_even_when_nearer_ground_is_free() {
    use chronicles_build::district::{Land, Sketch};
    let mut a = Camp::new();
    let store = a.store(point(100, 0));
    let field = (-8, 0);
    // Use the editor's own site checks, including the terrain under all
    // four corners. A fixed coordinate can be a wet or sloping pasture.
    let pen = (-4..=12)
        .flat_map(|x| (-15..=-8).chain(8..=15).map(move |z| (x, z)))
        .find(|&center| {
            chronicles_build::district::yard(center).all(|q| {
                build::survey::ground_ok(&a.c, &a.v, &a.sim, q, Land::Pen(center), None).is_ok()
            })
        })
        .expect("a dry, level pen away from the store");
    assert!(build::survey::ground_ok(&a.c, &a.v, &a.sim, field, Land::Field, None).is_ok());
    let mut sketch = Sketch::default();
    sketch.put(field, Land::Field);
    sketch.pen(pen);
    a.v.ledger.district = sketch
        .compose(&a.v.ledger.district, a.r.era, a.r.culture, 4217)
        .unwrap()
        .ground;
    a.sim.rescale_day(1200).unwrap();
    a.assign(Role::Farmer);
    for _ in 0..600 {
        a.tick();
        if a.sim.world().farm.bed(field).is_some() {
            break;
        }
    }
    assert!(a.sim.world().farm.bed(field).is_some());
    assert_eq!(a.sim.world().farm.beds().len(), 1);
    // A reassignment is given in conversation range, beside the field.
    let here = a.worker_at();
    a.sim
        .relocate_debug(&a.leader, here, &planet::bounds())
        .unwrap();
    a.assign(Role::Herder);
    for _ in 0..800 {
        a.tick();
        if a.sim.pasture(store.0).is_some() {
            break;
        }
    }
    assert_eq!(
        a.sim.pasture(store.0).map(|p| p.at),
        Some(chronicles_core::farm::spot(pen)),
        "keeper {:?}, goods {:?}, target plot {pen:?}",
        a.worker_at(),
        a.f.company.haul(&a.sim, &a.worker)
    );
}

#[test]
fn fields_are_tended_harvested_and_replanted_while_the_leader_is_away() {
    let mut a = Camp::new();
    let store = a.store(point(100, 0));
    a.sim.rescale_day(1200).unwrap();
    a.assign(Role::Farmer);
    a.sim
        .relocate_debug(&a.leader, point(2000, 0), &planet::bounds())
        .unwrap();
    let mut hoe = false;
    let mut carried = false;
    let mut sown = false;
    let mut weeds = false;
    let mut water = false;
    let mut rotation = false;
    for _ in 0..4800 {
        build::farm::grow(&mut a.sim, &a.c, false);
        a.tick();
        a.sim.drain_events();
        hoe |= a.f.escort.hoe(1);
        carried |= a.f.company.haul(&a.sim, &a.worker).produce.harvest > 0;
        for b in a.sim.world().farm.beds() {
            assert_eq!(&b.owner, &a.worker);
            sown |= b.crop.is_some();
            weeds |= b.grown > 26 && b.idle < 26;
            water |= b.moist > chronicles_core::farm::WET / 2;
            rotation |= b.crop == Some(chronicles_core::farm::Crop::Beans);
        }
        if rotation && weeds && a.sim.world().harvest.stored(store.0).food > 0 {
            break;
        }
    }
    let stock = a.sim.world().harvest.stored(store.0);
    assert!(
        sown && hoe && carried && water && weeds && rotation,
        "sown {sown} hoe {hoe} carried {carried} water {water} weeds {weeds} rotation {rotation} stock {stock:?}"
    );
    assert_eq!(stock.food, stock.produce.harvest);
    assert!(stock.food > 0);
    assert!(
        a.sim.world().farm.beds().len() <= (build::farm::FIELD.0 * build::farm::FIELD.1) as usize
    );
    assert!(a.sim.world().harvest_valid());
}

#[test]
fn a_herder_cuts_feed_and_collects_only_from_living_animals_once_per_cycle() {
    let mut a = Camp::new();
    let store = a.store(point(100, 0));
    a.sim.rescale_day(240).unwrap();
    a.assign(Role::Herder);
    let before = a.sim.world().harvest.load(&a.worker);
    for _ in 0..300 {
        a.tick();
        if a.sim.pasture(store.0).is_some() {
            break;
        }
    }
    let pen = a.sim.pasture(store.0).expect("fed a new herd");
    assert!(a.sim.world().harvest.picked(a.sim.tick()) > 0);
    assert_eq!(a.sim.world().harvest.load(&a.worker), before);
    assert_eq!(pen.fodder, Loose::Fibre.yields().fibre - 1);
    let due = pen.ready.unwrap();
    assert!(
        !a.f.company
            .tend_herd(&mut a.sim, &a.worker, store.0, pen.at)
    );
    a.sim = serde_json::from_str(&serde_json::to_string(&a.sim).unwrap()).unwrap();
    a.f = serde_json::from_str(&serde_json::to_string(&a.f).unwrap()).unwrap();
    assert!(build::warehouse::valid(&a.v.ledger, &a.sim));
    // Isolate the original unfenced pair: the keeper is away between
    // collections, so there are no building trips or breeding visits.
    while a.sim.tick() < due {
        a.sim.advance();
    }
    assert_eq!(a.sim.world().harvest.stored(store.0).food, 0);
    for _ in 0..100 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).food > 0 {
            break;
        }
    }
    let stock = a.sim.world().harvest.stored(store.0);
    assert_eq!(
        (stock.food, stock.produce.eggs, stock.produce.milk),
        (2, 1, 1)
    );
    let [(_, hen), (_, goat)] = Pasture::animals(store.0);
    a.sim.scorch_fauna(
        goat,
        pen.at,
        0,
        chronicles_sim::wildlife::Casualty::COLLAPSE,
    );
    while a.sim.tick() < a.sim.pasture(store.0).unwrap().ready.unwrap() {
        a.sim.advance();
    }
    for _ in 0..350 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).food > 2 {
            break;
        }
    }
    let stock = a.sim.world().harvest.stored(store.0);
    assert_eq!(
        (stock.food, stock.produce.eggs, stock.produce.milk),
        (3, 2, 1)
    );
    a.sim
        .scorch_fauna(hen, pen.at, 0, chronicles_sim::wildlife::Casualty::COLLAPSE);
    for _ in 0..500 {
        a.tick();
    }
    assert_eq!(a.sim.world().harvest.stored(store.0), stock);
    assert_eq!(a.sim.issue_food(store.0, 1), 1);
    assert_eq!(a.sim.world().harvest.stored(store.0).produce.milk, 0);
    assert_eq!(a.sim.issue_food(store.0, 100), 2);
    assert_eq!(a.sim.world().harvest.stored(store.0), default());
}

#[test]
fn opening_a_pasture_adds_two_animals_without_resetting_the_flock_and_restores_the_herd() {
    // Body cloth updates run in parallel even in a headless herd preview.
    bevy::tasks::ComputeTaskPool::get_or_init(default);
    let mut app = crate::tests::direct_app();
    let mut a = Camp::new();
    let store = a.store(point(100, 0));
    a.assign(Role::Herder);
    let initial: SimulationEngine =
        serde_json::from_str(&serde_json::to_string(&a.sim).unwrap()).unwrap();
    for _ in 0..300 {
        a.tick();
        if a.sim.pasture(store.0).is_some() {
            break;
        }
    }
    let pen = a.sim.pasture(store.0).unwrap();
    let (_, site) =
        build::warehouse::nearest(&a.v.ledger, pen.at, country::FAR * 10, |_| true).unwrap();
    a.sim
        .relocate_debug(&a.leader, site.access.min, &planet::bounds())
        .unwrap();
    app.insert_resource(a.r)
        .insert_resource(SimulationSession(initial))
        .insert_resource(a.c)
        .insert_resource(a.f)
        .insert_resource(a.v)
        .init_resource::<viewpoint::View>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(fauna::FaunaPlugin);
    crate::tests::frame(&mut app, 16);
    let world = app.world_mut();
    let mut animals = world.query::<(Entity, &fauna::Animal)>();
    let before = animals.iter(world).map(|(e, _)| e).collect::<Vec<_>>();
    assert!(!before.is_empty());
    app.insert_resource(SimulationSession(a.sim));
    crate::tests::frame(&mut app, 16);
    let new = animals
        .iter(app.world())
        .filter(|(e, _)| !before.contains(e))
        .map(|(_, a)| (a.species, a.variant))
        .collect::<Vec<_>>();
    assert_eq!(new.len(), 2);
    assert!(
        new.iter()
            .any(|&(species, variant)| species == fauna::Species::Chicken && variant != 0)
    );
    assert!(new.contains(&(fauna::Species::Goat, 0)));
    assert_eq!(animals.iter(app.world()).count(), before.len() + 2);
    let bytes = save::encode(app.world()).unwrap();
    save::restore(app.world_mut(), &bytes).unwrap();
    assert_eq!(
        app.world()
            .resource::<SimulationSession>()
            .0
            .pasture(store.0),
        Some(pen)
    );
    crate::tests::keys(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyE], 16);
    assert!(
        app.world()
            .resource::<market::Player>()
            .feedback
            .contains("sisa pakan")
    );
}

#[test]
fn a_second_keeper_puts_spare_fodder_in_the_store_and_it_is_used_next_time() {
    use chronicles_core::harvest::load::Patch;
    let mut a = Camp::new();
    let store = a.store(point(100, 0));
    a.sim.rescale_day(240).unwrap();
    a.assign(Role::Herder);
    let other = direct::actor(2);
    a.sim
        .relocate_debug(&other, point(0, 10), &planet::bounds())
        .unwrap();
    assert!(
        a.f.company
            .order(&a.sim, &a.leader, &other, Order::Join, 22)
    );
    assert!(
        a.f.company
            .order(&a.sim, &a.leader, &other, Order::Assign(Role::Herder), 22)
    );
    for who in [&a.worker, &other] {
        let at = a.sim.world().spatial_state(who).unwrap().position();
        let feed = Patch {
            x: at.x,
            z: at.z,
            kind: Loose::Fibre,
        };
        assert!(
            a.f.company
                .collect(&mut a.sim, who, feed, build::materials::REST)
        );
    }
    let bundle = Loose::Fibre.yields().fibre;
    for _ in 0..180 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).materials.fibre > 0 {
            break;
        }
    }
    assert_eq!(a.sim.pastures().len(), 1);
    assert_eq!(
        a.sim.world().harvest.stored(store.0).materials.fibre,
        bundle
    );
    a.f.company.remove(&other);
    a.f.escort.clear(2);
    a.sim.execute(SimulationCommand::Pause).unwrap();
    assert_eq!(a.sim.issue_food(store.0, 1), 0);
    let held = a.sim.pasture(store.0).unwrap();
    assert!(!a.sim.advance());
    assert_eq!(a.sim.pasture(store.0), Some(held));
    a.sim.execute(SimulationCommand::Resume).unwrap();
    // Once fenced, the keeper brings the reserve forward. Count the
    // in-flight bundle too and verify this doesn't pay for a second day.
    let mut fetched = false;
    for _ in 0..1200 {
        a.tick();
        let pen = a.sim.pasture(store.0).unwrap();
        let stock = a.sim.world().harvest.stored(store.0);
        let carrying = a.f.company.haul(&a.sim, &a.worker).materials.fibre;
        fetched |= stock.materials.fibre == 0 && carrying == bundle;
        if fetched && carrying == 0 && pen.fodder > held.fodder {
            assert_eq!(pen.ready, held.ready);
            assert_eq!(pen.fodder, held.fodder + bundle);
            assert_eq!(stock.food, 0);
            break;
        }
    }
    assert!(fetched);
    assert_eq!(a.sim.world().harvest.stored(store.0).materials.fibre, 0);
    assert_eq!(a.sim.pasture(store.0).unwrap().fodder, held.fodder + bundle);
    for _ in 0..350 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).food > 0 {
            break;
        }
    }
    assert_eq!(a.sim.world().harvest.stored(store.0).food, 2);
}

#[test]
fn keeper_fences_the_plot_and_rears_both_species_while_the_leader_is_away() {
    // Body cloth updates run in parallel even in a headless herd preview.
    bevy::tasks::ComputeTaskPool::get_or_init(default);
    let mut app = crate::tests::direct_app();
    let mut a = Camp::new();
    let store = a.store(point(100, 0)).0;
    a.sim.rescale_day(360).unwrap();
    a.assign(Role::Herder);
    a.sim
        .relocate_debug(&a.leader, point(2000, 0), &planet::bounds())
        .unwrap();
    let mut building = false;
    let mut walls = false;
    let mut hatching = false;
    let mut chick = false;
    let mut kid = false;
    let mut faster = false;
    let mut adults = false;
    let mut nursery: Option<SimulationEngine> = None;
    let mut last = None;
    for _ in 0..5400 {
        a.tick();
        a.sim.drain_events();
        building |= a.f.escort.hammer(1);
        let Some(pen) = a.sim.pasture(store) else {
            continue;
        };
        if pen.fenced() && !walls {
            assert!(building && a.v.area_dirty);
            assert_eq!(a.v.rails.as_slice(), &build::farm::yard_walls(pen));
            a.c.area.obstacles.extend_from_slice(&a.v.rails);
            let h = Pasture::HALF;
            assert!(!a.c.area.open(point(pen.at.x - h, pen.at.z)));
            assert!(a.c.area.open(point(pen.at.x, pen.at.z + h)));
            walls = true;
        }
        if last == Some(pen) {
            continue;
        }
        last = Some(pen);
        let stock = a.sim.world().harvest.stored(store);
        if pen.pending()[0] > 0 {
            hatching = true;
            assert_eq!(a.f.company.haul(&a.sim, &a.worker).produce.eggs, 0);
        }
        let birds = pen.residents(store).find(|s| s.stall == 4);
        let goats = pen.residents(store).find(|s| s.stall == 5);
        chick |= birds.is_some_and(|s| !s.adult());
        kid |= goats.is_some_and(|s| !s.adult());
        assert!(pen.residents(store).count() <= 6);
        if let (Some(b), Some(g)) = (birds, goats) {
            assert_eq!(pen.ration(&a.sim, store), 3);
            faster |= b.adult() && !g.adult();
            if nursery.is_none() {
                nursery =
                    Some(serde_json::from_str(&serde_json::to_string(&a.sim).unwrap()).unwrap());
                a.f = serde_json::from_str(&serde_json::to_string(&a.f).unwrap()).unwrap();
                assert_eq!(a.sim.pasture(store), Some(pen));
                assert!(build::warehouse::valid(&a.v.ledger, &a.sim));
            }
            let haul = a.f.company.haul(&a.sim, &a.worker);
            if b.adult() && g.adult() && haul.produce.eggs == 2 && haul.produce.milk == 2 {
                adults = true;
                assert_eq!(stock.food, stock.produce.eggs + stock.produce.milk);
                break;
            }
        }
    }
    assert!(
        walls && hatching && chick && kid && faster && adults,
        "walls {walls} hatch {hatching} chick {chick} kid {kid} faster {faster} adults {adults} last {last:?} at {:?} stock {:?} haul {:?}",
        a.worker_at(),
        a.sim.world().harvest.stored(store),
        a.f.company.haul(&a.sim, &a.worker)
    );
    assert!(a.sim.world().harvest_valid());

    // Stream the saved nursery and then the grown herd into the same
    // headless scene. No child or wild neighbour should be respawned.
    let mut nursery = nursery.unwrap();
    let at = last.unwrap().at;
    for world in [&mut nursery, &mut a.sim] {
        world
            .relocate_debug(&a.leader, at, &planet::bounds())
            .unwrap();
    }
    app.insert_resource(a.r)
        .insert_resource(SimulationSession(nursery))
        .insert_resource(a.c)
        .insert_resource(a.f)
        .insert_resource(a.v)
        .init_resource::<viewpoint::View>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(fauna::FaunaPlugin);
    crate::tests::frame(&mut app, 16);
    let mut animals = app
        .world_mut()
        .query::<(Entity, &fauna::Animal, &Transform)>();
    let before = animals
        .iter(app.world())
        .map(|(e, _, t)| (e, t.scale.x))
        .collect::<Vec<_>>();
    let small = before.iter().filter(|(_, scale)| *scale < 0.8).count();
    assert_eq!(small, 2);
    app.insert_resource(SimulationSession(a.sim));
    for _ in 0..12 {
        crate::tests::frame(&mut app, 16);
    }
    assert_eq!(animals.iter(app.world()).count(), before.len());
    for (e, scale) in before {
        let (_, _, tf) = animals.get(app.world(), e).unwrap();
        if scale < 0.8 {
            assert!(tf.scale.x > scale && tf.scale.x > 0.9);
        }
    }
    let bytes = save::encode(app.world()).unwrap();
    save::restore(app.world_mut(), &bytes).unwrap();
    assert_eq!(app.world().resource::<build::Village>().rails.len(), 5);
    assert_eq!(
        app.world().resource::<SimulationSession>().0.pasture(store),
        last
    );
}

#[test]
fn local_hungry_resident_gets_the_last_meal_and_a_distant_store_stays_untouched() {
    let mut a = Camp::new();
    let fruit = build::loose_near(&a.c, point(0, 0), Loose::Fruit).unwrap();
    let p = build::fruit_near(&a.c, &a.sim, fruit, |_| false).unwrap();
    let at = p.position();
    for id in [&a.leader, &a.worker] {
        a.sim.relocate_debug(id, at, &planet::bounds()).unwrap();
    }
    let store = a.store(point(at.x + 90, at.z));
    a.assign(Role::Forager);
    for _ in 0..60 {
        a.tick();
        if a.sim.world().harvest.stored(store.0).food > 0 {
            break;
        }
    }
    assert_eq!(a.sim.world().harvest.stored(store.0).food, 1);
    a.f.society.player = Some(a.f.mind(0).clone());
    let k = a.f.society.idx(a.f.mind(1)).unwrap();
    a.f.society.people[k].body.nutrition.missed = 2.;
    a.sim
        .execute(SimulationCommand::SetBiologicalNeedLevel {
            character: a.worker.clone(),
            kind: BiologicalNeedKind::Food,
            level: 0,
        })
        .unwrap();
    let mut other = std::mem::take(&mut a.v);
    let _ = a.store(point(3000, 0));
    std::mem::swap(&mut a.v, &mut other);
    let day = build::warehouse::distribute(&a.f, &mut a.sim, Some(&other));
    assert!(day.fed.is_empty());
    let day = build::warehouse::distribute(&a.f, &mut a.sim, Some(&a.v));
    assert_eq!(day.fed.iter().copied().collect::<Vec<_>>(), vec![k]);
    assert_eq!(a.sim.world().biological_needs(&a.worker).unwrap().food, 100);
    assert_eq!(a.sim.world().harvest.stored(store.0).food, 0);
    a.f.society.tick_village(None, &day);
    assert_eq!(a.f.society.people[k].needs.get(Need::Hunger), 1.);
    assert_eq!(a.f.society.people[k].body.nutrition.missed, 1.);
    assert!(
        build::warehouse::distribute(&a.f, &mut a.sim, Some(&a.v))
            .fed
            .is_empty()
    );
}
