use super::*;
use crate::{BlueprintError, VillageLedger, bill};
use chronicles_mind::{culture::CultureKey, era::Era};

fn house() -> Blueprint {
    let mut bp = Blueprint::blank(
        GroundPoint { x: 20, z: 30 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        22,
    );
    for x in 1..=12 {
        for z in 1..=12 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    bp.walls.insert(WallEdge::south(4, 12), WallKind::Doorway);
    bp
}

#[test]
fn stairs_are_independent_across_edits_and_old_saves() {
    let mut bp = house();
    let a = Flight::manual((3, 3), Facing::East, StairShape::Straight, false);
    let b = Flight::manual((8, 6), Facing::South, StairShape::L, false);
    let c = Flight::manual((3, 9), Facing::East, StairShape::U, false);
    bp.place_stair(a).unwrap();
    bp.add_storey().unwrap();
    bp.add_storey().unwrap();
    let old = serde_json::to_value(&bp).unwrap();
    assert!(old.get("additional_stairs").is_none());
    let mut bp: Blueprint = serde_json::from_value(old).unwrap();
    bp.place_stair_from(1, b).unwrap();
    bp.place_stair_from(2, c).unwrap();
    assert_eq!(
        [0, 1, 2, 3].map(|k| bp.flight_from(k)),
        [Some(a), Some(b), Some(c), None]
    );
    let saved = bp.clone();
    assert!(
        bp.place_stair_from(
            1,
            Flight::manual((4, 3), Facing::East, StairShape::Straight, false)
        )
        .is_err()
    );
    assert_eq!(bp, saved);
    bp.place_stair_from(0, c).unwrap();
    bp.place_stair_from(0, a).unwrap();
    assert_eq!(bp, saved);
    let loaded: Blueprint = serde_json::from_str(&serde_json::to_string(&bp).unwrap()).unwrap();
    assert_eq!(loaded, bp);
    loaded.validate().unwrap();
    bp.remove_top().unwrap();
    bp.add_storey().unwrap();
    assert_eq!(bp.flight_from(2), Some(b));
    bp.validate().unwrap();
}

#[test]
fn deck_edits_move_the_physical_posts_and_guards_and_round_trip() {
    let mut bp = house();
    bp.place_stair(Flight::manual(
        (3, 3),
        Facing::East,
        StairShape::Straight,
        false,
    ))
    .unwrap();
    let mut deck = bp.storey(1);
    for x in 13..16 {
        for z in 5..9 {
            deck.paint_cell(x, z, RoomKind::Porch);
        }
    }
    deck.walls.insert(WallEdge::east(12, 6), WallKind::Doorway);
    bp.project_storey(1, deck).unwrap();
    let before = bp.clone();
    assert!(bp.flip_post(1, (6, 6)).is_err());
    assert!(
        bp.flip_guards(1, [WallEdge::east(15, 6), WallEdge::east(12, 6)])
            .is_err()
    );
    assert_eq!(bp, before);
    bp.flip_post(1, (16, 7)).unwrap();
    bp.flip_post(1, (16, 6)).unwrap();
    let blocked = |bp: &Blueprint, z| {
        bp.walk_obstacles()
            .iter()
            .any(|r| r.contains(bp.world_point(160, z)))
    };
    assert!(blocked(&before, 60) && !blocked(&before, 70));
    assert!(!blocked(&bp, 60) && blocked(&bp, 70));
    let outer = [WallEdge::east(15, 6), WallEdge::east(15, 7)];
    let inner = WallEdge::west(15, 6);
    bp.flip_guards(1, outer).unwrap();
    bp.flip_guards(1, [inner]).unwrap();
    let rails = bp.storey(1).rails();
    assert!(outer.iter().all(|e| !rails.contains(e)));
    assert!(rails.contains(&inner));
    let path = bp.storey_obstacles(1);
    assert!(path.iter().all(|r| !r.contains(bp.world_point(159, 65))));
    assert!(path.iter().all(|r| !r.contains(bp.world_point(160, 65))));
    let mut divided = bp.clone();
    divided
        .flip_guards(1, (5..9).map(|z| WallEdge::west(14, z)))
        .unwrap();
    assert_eq!(divided.validate(), Err(BlueprintError::UnreachableDeck));
    assert!(
        bp.storey_obstacles(1)
            .iter()
            .any(|r| r.contains(bp.world_point(150, 65)))
    );
    let saved: Blueprint = serde_json::from_str(&serde_json::to_string(&bp).unwrap()).unwrap();
    assert_eq!(saved, bp);
    saved.validate().unwrap();
    bp.reset_fittings(1).unwrap();
    assert_eq!(bp, before);
}

#[test]
fn a_required_post_can_move_and_overrides_follow_only_their_own_terrace() {
    let mut bp = house();
    for k in 1..=2 {
        bp.add_storey().unwrap();
        let mut deck = bp.storey(k);
        for x in 13..16 {
            for z in 4..10 {
                deck.paint_cell(x, z, RoomKind::Porch);
            }
        }
        deck.walls.insert(WallEdge::east(12, 6), WallKind::Doorway);
        bp.project_storey(k, deck).unwrap();
        let original = bp.clone();
        assert_eq!(
            bp.flip_post(k, (16, 6)),
            Err(BlueprintError::UnsupportedDeck)
        );
        assert_eq!(bp, original);
        bp.flip_post(k, (16, 7)).unwrap();
        bp.flip_post(k, (16, 6)).unwrap();
        assert_eq!(
            bp.flip_post(k, (16, 7)),
            Err(BlueprintError::UnsupportedDeck)
        );
        bp.flip_guards(k, [WallEdge::east(15, 5)]).unwrap();
        bp.validate().unwrap();
    }
    let first = bp.upper[0].clone();
    bp.reset_fittings(2).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &bp.upper[0]));
    assert!(!bp.storey(1).rails().contains(&WallEdge::east(15, 5)));
    assert!(bp.storey(2).rails().contains(&WallEdge::east(15, 5)));
    bp.remove_top().unwrap();
    let mut trimmed = bp.storey(1);
    trimmed.erase_region((15, 4), (15, 9));
    bp.replace_storey(1, trimmed).unwrap();
    bp.validate().unwrap();
    let after = bp.clone();
    bp.reset_fittings(1).unwrap();
    assert_eq!(bp, after);
}

