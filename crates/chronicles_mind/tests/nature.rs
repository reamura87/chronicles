use chronicles_ids::CharacterId;
use chronicles_mind::culture::CultureKey;
use chronicles_mind::dialogue::{Conversation, Stance};
use chronicles_mind::era::Era;
use chronicles_mind::family::LegendKind;
use chronicles_mind::lang::Lang;
use chronicles_mind::nature::{Conditions, Hazard};
use chronicles_mind::person::{Activity, Person};
use chronicles_mind::personality::{Facet, Psyche};
use chronicles_mind::soul::{Emotion, Rank, Sex};
use chronicles_mind::{Event, Society};

fn village(seed: u64) -> Society {
    let mut s = Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 120, Lang::Id);
    for _ in 0..5 {
        s.tick_day();
    }
    s
}

fn adults(s: &Society) -> impl Iterator<Item = &Person> {
    s.living()
        .filter(|p| !p.is_player && p.age(s.date) >= s.rules.adult_age)
}

fn count(s: &Society, f: impl Fn(Activity) -> bool) -> usize {
    adults(s).filter(|p| f(p.doing)).count()
}

fn set_facet(s: &mut Society, id: &CharacterId, f: Facet, value: f32) {
    let i = s.idx(id).unwrap();
    s.people[i].psyche.facets.0[f as usize] = value;
}

#[test]
fn a_village_that_hears_no_weather_lives_as_before() {
    let mut s = village(3);
    for _ in 0..20 {
        let report = s.tick_day();
        assert!(
            !report
                .events
                .iter()
                .any(|e| matches!(e, Event::Disaster { .. }))
        );
    }
    assert!(!s.nature.reported);
    assert_eq!(s.nature.damage, 0.0);
    assert!(s.living().all(|p| p.psyche.formed));
}

#[test]
fn a_cyclone_sends_people_indoors_and_the_bold_out() {
    let mut s = village(5);
    let total = adults(&s).count();
    let calm_fear: f32 = adults(&s).map(|p| p.affect.get(Emotion::Fear)).sum();
    let announced = s.weather(Conditions::cyclone(36.0));
    assert!(announced.iter().any(|e| matches!(
        e,
        Event::Disaster {
            hazard: Hazard::Storm,
            began: true,
            ..
        }
    )));
    let safe = count(&s, |a| {
        matches!(
            a,
            Activity::Shelter
                | Activity::Flee
                | Activity::Prepare
                | Activity::Family
                | Activity::Worship
        )
    });
    let out = count(&s, |a| matches!(a, Activity::Rescue | Activity::Watch));
    let working = count(&s, |a| a == Activity::Work);
    println!("{total} adults: {safe} safe, {out} out helping or watching, {working} working");
    assert!(safe * 10 >= total * 7, "{safe} of {total}");
    assert_eq!(working, 0);
    let storm_fear: f32 = adults(&s).map(|p| p.affect.get(Emotion::Fear)).sum();
    assert!(storm_fear > calm_fear + total as f32 * 0.1);

    // Announced once, when it struck, not again at the day's reckoning.
    let report = s.tick_day();
    assert!(
        !report
            .events
            .iter()
            .any(|e| matches!(e, Event::Disaster { began: true, .. }))
    );
    let d = s.nature.ongoing.as_ref().expect("a disaster under way");
    assert!(d.homes_hit > 0);
    // Everyone makes sense of it in their own way.
    let thoughts: std::collections::BTreeSet<&str> = adults(&s)
        .filter_map(|p| p.thoughts.last().map(|t| t.id.as_str()))
        .collect();
    println!("{thoughts:#?}");
    assert!(thoughts.len() >= 3);

    s.weather(Conditions::clear());
    s.tick_day();
    assert!(s.nature.ongoing.is_none());
    assert_eq!(s.nature.history.len(), 1);
    let lived = adults(&s)
        .filter(|p| p.psyche.weathered[Hazard::Storm as usize] == 1)
        .count();
    assert_eq!(lived, adults(&s).count());
    let legends = s
        .houses
        .iter()
        .flat_map(|h| &h.legends)
        .filter(|l| l.kind == LegendKind::Disaster && l.year == s.date.year)
        .count();
    assert!(legends > 0, "a great cyclone enters family lore");
    assert!(adults(&s).any(|p| !p.psyche.moments.is_empty()));
}

