use chronicles_build::{
    AiPlanProposal, Blueprint, BlueprintError, ConstructionPhase, HousePreset, RoomKind,
    VillageLedger, WallKind, adapt_to_era_culture, apply_proposal, generate_house, style_for,
};
use chronicles_core::{GroundPoint, WalkArea, WalkRect};
use chronicles_mind::culture::{CULTURES, CultureKey};
use chronicles_mind::era::Era;

#[test]
fn all_sixty_era_and_culture_combinations_generate_valid_walkable_homes() {
    let origin = GroundPoint { x: 40, z: 40 };
    for era in Era::ALL {
        for cult in CULTURES {
            for preset in HousePreset::ALL {
                let bp =
                    generate_house(1024 + u64::from(era.index()), era, cult.key, origin, preset);
                bp.validate()
                    .unwrap_or_else(|e| panic!("{era:?}/{:?}/{preset:?} invalid: {e}", cult.key));
                assert!(bp.primary_interior_point().is_some());
                assert!(!bp.design_notes.is_empty());
                assert!(
                    bp.fixtures.iter().any(|f| !f.kind.is_exterior()),
                    "every AI house should be furnished inside"
                );
                let style = style_for(era, cult.key);
                assert!(style.wall_height >= 2.0);
                assert!(style.build_seconds > 0.0);
            }
        }
    }
}

#[test]
fn ai_adapts_messy_player_sketch_into_connected_furnished_blueprint() {
    let mut bp = Blueprint::blank(
        GroundPoint { x: -60, z: 20 },
        Era::Modern,
        chronicles_mind::culture::CultureKey::BlueWave,
        77,
    );
    // Player paints two separate rooms with no doors or furniture yet.
    for x in 1..4 {
        for z in 1..4 {
            bp.paint_cell(x, z, RoomKind::Hall);
        }
    }
    for x in 4..6 {
        for z in 1..4 {
            bp.paint_cell(x, z, RoomKind::Bedroom);
        }
    }
    // Before AI adaptation, there is no exterior doorway so validation fails.
    assert_eq!(bp.validate(), Err(BlueprintError::MissingExteriorDoorway));

    adapt_to_era_culture(&mut bp);
    bp.validate()
        .expect("AI must open exterior & interior doors");
    assert!(
        bp.walls.values().any(|&w| w == WallKind::Window),
        "modern house should receive windows"
    );
    assert!(
        bp.fixtures
            .iter()
            .any(|f| f.kind == chronicles_build::FixtureKind::Bed),
        "bedroom should receive a bed"
    );
}

#[test]
fn completed_building_lets_npc_walk_through_doorway_but_blocks_solid_walls() {
    let origin = GroundPoint { x: 40, z: 40 };
    let bp = generate_house(
        42,
        Era::Medieval,
        chronicles_mind::culture::CultureKey::RiverCurrent,
        origin,
        HousePreset::Cottage,
    );
    let mut ledger = VillageLedger::default();
    let id = ledger.start_construction(bp).expect("valid placement");

    // While under construction, the whole footprint is cordoned off.
    let inside = ledger.buildings[&id]
        .blueprint
        .primary_interior_point()
        .expect("interior point");
    let under_construction_area = WalkArea {
        bounds: WalkRect {
            min: GroundPoint { x: -200, z: -200 },
            max: GroundPoint { x: 200, z: 200 },
        },
        obstacles: ledger.walk_obstacles(),
    };
    assert!(!under_construction_area.open(inside));

    // Advance through all construction phases until complete.
    let mut saw_phases = Vec::new();
    for _ in 0..200 {
        let phase = ledger.buildings[&id].phase();
        if saw_phases.last() != Some(&phase) {
            saw_phases.push(phase);
        }
        if ledger.advance(0.25) {
            break;
        }
    }
    assert_eq!(ledger.buildings[&id].phase(), ConstructionPhase::Complete);
    assert!(saw_phases.contains(&ConstructionPhase::SitePrep));
    assert!(saw_phases.contains(&ConstructionPhase::Framing));
    assert!(saw_phases.contains(&ConstructionPhase::WallsAndOpenings));
    assert!(saw_phases.contains(&ConstructionPhase::Roofing));
    assert!(saw_phases.contains(&ConstructionPhase::Finishing));

    // Once complete, interior is open and reachable from outside via WalkArea BFS!
    let completed_area = WalkArea {
        bounds: WalkRect {
            min: GroundPoint { x: -200, z: -200 },
            max: GroundPoint { x: 200, z: 200 },
        },
        obstacles: ledger.walk_obstacles(),
    };
    assert!(completed_area.open(inside));

    let mut pos = GroundPoint { x: 75, z: 125 }; // outside south of building
    assert!(completed_area.open(pos));
    let mut reached = false;
    for _ in 0..60 {
        pos = completed_area
            .next_leg(pos, inside, 4)
            .expect("path through doorway into interior must exist");
        assert!(completed_area.open(pos));
        if pos == inside {
            reached = true;
            break;
        }
    }
    assert!(
        reached,
        "NPC failed to reach interior point {inside:?}, stopped at {pos:?}"
    );

    // Solid north exterior wall blocks direct crossing.
    let north_wall = GroundPoint {
        x: origin.x + 25,
        z: origin.z + 20,
    };
    assert!(
        !completed_area.open(north_wall),
        "solid north wall at {north_wall:?} must block passage"
    );
}