#[test]
fn grid_clearance_matches_cell_centres_even_between_metres() {
    let mut a = house();
    a.place_stair(Flight::manual((5, 5), Facing::North, StairShape::L, true))
        .unwrap();
    let mut deck = a.storey(1);
    deck.paint_cell(13, 6, RoomKind::Porch);
    a.project_storey(1, deck).unwrap();
    let mut b = Blueprint::blank(a.origin, a.era, a.culture, 17);
    for (x, z) in [(0, 0), (19, 19), (4, 6)] {
        b.paint_cell(x, z, RoomKind::Hall);
    }
    for dx in [-221, -205, -47, -10, 0, 130, 140, 151] {
        for i in 0..10 {
            b.origin.x = a.origin.x + dx + i;
            b.origin.z = a.origin.z + if dx < 0 { -120 + i } else { 60 - i };
            for gap in [11, 20] {
                let expected = a.projected_cells().any(|&(x, z)| {
                    let p = a.cell_center(x, z);
                    b.cells.keys().any(|&(i, j)| {
                        let q = b.cell_center(i, j);
                        p.x.abs_diff(q.x).max(p.z.abs_diff(q.z)) < gap
                    })
                });
                assert_eq!(crate::bearing::grid_overlap(&a, &b, gap), expected);
                assert_eq!(crate::bearing::grid_overlap(&b, &a, gap), expected);
            }
        }
    }
}

#[test]
fn manual_runs_rotate_mirror_and_keep_clear_landings() {
    let mut bp = house();
    for shape in [StairShape::Straight, StairShape::L, StairShape::U] {
        for up in [Facing::North, Facing::West, Facing::South, Facing::East] {
            for left in [false, true] {
                let flight = Flight::manual((6, 6), up, shape, left);
                bp.place_stair(flight).unwrap();
                bp.validate().unwrap();
                let cells = flight.cells();
                assert_eq!(
                    cells.len(),
                    match shape {
                        StairShape::U => 6,
                        StairShape::L => 5,
                        _ => 4,
                    }
                );
                let mut prev = 0.;
                for &(x, z) in cells.iter() {
                    let h = flight
                        .height(f32::from(x) + 0.5, f32::from(z) + 0.5)
                        .unwrap();
                    assert!(h >= prev);
                    prev = h;
                }
                assert!(prev > 0.85);
                for &(x, z) in &cells[2..cells.len() - 2] {
                    assert_eq!(
                        flight.height(f32::from(x) + 0.5, f32::from(z) + 0.5),
                        Some(0.5)
                    );
                }
                let [a, b] = flight.landings(&bp);
                assert!(bp.storey_obstacles(0).iter().all(|r| !r.contains(a)));
                assert!(bp.storey_obstacles(1).iter().all(|r| !r.contains(b)));
            }
        }
    }
    bp.add_storey().unwrap();
    let mut up = bp.storey(2);
    up.fixtures.push(Fixture {
        cell: (2, 2),
        kind: FixtureKind::Desk,
        facing: Facing::South,
    });
    bp.replace_storey(2, up).unwrap();
    let before = bp.clone();
    for cell in [(2, 2), (0, 0)] {
        assert_eq!(
            bp.place_stair(Flight::manual(cell, Facing::South, StairShape::L, false)),
            Err(BlueprintError::BlockedStairs)
        );
        assert_eq!(bp, before);
    }
    let mut old = serde_json::to_value(Flight::manual(
        (1, 1),
        Facing::East,
        StairShape::Wall,
        false,
    ))
    .unwrap();
    old.as_object_mut().unwrap().remove("shape");
    assert_eq!(
        serde_json::from_value::<Flight>(old).unwrap().shape,
        StairShape::Wall
    );
}

