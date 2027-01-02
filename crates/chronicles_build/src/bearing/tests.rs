use super::*;
use crate::{RoomKind, WallEdge, WallKind};
use chronicles_mind::{culture::CultureKey, era::Era};

fn room() -> Blueprint {
    let mut p = Blueprint::blank(
        GroundPoint { x: -500, z: 330 },
        Era::Medieval,
        CultureKey::RiverCurrent,
        4,
    );
    for x in 1..6 {
        for z in 2..6 {
            p.paint_cell(x, z, RoomKind::Hall);
        }
    }
    p.walls.insert(WallEdge::south(3, 5), WallKind::Doorway);
    p
}
#[test]
fn every_angle_round_trips_and_leaves_the_door_open() {
    let mut plan = room();
    let start = plan.clone();
    let json = serde_json::to_string(&plan).unwrap();
    assert!(!json.contains("bearing"));
    assert_eq!(serde_json::from_str::<Blueprint>(&json).unwrap(), plan);
    for a in 1..=360 {
        plan.turn_to(a);
        let rect = plan.footprint_rect(0).unwrap();
        for &(i, j) in plan.cells.keys() {
            let p = plan.cell_center(i, j);
            assert!(rect.contains(p) && plan.inside_indoor(p));
            assert_eq!(plan.bearing.cell(plan.origin, p), (i.into(), j.into()));
        }
        assert!(!plan.contains_point(plan.cell_center(0, 0)));
        let area = chronicles_core::WalkArea {
            bounds: plan.footprint_rect(20).unwrap(),
            obstacles: plan.walk_obstacles(),
        };
        assert!(area.open(plan.world_point(35, 60)), "{a}");
        assert!(!area.open(plan.world_point(25, 60)), "{a}");
        assert!(
            area.next_leg(plan.world_point(35, 65), plan.world_point(35, 55), 1)
                .is_some(),
            "{a}"
        );
    }
    assert_eq!(plan, start);
}
#[test]
fn two_slanted_houses_may_share_bounds_but_not_a_room() {
    let mut a = room();
    a.turn_to(45);
    let mut b = a.clone();
    b.origin = a.world_point(0, 60);
    assert!(!overlap(&a, &b, 20));
    b.origin = a.world_point(0, 38);
    assert!(overlap(&a, &b, 11));
    b.origin = a.world_point(0, 0);
    b.turn_to(140);
    assert!(overlap(&a, &b, 20));
}
