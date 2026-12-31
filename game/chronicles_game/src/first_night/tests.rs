use super::*;
use KeyCode::*;

#[test]
fn distant_foraging_is_bounded_and_does_not_respawn_after_loading() {
    let mut c = direct::Control::default();
    let home = spawn(&mut c, terrain::land().0);
    let mut n = c.arrival.take().unwrap();
    n.motion = None;
    let far = planet::expedition();
    assert!(n.wanted(far, |_| true).is_none());
    c.origin = planet::origin(far);
    n.refresh(&c, far);
    assert!(n.finds.len() <= n.window.starter + 144);
    let f = n
        .nearest(far, false)
        .expect("distant land should have finds")
        .1
        .clone();
    assert!(forage::depth(&c, f.point) <= 0.04);
    let mut engine = preview_engine(false);
    let mut player = market::Player::default();
    let mut keys = ButtonInput::default();
    keys.press(KeyE);
    for _ in 0..11 {
        n.input(&keys, &c, &mut player, &mut engine, f.point, 0.1);
        keys.clear();
    }
    assert_eq!(n.window.picked.len(), 1);
    n.refresh(&c, home);
    let mut t = timber::Timber::default();
    t.night = Some(n);
    let save = Saved::capture(&t).unwrap();
    assert!(save.valid());
    let bytes = serde_json::to_vec(&save).unwrap();
    serde_json::from_slice::<Saved>(&bytes)
        .unwrap()
        .restore(&mut t);
    let n = t.night.as_mut().unwrap();
    n.refresh(&c, far);
    assert!(!n.finds.iter().any(|a| a.point == f.point));
    let east = GroundPoint {
        x: planet::EAST - 5,
        z: 0,
    };
    let west = GroundPoint {
        x: -planet::EAST + 5,
        z: 0,
    };
    assert_eq!(forage::distance(east, west), 100);
    for p in [east, west, home, far] {
        n.refresh(&c, p);
        assert!(n.finds.len() <= n.window.starter + 144);
    }
    assert!(!n.finds.iter().any(|a| a.point == f.point));
}

#[test]
fn deposit_preview_lends_a_pick_without_fabricating_a_crafting_receipt() {
    let mut c = direct::Control::default();
    spawn(&mut c, terrain::land().0);
    let engine = preview_engine(false);
    let mut t = timber::Timber::default();
    t.night = c.arrival.take();
    t.preview_pick = true;
    assert_eq!(t.pick_count(&engine, 0), 1);
    let saved = Saved::capture(&t).unwrap();
    assert!(saved.valid());
    saved.restore(&mut t);
    assert_eq!(t.pick_count(&engine, 0), 1);
    let mut ordinary = timber::Timber::default();
    Saved::capture(&t).unwrap().restore(&mut ordinary);
    assert_eq!(ordinary.pick_count(&engine, 0), 0);
}

#[test]
fn legacy_solo_save_defaults_to_empty_wood_and_picks() {
    let mut c = direct::Control::default();
    spawn(&mut c, terrain::land().0);
    let mut t = timber::Timber::default();
    t.night = c.arrival.take();
    let mut json = serde_json::to_value(Saved::capture(&t).unwrap()).unwrap();
    for k in ["wood", "picked"] {
        json.as_object_mut().unwrap().remove(k);
    }
    assert!(serde_json::from_value::<Saved>(json).unwrap().valid());
}

#[test]
fn campfire_consumption_refuelling_and_solo_save_receipts_agree() {
    let seed = terrain::land().0;
    let (_, mut engine, mut c, _, mut folk) = roster::build_procedural_world(seed, 1);
    let mut t = timber::Timber::default();
    t.night = c.arrival.take();
    let camp = t.night.as_mut().unwrap();
    let w = &mut folk.warmth;
    w.kindle(&c, &mut engine, 0, Some(camp));
    assert!(w.fire.is_none());
    let at = engine
        .world()
        .spatial_state(&direct::actor(0))
        .unwrap()
        .position();
    let blocked = GroundPoint {
        x: at.x,
        z: at.z - 10,
    };
    camp.finds.push(super::Find {
        point: blocked,
        kind: Stone,
        taken: false,
    });
    for n in 1..=2 {
        let f = camp
            .finds
            .iter_mut()
            .find(|f| f.kind == Branch && !f.taken)
            .expect("starter branches");
        f.taken = true;
        camp.kit.take(Branch);
        let msg = w.kindle(&c, &mut engine, 0, Some(camp));
        assert_eq!(camp.kit.branch, 0, "{msg}");
        assert_ne!(w.fire.unwrap().at, blocked);
        assert_eq!(
            w.fire.unwrap().until,
            c.water.clock + n * u64::from(engine.ticks_per_day()) / 24
        );
    }
    camp.finds.pop();
    let mut saved = Saved::capture(&t).unwrap();
    assert!(saved.valid());
    saved.kit.firewood -= 1;
    assert!(!saved.valid());
}