#[test]
fn resize_a_terrace_without_losing_access_or_duplicating_doors() {
    let mut bp = house();
    bp.place_stair(Flight::manual((4, 4), Facing::East, StairShape::U, false))
        .unwrap();
    let mut up = bp.storey(1);
    for z in 4..7 {
        up.paint_cell(12, z, RoomKind::Porch);
    }
    up.connect_decks((12, 4), (12, 6));
    let entries = up.exterior_entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].outside, (12, 4));
    let first = entries[0].edge;
    assert_eq!(up.walls.get(&first), Some(&WallKind::Doorway));
    assert!(up.rails().contains(&WallEdge::east(12, 4)));
    for z in 7..9 {
        up.paint_cell(12, z, RoomKind::Porch);
    }
    up.connect_decks((12, 7), (12, 8));
    assert_eq!(up.exterior_entries().len(), 1);
    up.erase_region((12, 4), (12, 5));
    up.connect_decks((12, 4), (12, 5));
    assert_eq!(up.walls.get(&first), Some(&WallKind::Solid));
    assert_eq!(up.exterior_entries().len(), 1);
    let new = up.exterior_entries()[0].edge;
    bp.project_storey(1, up).unwrap();
    bp.validate().unwrap();
    let mut up = bp.storey(1);
    up.walls.insert(new, WallKind::Solid);
    bp.replace_storey(1, up).unwrap();
    assert_eq!(bp.validate(), Err(BlueprintError::UnreachableDeck));
    let mut up = bp.storey(1);
    up.walls.insert(WallEdge::east(11, 8), WallKind::Arch);
    bp.replace_storey(1, up).unwrap();
    bp.validate().unwrap();
}

#[test]
fn projecting_wing_occupies_land_and_bears_weight_without_a_ground_room() {
    let mut bp = house();
    bp.place_stair(Flight::manual((4, 4), Facing::East, StairShape::U, false))
        .unwrap();
    let old = bill(&bp);
    let mut deck = bp.storey(1);
    for x in 13..16 {
        for z in 5..9 {
            deck.paint_cell(x, z, RoomKind::Porch);
        }
    }
    deck.walls.insert(WallEdge::east(12, 6), WallKind::Doorway);
    bp.project_storey(1, deck).unwrap();
    bp.validate().unwrap();
    let mut columns = std::collections::BTreeSet::new();
    bp.columns(|p, low, high| {
        assert_eq!((low, high), (0, 1));
        assert!(columns.insert(p));
    });
    assert!(columns.contains(&(16, 5)) && columns.contains(&(16, 9)));
    assert!(!bp.cells.contains_key(&(14, 6)));
    let post = bp.world_point(160, 50);
    assert!(bp.walk_obstacles().iter().any(|r| r.contains(post)));
    let edge = bp.world_point(160, 65);
    assert!(bp.storey_obstacles(1).iter().any(|r| r.contains(edge)));
    assert!(bp.tiles().any(|p| p == (17, 9)));
    assert!(bp.footprint_rect(0).unwrap().contains(post));
    assert!(bill(&bp).total() > old.total());
    let ruin = crate::ruin::Ruin::new(&bp);
    assert!(ruin.part(14, 6, 2).is_some());
    assert!(ruin.part(14, 6, 3).is_none());
    let mut neighbor = house();
    neighbor.origin.x += 140;
    let mut ledger = VillageLedger::default();
    ledger.stake(bp.clone()).unwrap();
    assert!(ledger.overlaps(&neighbor));
    bp.turn_to(33);
    let loaded: Blueprint = serde_json::from_str(&serde_json::to_string(&bp).unwrap()).unwrap();
    assert_eq!(loaded, bp);
    loaded.validate().unwrap();
    let corner = bp.world_point(160, 50);
    assert!(bp.walk_obstacles().iter().any(|r| r.contains(corner)));
    bp.remove_top().unwrap();
    assert_eq!(bp.projected_cells().count(), bp.cells.len());
    assert!(!bp.walk_obstacles().iter().any(|r| r.contains(corner)));
}