#[test]
fn llm_proposal_is_safely_validated_and_ledger_round_trips_json() {
    let mut bp = Blueprint::blank(
        GroundPoint { x: -80, z: -80 },
        Era::Renaissance,
        chronicles_mind::culture::CultureKey::FirePeak,
        99,
    );
    let proposal = AiPlanProposal {
        name: Some("Wisma Cendekia Api".into()),
        preset: Some("scholar".into()),
        roof: Some("hip".into()),
        rooms: vec!["study".into(), "bedroom".into()],
        note: Some("Dirancang dengan ruang baca terang dan pondasi batu gunung.".into()),
    };
    apply_proposal(&mut bp, &proposal);
    bp.validate().expect("proposal produces valid blueprint");
    assert_eq!(bp.name, "Wisma Cendekia Api");

    let mut ledger = VillageLedger::default();
    let id = ledger.start_construction(bp.clone()).unwrap();
    // Overlapping placement is rejected.
    assert_eq!(
        ledger.start_construction(bp),
        Err(BlueprintError::OverlapsExisting)
    );
    assert!(ledger.valid());

    let json = serde_json::to_string(&ledger).unwrap();
    let restored: VillageLedger = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, ledger);
    assert!(restored.valid());
    assert!(restored.buildings.contains_key(&id));
}

#[test]
fn home_slots_expose_multiple_distinct_interior_cells_and_yard() {
    let origin = GroundPoint { x: 40, z: 40 };
    let bp = generate_house(
        7,
        Era::Modern,
        chronicles_mind::culture::CultureKey::BlueWave,
        origin,
        HousePreset::FamilyHome,
    );
    let inner = bp.interior_walk_points();
    assert!(inner.len() >= 10, "expected multiple interior cells, got {}", inner.len());
    let uniq: std::collections::BTreeSet<_> = inner.iter().map(|p| (p.x, p.z)).collect();
    assert_eq!(uniq.len(), inner.len(), "interior walk points must be unique");

    let yard = bp.porch_or_yard_point().expect("porch or yard point");
    assert!(!bp.inside_indoor(yard), "yard point must be outside indoor walls");

    let mut ledger = VillageLedger::default();
    let id = ledger.start_construction(bp).unwrap();
    ledger.buildings.get_mut(&id).unwrap().progress = 1.0;
    let slots = ledger.completed_home_slots();
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].0, id);
    assert_eq!(slots[0].1.len(), inner.len());
    assert_eq!(slots[0].2, Some(yard));
}

#[test]
fn a_staked_plan_is_built_from_what_is_brought() {
    use chronicles_build::bill;
    use chronicles_core::harvest::load::Load;
    let of = |era| {
        generate_house(
            7,
            era,
            CultureKey::RiverCurrent,
            GroundPoint { x: 40, z: 40 },
            HousePreset::Cottage,
        )
    };
    for era in Era::ALL {
        let b = bill(&of(era));
        assert!((12..90).contains(&b.total()), "{era:?}: {b:?}");
        // No age builds without wood and stone.
        assert!(b.wood > 0 && b.stone > 0, "{era:?}: {b:?}");
    }
    assert!(bill(&of(Era::Classical)).stone > bill(&of(Era::Medieval)).stone);
    assert!(bill(&of(Era::Medieval)).wood > bill(&of(Era::Classical)).wood);

    let mut village = VillageLedger::default();
    let id = village.stake(of(Era::Medieval)).unwrap();
    let whole = bill(&village.buildings[&id].blueprint);
    // Without material nothing happens, and one walks between the stakes.
    assert!(!village.advance(900.));
    assert!(village.buildings[&id].is_plan() && village.walk_obstacles().is_empty());
    let some = Load { wood: whole.wood, ..Load::default() };
    village.buildings.get_mut(&id).unwrap().stock.as_mut().unwrap().brought = some;
    assert!(village.advance(900.), "the site is fenced off now");
    let r = &village.buildings[&id];
    assert!((r.progress - some.share_of(whole)).abs() < 1e-6 && !r.is_complete());
    assert_eq!(r.lacks(), whole.less(some));
    assert_eq!(village.walk_obstacles().len(), 1);
    let json = serde_json::to_string(&village).unwrap();
    assert_eq!(serde_json::from_str::<VillageLedger>(&json).unwrap(), village);
    // Drawn smaller, it gives back what it no longer takes.
    let mut small = village.buildings[&id].blueprint.clone();
    small.fixtures.clear();
    let back = village.redraw(id, small.clone()).unwrap();
    assert_eq!(back.brought.wood, whole.wood - bill(&small).wood);
    village.buildings.get_mut(&id).unwrap().stock.as_mut().unwrap().brought = whole;
    assert!(village.advance(900.));
    assert!(village.buildings[&id].is_complete());
}

#[test]
fn stairs_lead_down_and_rails_leave_them_open() {
    for era in [Era::Classical, Era::Medieval, Era::Neolithic] {
        for preset in [HousePreset::Cottage, HousePreset::FamilyHome] {
            let bp = generate_house(
                11,
                era,
                CultureKey::RiverCurrent,
                GroundPoint { x: 0, z: 0 },
                preset,
            );
            let stairs = bp.stairs();
            assert!(!stairs.is_empty(), "{era:?} {preset:?}");
            let rails = bp.rails();
            assert!(stairs.iter().all(|s| !rails.contains(&s.0)));
        }
    }
}