#[test]
fn temperament_decides_who_hides_and_who_goes_out() {
    let mut s = village(8);
    let ids: Vec<CharacterId> = adults(&s)
        .filter(|p| p.children.is_empty() && p.spouse.is_none())
        .take(2)
        .map(|p| p.id.clone())
        .collect();
    let (timid, bold) = (&ids[0], &ids[1]);
    for (f, a, b) in [
        (Facet::Fearfulness, 0.95, 0.05),
        (Facet::Prudence, 0.9, 0.05),
        (Facet::Inquisitiveness, 0.2, 0.95),
    ] {
        set_facet(&mut s, timid, f, a);
        set_facet(&mut s, bold, f, b);
    }
    // Only the storm is to frighten them, not a cold in the family.
    for id in [timid, bold] {
        s.get_mut(id).unwrap().affect.calm(Emotion::Fear, 0.0);
    }
    s.weather(Conditions::storm(26.0));
    let doing = |id: &CharacterId| s.get(id).unwrap().doing;
    println!("timid {:?}, bold {:?}", doing(timid), doing(bold));
    assert!(matches!(
        doing(timid),
        Activity::Shelter | Activity::Prepare | Activity::Worship
    ));
    assert!(matches!(doing(bold), Activity::Watch | Activity::Rescue));
    let fear = |id: &CharacterId| s.get(id).unwrap().affect.get(Emotion::Fear);
    assert!(fear(timid) > fear(bold) * 2.0);
}

#[test]
fn drought_ruins_harvests_and_rain_brings_relief() {
    let mut dry = village(11);
    let mut wet = village(11);
    let food = |s: &Society| s.households.iter().map(|h| h.food).sum::<f32>();
    dry.weather(Conditions::drought(0.8));
    wet.weather(Conditions::rain(0.3));
    let mut pray_or_fetch = 0;
    for _ in 0..10 {
        dry.tick_day();
        wet.tick_day();
        pray_or_fetch += count(&dry, |a| {
            matches!(a, Activity::FetchWater | Activity::Worship)
        });
    }
    println!("food: dry {:.0}, wet {:.0}", food(&dry), food(&wet));
    assert!(food(&dry) < food(&wet));
    assert!(pray_or_fetch > 0);
    assert!(
        dry.nature
            .ongoing
            .as_ref()
            .is_some_and(|d| d.hazard == Hazard::Drought)
    );
    let worry: f32 = adults(&dry).map(|p| p.affect.get(Emotion::Fear)).sum();
    let ease: f32 = adults(&wet).map(|p| p.affect.get(Emotion::Fear)).sum();
    assert!(worry > ease);

    dry.weather(Conditions::rain(0.6));
    let joy: f32 = adults(&dry).map(|p| p.affect.get(Emotion::Joy)).sum();
    assert!(joy > adults(&dry).count() as f32 * 0.3);
    assert!(adults(&dry).any(|p| p.thoughts.last().is_some_and(|t| t.id.contains("hujan"))));
    dry.tick_day();
    assert!(dry.nature.ongoing.is_none());
    assert_eq!(
        dry.nature.history.last().map(|d| d.hazard),
        Some(Hazard::Drought)
    );
}

#[test]
fn deep_water_drives_people_to_high_ground() {
    let mut s = village(13);
    s.weather(Conditions::flood(1.3));
    let fled = count(&s, |a| a == Activity::Flee);
    println!("{fled} fled of {}", adults(&s).count());
    assert!(fled * 2 >= adults(&s).count());
    let comfort: f32 = s.households.iter().map(|h| h.comfort).sum();
    s.tick_day();
    assert!(s.households.iter().map(|h| h.comfort).sum::<f32>() < comfort);
    // Fear learned from losing a home stays after the water goes.
    s.weather(Conditions::clear());
    for _ in 0..3 {
        s.tick_day();
    }
    assert!(adults(&s).any(|p| p.psyche.dread(Hazard::Flood) > 0.1));
}