#[test]
fn no_free_axe_and_intermediate_materials_are_conserved() {
    let mut k = Kit::default();
    for key in [Digit5, Digit6, Digit7] {
        assert!(k.craft(key).is_err());
    }
    k.take(Stone);
    k.take(Fibre);
    assert!(k.craft(Digit5).is_err() && k.craft(Digit6).is_err());
    assert_eq!((k.stone, k.fibre), (1, 1));
    k.take(Stone);
    k.take(Fibre);
    k.craft(Digit5).unwrap();
    k.craft(Digit6).unwrap();
    assert_eq!((k.stone, k.fibre), (1, 0));
    assert!(k.craft(Digit7).is_err());
    k.take(Branch);
    k.craft(Digit7).unwrap();
    assert!(k.axe && !k.cord && !k.head && k.branch == 0);
    assert!(k.craft(Digit7).is_err());
    // The pick is made of new things, after the axe as well.
    assert!(k.craft(Digit0).is_err());
    assert!(k.needed(Branch) && k.needed(Stone) && k.needed(Fibre));
    for kind in [Branch, Stone, Fibre, Fibre] {
        k.take(kind);
    }
    k.craft(Digit0).unwrap();
    assert!(k.pick && !k.needed(Stone) && k.craft(Digit0).is_err());
    assert_eq!((k.branch, k.stone, k.fibre), (0, 1, 0));
}

#[test]
fn mined_boulders_are_saved_and_counted_once() {
    let seed = terrain::land().0;
    let mut c = direct::Control::default();
    spawn(&mut c, seed);
    let mut t = timber::Timber::default();
    t.night = c.arrival.take();
    let rock = NodeId {
        seed,
        x: 5,
        z: 5,
        source: Source::Boulder,
    };
    let n = t.night.as_mut().unwrap();
    n.mined.insert(rock);
    n.kit.stone += Source::Boulder.yield_amount().stone;
    let raw = serde_json::to_string(&Saved::capture(&t).unwrap()).unwrap();
    let mut loaded: Saved = serde_json::from_str(&raw).unwrap();
    assert!(loaded.valid() && loaded.mined.contains(&rock));
    loaded.mined.clear();
    assert!(!loaded.valid(), "stones from nowhere");
    // Nor can a tree be mined.
    loaded.mined.insert(NodeId {
        source: Source::Tree,
        ..rock
    });
    assert!(!loaded.valid());
}

#[test]
fn solo_builds_no_neighbours_and_roundtrips_a_working_axe() {
    let seed = terrain::land().0;
    let (r, mut engine, mut c, v, f) = roster::build_procedural_world(seed, 1);
    assert_eq!(engine.world().characters.len(), 1);
    assert_eq!(f.society.people.len(), 1);
    assert_eq!(r.entries.len(), 1);
    assert!(v.ledger.is_empty());
    let p = r.entries[0].spawn;
    assert!(c.area.open(p) && c.water.depth(p.x / 10, p.z / 10) == 0.);
    let mut t = timber::Timber::default();
    t.night = c.arrival.take();
    assert!(!t.has_axe(&engine, 0));
    let n = t.night.as_mut().unwrap();
    let mut player = market::Player::default();
    let idle = ButtonInput::default();
    let mut play = |n: &mut Camp, key, point| {
        let mut keys = ButtonInput::default();
        keys.press(key);
        assert!(n.input(&keys, &c, &mut player, &mut engine, point, 0.1));
        for _ in 0..20 {
            n.input(&idle, &c, &mut player, &mut engine, point, 0.1);
        }
        assert!(n.motion.is_none());
    };
    // Finish the wake animation before interacting.
    play(n, KeyE, p);
    for i in 0..n.finds.len() {
        let point = n.finds[i].point;
        assert!(c.area.open(point));
        play(n, KeyE, point);
        assert!(n.finds[i].taken);
    }
    let fruit = n.kit.fruit;
    assert!(fruit > 0);
    play(n, KeyC, p);
    assert_eq!(n.kit.fruit, fruit - 1);
    for key in [Digit5, Digit6, Digit7] {
        play(n, key, p);
    }
    assert!(n.kit.axe);
    let raw = serde_json::to_string(&Saved::capture(&t).unwrap()).unwrap();
    let mut loaded: Saved = serde_json::from_str(&raw).unwrap();
    assert!(loaded.valid());
    loaded.kit.stone += 1;
    assert!(!loaded.valid());
    loaded.kit.stone -= 1;
    let mut restored = timber::Timber::default();
    loaded.restore(&mut restored);
    assert!(restored.has_axe(&engine, 0));
    assert!(restored.night.unwrap().nearest(p, false).is_none());
    roster::Roster::classic().activate();
}

#[test]
fn first_night_meshes_are_finite() {
    for mesh in [art::axe(true), art::axe(false)] {
        assert!(mesh.count_vertices() > 0);
        for attr in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
            assert!(
                mesh.attribute(attr)
                    .unwrap()
                    .as_float3()
                    .unwrap()
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite())
            );
        }
    }
}
