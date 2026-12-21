use chronicles_ids::CharacterId;
use chronicles_mind::conscience::{Response, Stage};
use chronicles_mind::culture::CultureKey;
use chronicles_mind::deed::Deed;
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::soul::{Rank, Sex};
use chronicles_mind::{Event, Society, Witnesses};

fn village(era: Era) -> Society {
    Society::generate(42, era, CultureKey::RiverCurrent, 120, Lang::Id)
}

#[test]
fn a_year_of_life_is_deterministic_and_eventful() {
    let mut a = village(Era::Medieval);
    let mut b = village(Era::Medieval);
    let mut events = Vec::new();
    let start = std::time::Instant::now();
    for _ in 0..365 {
        let ra = a.tick_day();
        let rb = b.tick_day();
        assert_eq!(ra, rb);
        events.extend(ra.events);
    }
    let elapsed = start.elapsed();
    let count = |f: fn(&Event) -> bool| events.iter().filter(|e| f(e)).count();
    println!(
        "people {} alive {} | born {} died {} courting {} married {} theft {} loans {} schemes {} intents {} | 2x365 days in {:?}",
        a.people.len(),
        a.living().count(),
        count(|e| matches!(e, Event::Born { .. })),
        count(|e| matches!(e, Event::Died { .. })),
        count(|e| matches!(e, Event::Courting { .. })),
        count(|e| matches!(e, Event::Married { .. })),
        count(|e| matches!(e, Event::Theft { .. })),
        count(|e| matches!(e, Event::Loan { .. })),
        count(|e| matches!(e, Event::SchemeFormed { .. })),
        count(|e| matches!(e, Event::Intent { .. })),
        elapsed
    );
    assert!(
        count(|e| matches!(e, Event::Courting { .. })) > 0,
        "people should fall in love"
    );
    let json = serde_json::to_string(&a).unwrap();
    let mut back: Society = serde_json::from_str(&json).unwrap();
    back.after_load();
    assert_eq!(back.tick_day(), a.tick_day());
}

#[test]
fn the_player_is_remembered_and_revenge_is_never_instant() {
    let mut s = village(Era::IronAge);
    let player = s.add_player("Wiratama", Sex::Male, 30, Rank::Commoner, Some("trader"));
    // Pick a married adult with a child; the player strikes the child's parent in front of no one but the victim.
    let victim = s
        .living()
        .find(|p| {
            !p.is_player && p.spouse.is_some() && p.age(s.date) > 25 && !p.children.is_empty()
        })
        .map(|p| p.id.clone())
        .unwrap();
    let spouse: CharacterId = s.get(&victim).unwrap().spouse.clone().unwrap();
    s.deed(
        &player,
        Deed::Assault,
        Some(&victim),
        Witnesses::Nobody,
        "outside the granary",
    );
    let v = s.get(&victim).unwrap();
    assert_eq!(
        v.memory.player.count(Deed::Assault),
        1,
        "the victim remembers who hit them"
    );
    assert!(v.bonds[&player].resentment > 0.0);
    let g = v
        .grievances
        .iter()
        .find(|g| g.against == player)
        .expect("a grievance");
    assert_eq!(g.stage, Stage::Shock);
    // Over the following days the victim questions and broods; no physical act before the minimum.
    let mut first_intent_day = None;
    for _ in 0..60 {
        let r = s.tick_day();
        for e in r.events {
            if let Event::Intent { intent, .. } = e {
                if intent.against == player && first_intent_day.is_none() {
                    first_intent_day = Some(s.day);
                    assert!(intent.response.physical() || intent.response == Response::Sabotage);
                }
            }
        }
    }
    if let Some(day) = first_intent_day {
        assert!(
            day >= s.rules.min_deliberation_days,
            "physical answers only after deliberation"
        );
    }
    let v = s.get(&victim).unwrap();
    assert!(
        v.thoughts.len() >= 2,
        "the victim thinks it over: {:?}",
        v.thoughts
    );
    for t in &v.thoughts {
        println!("{} | {}", t.day, t.id);
    }
    // Word gets around: the spouse hears of it eventually, second-hand.
    let sp = s.get(&spouse).unwrap();
    println!("spouse knows: {}", sp.memory.player.count(Deed::Assault));
}