#[test]
fn in_a_storm_they_talk_of_the_storm_and_will_not_go_out() {
    let mut s = village(17);
    s.add_player("Wira", Sex::Male, 27, Rank::Commoner, None);
    let npc = adults(&s)
        .find(|p| p.job.is_some() && p.children.is_empty())
        .map(|p| p.id.clone())
        .unwrap();
    set_facet(&mut s, &npc, Facet::Fearfulness, 0.9);
    s.weather(Conditions::cyclone(30.0));
    let mut conv = Conversation::begin(&mut s, &npc, 0.2).unwrap();

    let hello = conv.say(&mut s, "Halo, apa kabar?", |_, _, _| None);
    println!("hello: ({}) {}", hello.gesture, hello.reply);
    assert!(
        hello.reply.contains("angin") || hello.reply.contains("atap"),
        "{}",
        hello.reply
    );

    let market = conv.say(&mut s, "ayo ke pasar, belanja", |_, _, _| None);
    println!("market: {} [{:?}]", market.reply, market.stance);
    let p = market.judgement.proposal.expect("a proposal");
    assert!(!p.agreed);
    assert_ne!(s.get(&npc).unwrap().doing, Activity::Shop);

    let shelter = conv.say(&mut s, "Masuk ke rumah sekarang!", |_, _, _| None);
    println!("shelter: {} [{:?}]", shelter.reply, shelter.stance);
    assert!(
        matches!(shelter.stance, Stance::Obeying | Stance::Agreeable)
            || shelter
                .judgement
                .proposal
                .as_ref()
                .is_some_and(|p| p.already)
    );
    assert_eq!(s.get(&npc).unwrap().doing, Activity::Shelter);
}

#[test]
fn old_saves_gain_a_psyche_on_load() {
    let mut s = village(19);
    let fresh = s.people[4].psyche.clone();
    s.people[4].psyche = Psyche::default();
    s.after_load();
    let loaded = &s.people[4].psyche;
    assert!(loaded.formed);
    // Facets come from temperament alone, so they are the same ones.
    assert_eq!(loaded.facets, fresh.facets);
}

#[test]
fn weather_keeps_the_world_deterministic() {
    let run = || {
        let mut s = village(23);
        s.weather(Conditions::cyclone(40.0));
        s.tick_day();
        s.weather(Conditions::flood(0.8));
        s.tick_day();
        s.weather(Conditions::clear());
        s.tick_day();
        s
    };
    assert_eq!(run(), run());
}

/// A host that reports every half second sees a cyclone come in by small
/// steps. People must still take cover, and fear no more than in a sudden one.
#[test]
fn a_storm_that_creeps_up_still_sends_people_in_and_the_all_clear_lets_them_out() {
    let fear = |s: &Society| -> f32 { adults(s).map(|p| p.affect.get(Emotion::Fear)).sum() };
    let covered = |s: &Society| {
        count(s, |a| {
            matches!(a, Activity::Shelter | Activity::Flee | Activity::Prepare)
        })
    };
    let mut sudden = village(13);
    sudden.weather(Conditions::cyclone(40.0));
    let mut creeping = village(13);
    let calm_fear = fear(&creeping);
    for step in 0..=80 {
        creeping.weather(Conditions::cyclone(step as f32 * 0.5));
    }
    let total = adults(&creeping).count();
    assert!(
        covered(&creeping) * 2 >= total,
        "{} of {total}",
        covered(&creeping)
    );
    assert!(fear(&creeping) > calm_fear);
    assert!(fear(&creeping) <= fear(&sudden) * 1.25 + 0.5);

    // The storm dies down; once the sky is calm, no one is left hiding.
    for step in (0..=80).rev() {
        creeping.weather(Conditions {
            season: chronicles_mind::nature::Season::Normal,
            ..Conditions::storm(step as f32 * 0.5)
        });
    }
    creeping.weather(Conditions::clear());
    assert_eq!(covered(&creeping), 0);
    assert!(count(&creeping, |a| a == Activity::Repair) > 0);
    assert_eq!(creeping.nature.braced, 0.0);
}
