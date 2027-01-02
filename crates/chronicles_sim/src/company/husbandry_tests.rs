use super::*;
use crate::{
    SimulationCommand,
    wildlife::{Casualty, Species},
};
use chronicles_core::{Character, WalkRect};
use chronicles_time::GameDate;

#[test]
fn old_troughs_keep_their_original_ids_and_invalid_ages_are_rejected() {
    let old: Pasture =
        serde_json::from_str(r#"{"at":{"x":10,"z":0},"ready":15,"fodder":1}"#).unwrap();
    assert!(old.valid(11) && !old.fenced());
    let pair = Pasture::animals(11);
    assert!(old.residents(11).map(|a| (a.species, a.id)).eq(pair));
    assert!(old.residents(11).all(|a| a.adult() && !a.male));
    let mut sim = SimulationEngine::new(GameDate::new(1200, 1, 1).unwrap(), 7, 10);
    sim.record_herd(11, old);
    let mut save = serde_json::to_value(&sim).unwrap();
    save["wildlife"]["pastures"]["11"]["families"][1]["age"] = 1.into();
    assert!(serde_json::from_value::<SimulationEngine>(save).is_err());
}

#[test]
fn scarce_feed_pauses_breeding_and_the_keeper_never_spends_a_ration_twice() {
    let mut sim = SimulationEngine::new(GameDate::new(1200, 1, 1).unwrap(), 7, 10);
    let at = GroundPoint { x: 10, z: 0 };
    let [a, b] = ["leader", "keeper"].map(CharacterId::from);
    for who in [&a, &b] {
        sim.execute(SimulationCommand::AddCharacter(Character {
            id: who.clone(),
            name: who.0.clone(),
            birth_date: GameDate::new(1170, 1, 1).unwrap(),
            home_village: None,
        }))
        .unwrap();
        sim.execute(SimulationCommand::PlaceCharacter {
            character: who.clone(),
            position: at,
        })
        .unwrap();
    }
    let store = Warehouse {
        building: 11,
        access: WalkRect { min: at, max: at },
    };
    let mut party = Company::default();
    assert!(party.order(&sim, &a, &b, Order::Join, 10));
    assert!(party.order(&sim, &a, &b, Order::Assign(Role::Herder), 10));
    let deliver = |sim: &mut SimulationEngine, party: &mut Company, z, kind| {
        assert!(party.collect(sim, &b, Patch { x: 10, z, kind }, 1000));
        if kind == Loose::Branch {
            assert!(party.build_pen(sim, &b, 11, at));
        } else {
            assert!(party.tend_herd(sim, &b, 11, at));
        }
    };
    let visit = |sim: &mut SimulationEngine, party: &mut Company| {
        let due = sim.pasture(11).unwrap().ready.unwrap();
        while sim.tick() < due {
            sim.advance();
        }
        assert!(party.tend_herd(sim, &b, 11, at));
        let out = party.haul(sim, &b).produce;
        if !out.empty() {
            assert!(party.deposit(sim, &b, store));
        }
        assert!(!party.tend_herd(sim, &b, 11, at));
        out
    };
    deliver(&mut sim, &mut party, 0, Loose::Fibre);
    for i in 0..Pasture::SIDES {
        deliver(&mut sim, &mut party, i32::from(i), Loose::Branch);
    }
    let yard = sim.pasture(11).unwrap();
    assert!(yard.fenced());
    assert_eq!(yard.residents(11).count(), 2);
    deliver(&mut sim, &mut party, 1, Loose::Fibre);
    assert_eq!(visit(&mut sim, &mut party).eggs, 1);
    let paired = sim.pasture(11).unwrap();
    assert_eq!(paired.residents(11).count(), 4);
    assert_eq!(paired.pending(), [0, 0]);
    deliver(&mut sim, &mut party, 2, Loose::Fibre);
    let out = visit(&mut sim, &mut party);
    assert_eq!((out.eggs, out.milk), (0, 1));
    assert_eq!(sim.pasture(11).unwrap().pending(), [1, 2]);
    visit(&mut sim, &mut party);
    let hatched = sim.pasture(11).unwrap();
    assert_eq!(hatched.residents(11).count(), 5);
    let chick = hatched.residents(11).find(|a| !a.adult()).unwrap();
    assert_eq!((chick.species, chick.age), (Species::Chicken, 0));
    assert_eq!(hatched.ration(&sim, 11), 3);
    visit(&mut sim, &mut party);
    let hungry = sim.pasture(11).unwrap();
    assert!(hungry.ready.is_none());
    assert_eq!(hungry.pending(), [0, 1]);
    assert_eq!(hungry.residents(11).count(), 5);
    let food = sim.world().harvest.stored(11);
    for _ in 0..100 {
        sim.advance();
    }
    assert!(!party.tend_herd(&mut sim, &b, 11, at));
    assert_eq!(sim.pasture(11), Some(hungry));
    assert_eq!(sim.world().harvest.stored(11), food);
    deliver(&mut sim, &mut party, 3, Loose::Fibre);
    assert_eq!(sim.pasture(11).unwrap().fodder, 1);
    deliver(&mut sim, &mut party, 4, Loose::Fibre);
    sim = serde_json::from_str(&serde_json::to_string(&sim).unwrap()).unwrap();
    assert_eq!(visit(&mut sim, &mut party).eggs, 1);
    let herd = sim.pasture(11).unwrap();
    assert_eq!(herd.residents(11).count(), 6);
    assert!(herd.residents(11).any(|s| s.id == chick.id && s.adult()));
    assert!(
        herd.residents(11)
            .any(|s| s.species == Species::Goat && !s.adult())
    );
    sim.scorch_fauna(chick.id, at, 0, Casualty::COLLAPSE);
    deliver(&mut sim, &mut party, -1, Loose::Fibre);
    for n in 5..=10 {
        if sim.pasture(11).unwrap().wants_feed(sim.tick()) {
            deliver(&mut sim, &mut party, n, Loose::Fibre);
        }
        visit(&mut sim, &mut party);
        if !sim
            .pasture(11)
            .unwrap()
            .residents(11)
            .any(|s| s.id == chick.id)
        {
            break;
        }
    }
    let new = sim
        .pasture(11)
        .unwrap()
        .residents(11)
        .find(|s| s.stall == chick.stall)
        .unwrap();
    assert_ne!(new.id, chick.id);
    assert!(sim.casualty(chick.id).is_some() && sim.casualty(new.id).is_none());
    assert!(sim.world().harvest_valid());
}
