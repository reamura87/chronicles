use super::*;

fn reload(t: &mut Timber, c: &direct::Control, p: GroundPoint) {
    let raw = serde_json::to_vec(&Snapshot::capture(t)).unwrap();
    let snapshot: Snapshot = serde_json::from_slice(&raw).unwrap();
    assert!(snapshot.valid());
    snapshot.restore(t);
    let mut world = World::new();
    t.stream_wood(c, p, &mut world.commands());
}

#[test]
fn first_night_each_stage_survives_reload_and_travel() {
    let mut c = direct::Control::default();
    let (node, p) = debug_003_spawn(&c).unwrap();
    let mut t = Timber::default();
    let mut world = World::new();
    t.night = Some(default());
    t.stream_wood(&c, p, &mut world.commands());
    for hit in 1..=TREE_HITS {
        t.apply_impact(WorkKind::ChopTree(node), Vec3::ZERO, 1, &mut c)
            .unwrap();
        reload(&mut t, &c, p);
        t.night = Some(default());
        if hit < TREE_HITS {
            assert_eq!(t.tree_hits[&node], hit);
        }
    }
    assert!(t.tree_hits.is_empty());
    assert!(t.felled_nodes.contains(&node));
    assert_eq!(t.fallen_trees.len(), 1);
    let tree = &mut t.fallen_trees[0];
    let id = tree.id;
    tree.fall_age = 0.73;
    reload(&mut t, &c, p);
    assert_eq!(t.fallen_trees[0].fall_age, 0.73);
    t.fallen_trees[0].settled = true;
    t.fallen_trees[0].fall_age = FALL_DURATION;
    for hit in 1..=LIMB_HITS {
        t.night = Some(default());
        t.apply_impact(WorkKind::LimbTree(id), Vec3::ZERO, 1, &mut c)
            .unwrap();
        reload(&mut t, &c, p);
        if hit < LIMB_HITS {
            assert_eq!(t.fallen_trees[0].limb_hits, hit);
        }
    }
    assert_eq!((t.logs.len(), t.stumps.len()), (2, 1));
    let log = t.logs[0].id;
    for hit in 1..=SPLIT_HITS {
        t.apply_impact(WorkKind::SplitLog(log), Vec3::ZERO, 1, &mut c)
            .unwrap();
        reload(&mut t, &c, p);
        if hit < SPLIT_HITS {
            assert_eq!(t.logs.iter().find(|l| l.id == log).unwrap().split_hits, hit);
        }
    }
    assert_eq!((t.logs.len(), t.planks_world.len()), (1, 3));
    let pos = t.logs[0].pos;
    let far = planet::expedition();
    c.origin = planet::origin(far);
    t.stream_wood(&c, far, &mut world.commands());
    assert!(t.logs.is_empty() && t.planks_world.is_empty() && t.stumps.is_empty());
    reload(&mut t, &c, far);
    c.origin = IVec2::ZERO;
    t.stream_wood(&c, p, &mut world.commands());
    assert_eq!(
        (t.logs.len(), t.planks_world.len(), t.stumps.len()),
        (1, 3, 1)
    );
    assert!(t.logs[0].pos.distance(pos) < 0.001);
    let mut bad = Snapshot::capture(&t);
    bad.hits.push((node, TREE_HITS));
    assert!(!bad.valid());
}

#[test]
fn first_night_remote_trunk_keeps_decimetre_coordinates() {
    let mut c = direct::Control::default();
    let mut t = Timber::default();
    let p = planet::expedition();
    let mut world = World::new();
    c.origin = planet::origin(p);
    t.stream_wood(&c, p, &mut world.commands());
    let n = NodeId {
        seed: terrain::land().0,
        x: p.x + 17,
        z: p.z - 23,
        source: Source::Tree,
    };
    for _ in 0..TREE_HITS {
        t.apply_impact(WorkKind::ChopTree(n), Vec3::ZERO, 1, &mut c)
            .unwrap();
    }
    reload(&mut t, &c, p);
    assert_eq!(c.point(t.fallen_trees[0].root), n.position());
    assert_eq!(t.fallen_trees.len(), 1);
}