#[test]
fn a_ruler_player_can_legislate_and_people_react() {
    let mut s = village(Era::Classical);
    let player = s.add_player("Aurelia", Sex::Female, 40, Rank::Sovereign, None);
    let old = s.realm.offices[0].holder.clone().unwrap();
    s.realm.offices[0].holder = Some(player.clone());
    let _ = old;
    let before: f32 = s
        .living()
        .filter_map(|p| p.bonds.get(&player))
        .map(|b| b.affection)
        .sum();
    s.decree(&player, chronicles_mind::politics::Law::Tax, 0.45)
        .unwrap();
    let after: f32 = s
        .living()
        .filter_map(|p| p.bonds.get(&player))
        .map(|b| b.affection)
        .sum();
    assert!(after < before, "heavy taxes are resented");
    assert!(
        s.decree(
            &CharacterId::from("npc_00009"),
            chronicles_mind::politics::Law::Tax,
            0.0
        )
        .is_err()
    );
}

#[test]
fn every_era_runs() {
    for era in Era::ALL {
        let mut s = Society::generate(7, era, CultureKey::FirePeak, 60, Lang::En);
        for _ in 0..40 {
            s.tick_day();
        }
        assert!(s.living().count() > 40, "{era:?}");
        assert!(
            s.realm
                .holder(chronicles_mind::politics::OfficeKind::Ruler)
                .is_some()
        );
    }
}

#[test]
fn households_mostly_feed_themselves() {
    for era in [
        Era::Paleolithic,
        Era::Medieval,
        Era::Industrial,
        Era::Modern,
    ] {
        let mut s = Society::generate(3, era, CultureKey::BlueWave, 100, Lang::En);
        let mut loans = 0;
        let mut thefts = 0;
        for _ in 0..180 {
            for e in s.tick_day().events {
                match e {
                    Event::Loan { .. } => loans += 1,
                    Event::Theft { .. } => thefts += 1,
                    _ => {}
                }
            }
        }
        let hungry = s
            .living()
            .filter(|p| p.needs.get(chronicles_mind::soul::Need::Hunger) < 0.5)
            .count();
        let wallets: Vec<i64> = s.households.iter().map(|h| h.wallet).collect();
        println!(
            "{era:?}: loans {loans} thefts {thefts} hungry {hungry}/{} wallets min {} max {} treasury {}",
            s.living().count(),
            wallets.iter().min().unwrap(),
            wallets.iter().max().unwrap(),
            s.realm.treasury
        );
        assert!(
            hungry * 4 < s.living().count(),
            "{era:?}: most people should eat"
        );
    }
}

/// Cost of a day as the village grows. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn day_cost_scales_with_population() {
    for population in [100, 250, 500, 1000] {
        let mut s = Society::generate(
            9,
            Era::Medieval,
            CultureKey::WindPlains,
            population,
            Lang::En,
        );
        for _ in 0..30 {
            s.tick_day();
        }
        let start = std::time::Instant::now();
        for _ in 0..365 {
            s.tick_day();
        }
        let per_day = start.elapsed() / 365;
        let bonds: usize = s.people.iter().map(|p| p.bonds.len()).sum();
        let memories: usize = s.people.iter().map(|p| p.memory.episodes.len()).sum();
        let bytes = serde_json::to_vec(&s).unwrap().len();
        println!(
            "{population:>5} people ({} alive): {per_day:?} per day · {:.1} bonds and {:.1} memories per person · save {} KiB",
            s.living().count(),
            bonds as f32 / s.people.len() as f32,
            memories as f32 / s.people.len() as f32,
            bytes / 1024
        );
    }
}
