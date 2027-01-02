use super::*;
use crate::{
    Bearing, VillageLedger, bill,
    district::{District, Land, Sketch},
};
use chronicles_mind::{culture::CultureKey, era::Era};

fn house() -> Blueprint {
    let mut s = Sketch::default();
    for i in 0..20 {
        for j in 0..18 {
            s.put((i, j), Land::House);
        }
    }
    let mut plan = s
        .compose(
            &District::default(),
            Era::Medieval,
            CultureKey::RiverCurrent,
            9,
        )
        .unwrap();
    assert_eq!(plan.buildings.len(), 1);
    let bp = plan.buildings.pop().unwrap();
    assert_eq!(bp.cells.len(), 360);
    bp
}

#[test]
fn the_lodge_has_a_furnished_shorter_wing_and_room_to_grow() {
    for seed in [1, 5, 23, 97] {
        let mut bp = crate::generate_house(
            seed,
            Era::Medieval,
            CultureKey::RiverCurrent,
            GroundPoint { x: 0, z: 0 },
            crate::HousePreset::Lodge,
        );
        bp.validate().unwrap();
        assert_eq!(bp.cells.len(), 14 * 12);
        assert_eq!(bp.floors, 2);
        let up = bp.storey(1);
        assert_eq!(up.cells.len(), 14 * 12 - 4 * 5);
        assert!(up.fixtures.iter().any(|item| item.kind == FixtureKind::Bed));
        assert!(bp.fixtures.iter().all(|item| item.kind != FixtureKind::Bed));
        bp.add_storey().unwrap();
        bp.validate().unwrap();
    }
}

#[test]
fn four_levels_keep_their_own_geometry_and_bill() {
    let mut bp = house();
    let base = bp.clone();
    let mut cost = bill(&bp);
    bp.turn_to(43);
    let footprint: std::collections::BTreeSet<_> = bp.tiles().collect();
    let expected: std::collections::BTreeSet<_> = bp
        .cells
        .keys()
        .flat_map(|&(i, j)| Bearing::new(43).tiles(bp.origin, i.into(), j.into()))
        .collect();
    assert_eq!(footprint, expected);
    bp.add_storey().unwrap();
    let f = bp.flight().unwrap();
    let (ax, az) = f.cell;
    for k in 1..4 {
        if k > 1 {
            bp.add_storey().unwrap();
        }
        assert_eq!(bp.flight(), Some(f));
        let mut up = bp.storey(k);
        let x = if ax < 10 { 20 - k as i8 } else { k as i8 - 1 };
        for z in 0..18 {
            up.erase_cell(x, z);
        }
        let c = if az < 9 { (9, 15) } else { (9, 1) };
        up.fixtures.push(Fixture {
            cell: c,
            kind: FixtureKind::Chair,
            facing: Facing::South,
        });
        bp.replace_storey(k, up).unwrap();
        bp.validate().unwrap();
        let new = bill(&bp);
        assert!(new.total() > cost.total());
        cost = new;
    }
    assert!(bp.add_storey().is_err());
    assert_eq!(bp.cells, base.cells);
    assert_eq!(bp.fixtures, base.fixtures);
    for k in 1..=3 {
        let up = bp.storey(k);
        assert_eq!(up.cells.len(), (20 - usize::from(k)) * 18);
        assert_eq!(up.fixtures.len(), 1);
    }
    let ruin = crate::ruin::Ruin::new(&bp);
    let removed = if ax < 10 { 19 } else { 0 };
    assert_eq!(
        ruin.part(removed, 6, 2).unwrap().sort,
        crate::ruin::Sort::Roof
    );
    assert!(ruin.part(removed, 6, 3).is_none());
    assert!(ruin.part(9, 6, 8).is_some());
    let mut ledger = VillageLedger::default();
    let id = ledger.stake(bp.clone()).unwrap();
    let restored: VillageLedger =
        serde_json::from_str(&serde_json::to_string(&ledger).unwrap()).unwrap();
    assert!(restored.valid());
    assert_eq!(restored.buildings[&id].blueprint.upper, bp.upper);
    for _ in 0..3 {
        bp.remove_top().unwrap();
    }
    assert!(bp.flight().is_none());
    assert_eq!(bill(&bp), bill(&base));
}
#[test]
fn unsupported_or_cut_off_levels_cannot_be_staked() {
    let mut bp = house();
    bp.add_storey().unwrap();
    let mut up = bp.storey(1);
    up.paint_cell(1, 18, RoomKind::Hall);
    bp.replace_storey(1, up).unwrap();
    assert_eq!(bp.validate(), Err(Error::UnsupportedFloor));
    let mut up = bp.storey(1);
    up.erase_cell(1, 18);
    let (x, z) = bp.flight().unwrap().accesses()[1];
    up.erase_cell(x, z);
    bp.replace_storey(1, up).unwrap();
    assert_eq!(bp.validate(), Err(Error::BlockedStairs));
}
#[test]
fn trimming_an_upper_wing_preserves_partitions_and_closes_new_edges() {
    let mut bp = house();
    bp.add_storey().unwrap();
    let mut up = bp.storey(1);
    let left = bp.stair.unwrap().cell.0 < 10;
    let (from, to, edge, partition) = if left { (19, 13, 13, 12) } else { (0, 6, 7, 8) };
    let outer = WallEdge::west(edge, 8);
    let inner = WallEdge::west(partition, 8);
    up.walls.insert(inner, WallKind::Solid);
    up.walls.insert(outer, WallKind::Doorway);
    up.erase_region((from, 17), (to, 0));
    assert_eq!(up.walls.get(&outer), Some(&WallKind::Solid));
    assert_eq!(up.walls.get(&inner), Some(&WallKind::Solid));
    assert_eq!(up.cells.len(), 13 * 18);
    bp.replace_storey(1, up).unwrap();
    bp.validate().unwrap();
}

#[test]
fn old_frontage_knots_and_no_explicit_levels_still_load() {
    let mut s = Sketch::default();
    for (z, a) in [0, 1, 2, 2, 1, 0].into_iter().enumerate() {
        for x in a..a + 5 {
            s.put((x, z as i32), Land::House);
        }
    }
    let plan = s
        .compose(
            &District::default(),
            Era::Medieval,
            CultureKey::RiverCurrent,
            9,
        )
        .unwrap();
    let bp = &plan.buildings[0];
    let mut old = serde_json::to_value(bp).unwrap();
    old["frontage"]["edges"]
        .as_array_mut()
        .unwrap()
        .truncate(11);
    old["width"] = 10.into();
    old["depth"] = 10.into();
    let loaded: Blueprint = serde_json::from_value(old).unwrap();
    loaded.validate().unwrap();
    assert_eq!(loaded.frontage, bp.frontage);
    assert!(loaded.upper.is_empty());
}
