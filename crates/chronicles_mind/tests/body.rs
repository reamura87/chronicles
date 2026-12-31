//! Bodies: wounds that hurt and close, illness that wastes, strength that
//! gives out, and the people who sit at the bedside.
use chronicles_ids::CharacterId;
use chronicles_mind::Society;
use chronicles_mind::body::{Ailment, Cause, Site, complaint, describe, frailty, shows};
use chronicles_mind::culture::CultureKey;
use chronicles_mind::deed::Deed;
use chronicles_mind::dialogue::Conversation;
use chronicles_mind::dialogue::among::{Matter, brings_up};
use chronicles_mind::dialogue::perform::{Cue, Performance};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::person::{Activity, Person};
use chronicles_mind::society::{Event, Witnesses};
use chronicles_mind::soul::{Emotion, Rank, Sex};
use std::collections::BTreeSet;

fn village(seed: u64) -> Society {
    Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id)
}

/// An adult who lives with a grown spouse.
fn married(s: &Society) -> (CharacterId, CharacterId) {
    s.living()
        .filter(|p| (20..45).contains(&p.age(s.date)))
        .find_map(|p| p.spouse.clone().map(|q| (p.id.clone(), q)))
        .expect("a couple")
}

fn days(s: &mut Society, n: usize) -> Vec<Event> {
    (0..n).flat_map(|_| s.tick_day().events).collect()
}

#[test]
fn cold_exposure_is_reversible_and_does_not_heal_wounds_or_spread() {
    use chronicles_mind::body::Body;
    let mut s = village(3);
    let (id, other) = married(&s);
    let old: Body = serde_json::from_str(r#"{"vigour":0.8}"#).unwrap();
    assert_eq!(old.cold.load, 0.);
    s.get_mut(&id).unwrap().body = old;
    let rules = s.rules.clone();
    let b = &mut s.get_mut(&id).unwrap().body;
    b.cold.advance(1., 1., 0.);
    assert_eq!(b.cold.load, 0.);
    b.cold.advance(1., 1., rules.nature.shelter_danger);
    assert!(b.cold.shiver(&rules.nature) > 0.);
    assert_eq!(b.strength(&rules), 0.8);
    b.cold.advance(1., 1., 0.5);
    let frozen = b.cold;
    assert!(b.strength(&rules) < 0.8);
    assert!(b.illness.is_none() && b.wounds.is_empty());
    let restored: Body = serde_json::from_slice(&serde_json::to_vec(b).unwrap()).unwrap();
    assert_eq!(restored.cold, frozen);
    assert!(s.condition(&id).slow() > 0.);
    assert_eq!(s.get(&other).unwrap().body.cold.load, 0.);
    let b = &mut s.get_mut(&id).unwrap().body;
    b.cold.advance(0., 0., 0.25);
    assert!(b.cold.load > 0. && b.cold.load < frozen.load && b.cold.air == 0.);
    b.cold.advance(0., 0., 1.);
    assert_eq!(b.strength(&rules), 0.8);
    assert_eq!(b.cold.shiver(&rules.nature), 0.);
    b.cold.advance(1., 1., 1.);
    let exhausted = b.cold.shiver(&rules.nature);
    assert!(exhausted > 0. && exhausted < frozen.shiver(&rules.nature));
}

#[test]
fn cold_collapse_persists_until_warm_and_a_legacy_maximum_allows_rescue() {
    let mut s = village(3);
    let (a, b) = married(&s);
    s.player = Some(a.clone());
    s.get_mut(&a).unwrap().is_player = true;
    for id in [&a, &b] {
        s.get_mut(id).unwrap().body.cold =
            serde_json::from_str(r#"{"load":1,"air":1}"#).unwrap();
        assert!(!s.chill(id, 1., 1., 0.01));
        assert!(s.condition(id).freezing && s.condition(id).faint);
        assert!(!s.chill(id, 1., 1., 0.10));
        assert!(s.get(id).unwrap().body.cold.critical > 0.);
    }
    // Care without heat cannot wake them. Warming does not heal an injury.
    let vigour = s.get(&b).unwrap().body.vigour;
    assert!(!s.chill(&b, 1., 0., 0.3));
    assert!(s.condition(&b).freezing);
    assert!(!s.chill(&b, 1., 0., 0.7));
    assert!(!s.condition(&b).freezing && s.get(&b).unwrap().alive());
    assert_eq!(s.get(&b).unwrap().body.vigour, vigour);
    assert!(s.chill(&a, 1., 1., 0.2));
    assert!(!s.chill(&a, 0., 0., 1.));
    assert!(!s.get(&a).unwrap().alive());
    assert!(!s.condition(&a).faint);
}

#[test]
fn a_wound_hurts_and_closes() {
    let mut s = village(3);
    let (who, _) = married(&s);
    assert!(!s.condition(&who).suffers());
    let story = s.hurt(
        &who,
        Site::LeftArm,
        0.6,
        Cause::Fall,
        None,
        Witnesses::Nobody,
    );
    assert_eq!(story, None);
    let new = s.condition(&who);
    assert!(new.pain > 0.5 && new.pale > 0.3, "{new:?}");
    assert_eq!(new.site, Some(Site::LeftArm));
    let p = s.get(&who).unwrap();
    assert!(p.body.vigour < 0.9 && p.affect.get(Emotion::Fear) > 0.05);
    let said = complaint(&s, p, Lang::Id, 0).unwrap();
    assert!(
        said.contains("Lengan kiriku") && said.contains("terjatuh"),
        "{said}"
    );
    assert!(describe(&s, p).unwrap().contains("left arm"));

    let mut before = new.pain;
    for _ in 0..40 {
        s.tick_day();
        let now = s.condition(&who).pain;
        assert!(
            now <= before + 1e-4,
            "it does not get worse by itself: {before} to {now}"
        );
        before = now;
    }
    let after = s.condition(&who);
    assert!(after.pain < 0.02 && after.weak < 0.1, "{after:?}");
}

#[test]
fn whoever_was_hurt_by_somebody_fears_them_and_says_so() {
    let mut s = village(5);
    let me = s.add_player("Raka", Sex::Male, 27, Rank::Commoner, None);
    let (who, spouse) = married(&s);
    let hit = s.hurt(
        &who,
        Site::Head,
        0.5,
        Cause::Blow,
        Some(&me),
        Witnesses::These(vec![spouse.clone()]),
    );
    assert!(hit.is_some());
    let p = s.get(&who).unwrap();
    let bond = &p.bonds[&me];
    assert!(bond.fear > 0.3 && bond.affection < 0.0, "{bond:?}");
    assert!(p.body.shock > 0.3);
    assert!(s.get(&spouse).unwrap().bonds[&me].affection < 0.0);
    let said = complaint(&s, p, Lang::Id, 0).unwrap();
    assert!(said.contains("Raka"), "{said}");
    // It stays with them longer than the bruise does.
    days(&mut s, 12);
    let p = s.get(&who).unwrap();
    assert!(p.body.shock > 0.05, "{}", p.body.shock);
    assert!(p.bonds[&me].fear > 0.2, "{}", p.bonds[&me].fear);
    assert!(p.memory.player.count(Deed::Assault) > 0);
}

#[test]
fn an_illness_coughs_wastes_and_passes() {
    let mut s = village(9);
    let (who, _) = married(&s);
    let build = s.get(&who).unwrap().body.weight;
    assert!(s.sicken(&who, Ailment::LungFever, 0.75));
    assert!(
        !s.sicken(&who, Ailment::Cold, 0.3),
        "a cold adds nothing to it"
    );
    let (mut cough, mut ill) = (0.0f32, 0);
    let mut thinnest = build;
    let mut events = Vec::new();
    for _ in 0..60 {
        events.extend(s.tick_day().events);
        let c = s.condition(&who);
        cough = cough.max(c.cough);
        thinnest = thinnest.min(c.weight);
        ill += usize::from(c.cough > 0.1);
        if !s.get(&who).unwrap().alive() || s.get(&who).unwrap().body.illness.is_none() {
            break;
        }
    }
    let p = s.get(&who).unwrap();
    assert!(p.alive(), "a strong adult pulls through this one");
    assert!(
        cough > 0.6 && (6..40).contains(&ill),
        "{cough} for {ill} days"
    );
    assert!(thinnest < build - 0.12, "{build} to {thinnest}");
    assert!(events.contains(&Event::Sickness {
        who: who.clone(),
        began: false
    }));
    days(&mut s, 45);
    let c = s.condition(&who);
    assert!(
        c.weight > thinnest + 0.08,
        "it comes back: {thinnest} to {}",
        c.weight
    );
}

#[test]
fn at_the_end_of_their_strength_people_faint() {
    let mut s = village(11);
    let me = s.add_player("Raka", Sex::Male, 27, Rank::Commoner, None);
    let (who, _) = married(&s);
    for id in [&me, &who] {
        s.hurt(id, Site::Belly, 0.9, Cause::Blade, None, Witnesses::Nobody);
        s.hurt(id, Site::Chest, 0.8, Cause::Blade, None, Witnesses::Nobody);
    }
    assert!(s.condition(&who).faint && s.condition(&me).faint);
    // The player is brought low, but never killed by it.
    s.sicken(&me, Ailment::LungFever, 1.0);
    for _ in 0..30 {
        s.nourish(&me, 0.0, 0.1);
        s.tick_day();
        let p = s.get(&me).unwrap();
        assert!(p.alive() && p.body.vigour >= s.rules.body.spared - 1e-6);
    }
    assert!(s.condition(&me).weight < -0.3, "{:?}", s.condition(&me));
    s.heal(&me);
    let c = s.condition(&me);
    assert!(!c.suffers() && !c.faint && c.weight < -0.3);
}

#[test]
fn the_ill_are_nursed_and_mend_sooner() {
    let (mut nursed, mut sooner, mut tried) = (0, 0.0, 0);
    for seed in 0..12 {
        let mut s = village(seed);
        let (who, spouse) = married(&s);
        s.sicken(&who, Ailment::LungFever, 0.7);
        let mut alone = s.clone();
        alone.rules.body.care = 0.0;
        let mut length = [0; 2];
        for (k, v) in [&mut s, &mut alone].into_iter().enumerate() {
            for _ in 0..50 {
                v.tick_day();
                if k == 0 && v.get(&spouse).unwrap().doing == Activity::Nurse {
                    nursed += 1;
                }
                if v.get(&who).unwrap().body.illness.is_none() {
                    break;
                }
                length[k] += 1;
            }
        }
        tried += 1;
        sooner += (length[1] - length[0]) as f32;
    }
    assert!(
        nursed > tried,
        "{nursed} days at the bedside in {tried} houses"
    );
    assert!(
        sooner / tried as f32 > 0.5,
        "{} days sooner",
        sooner / tried as f32
    );
}

#[test]
fn the_years_weigh_on_nobody_before_fifty() {
    assert_eq!(frailty(18.0), 0.0);
    assert_eq!(frailty(50.0), 0.0);
    assert!((0.2..0.4).contains(&frailty(70.0)));
    assert_eq!(frailty(100.0), 1.0);
}

#[test]
fn people_from_before_have_a_healthy_body() {
    let s = village(2);
    let mut saved = serde_json::to_value(&s).unwrap();
    for p in saved["people"].as_array_mut().unwrap() {
        p.as_object_mut().unwrap().remove("body");
    }
    saved["rules"].as_object_mut().unwrap().remove("body");
    let mut back: Society = serde_json::from_value(saved).unwrap();
    back.after_load();
    assert_eq!(back.rules.body, s.rules.body);
    for p in back.living() {
        let c = back.condition(&p.id);
        assert!(!c.suffers() && !c.faint && c.weight == 0.0);
    }
    back.tick_day();
}

/// How it goes with whole villages over years: what the numbers in
/// `BodyRules` amount to.
#[test]
#[ignore = "takes a while; prints what the rules amount to"]
fn statistics() {
    let years = 6;
    let all: Vec<String> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..6u64)
            .map(|seed| {
                scope.spawn(move || {
                    let mut s = village(seed + 40);
                    let (mut ill, mut faint, mut lived, mut fell, mut died) = (0, 0, 0, 0, 0);
                    let mut of = [0; 4];
                    let mut weights = Vec::new();
                    for d in 0..365 * years {
                        let r = s.tick_day();
                        for e in &r.events {
                            match e {
                                Event::Sickness { who, began: true } => {
                                    fell += 1;
                                    if let Some(x) = &s.get(who).unwrap().body.illness {
                                        of[x.kind as usize] += 1;
                                    }
                                }
                                Event::Died { who, .. } => {
                                    let b = &s.get(who).unwrap().body;
                                    died += i32::from(b.vigour < 0.14);
                                }
                                _ => {}
                            }
                        }
                        for p in s.living() {
                            lived += 1;
                            ill += i32::from(p.body.illness.is_some());
                            faint += i32::from(p.body.faint(&s.rules.body));
                            if d % 365 == 364 {
                                weights.push(p.body.weight);
                            }
                        }
                    }
                    let y = lived as f32 / 365.0;
                    let mean = weights.iter().sum::<f32>() / weights.len() as f32;
                    let (lo, hi) = weights
                        .iter()
                        .fold((1.0f32, -1.0f32), |(a, b), w| (a.min(*w), b.max(*w)));
                    format!(
                        "{} living, {:.2} illnesses a year each {of:?}, ill {:.1} % of days, weak {:.2} %, \
                         {died} died of it ({:.2} % a year), weight {lo:.2} {mean:.2} {hi:.2}",
                        s.living().count(),
                        fell as f32 / y,
                        100.0 * ill as f32 / lived as f32,
                        100.0 * faint as f32 / lived as f32,
                        100.0 * died as f32 / y,
                    )
                })
            })
            .collect();
        hands.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for line in all {
        println!("{line}");
    }
}

/// What `npc` says when `me` says `line` to them, without a voice.
fn asked(s: &Society, npc: &CharacterId, line: &str) -> (String, Performance) {
    let mut s = s.clone();
    let mut talk = Conversation::begin(&mut s, npc, 0.0).unwrap();
    let out = talk.say(&mut s, line, |_, _, _| None);
    (out.reply.clone(), out.performance.clone())
}

#[test]
fn the_ill_and_the_hurt_say_so_when_they_are_asked() {
    let mut s = village(13);
    let me = s.add_player("Raka", Sex::Male, 27, Rank::Commoner, None);
    let (who, spouse) = married(&s);
    let (well, calm) = asked(&s, &who, "Tuanku sehat?");
    assert!(well.contains("sehat"), "{well}");
    assert!(
        calm.marks()
            .all(|m| m.cue != Cue::Cough && m.cue != Cue::Pain)
    );

    let mut ill = s.clone();
    ill.sicken(&who, Ailment::LungFever, 0.8);
    days(&mut ill, 3);
    let mut coughs = 0;
    for line in [
        "Kamu sakit?",
        "Kenapa kamu batuk terus?",
        "Apa kabar?",
        "Wajahmu pucat, kamu sakit?",
    ] {
        let (said, played) = asked(&ill, &who, line);
        println!("{line}  {said}   {}", played.script());
        assert!(
            ["panas", "napas", "Dada", "batuk", "Batuk", "menggigil"]
                .iter()
                .any(|w| said.contains(w)),
            "{line}: {said}"
        );
        assert_eq!(played.text(), said, "a cough takes no words away");
        coughs += played
            .marks()
            .filter(|m| m.cue == Cue::Cough && m.pause > 0.8)
            .count();
    }
    assert!(coughs >= 2, "{coughs}");

    // Whoever hurt them is told so.
    let mut hurt = s.clone();
    hurt.hurt(
        &who,
        Site::RightArm,
        0.7,
        Cause::Blade,
        Some(&me),
        Witnesses::Nobody,
    );
    let (said, played) = asked(&hurt, &who, "Kamu terluka?");
    println!("{said}   {}", played.script());
    assert!(said.contains("Lengan kananku"), "{said}");
    assert!(played.marks().any(|m| m.cue == Cue::Pain));

    // Their own people see it before they are told.
    let matters: Vec<_> = (0..12)
        .filter_map(|seed| brings_up(&ill, &spouse, &who, &[], true, seed))
        .collect();
    let cares: Vec<_> = matters
        .iter()
        .filter(|m| m.matter == Matter::Care)
        .collect();
    assert!(!cares.is_empty());
    for m in cares.iter().take(3) {
        println!("{}", m.raw);
    }
}

#[test]
fn everyone_bears_it_in_their_own_way() {
    let mut s = village(21);
    let ids: Vec<CharacterId> = s
        .living()
        .filter(|p| p.age(s.date) >= 18)
        .map(|p| p.id.clone())
        .collect();
    let mut faces = BTreeSet::new();
    for id in &ids {
        assert_eq!(shows(s.get(id).unwrap(), 0.3), None);
        s.hurt(id, Site::Back, 0.6, Cause::Fall, None, Witnesses::Nobody);
        let p = s.get(id).unwrap();
        let own: BTreeSet<Cue> = (0..20)
            .map(|k| shows(p, k as f32 / 20.0).unwrap())
            .inspect(|(_, k)| assert!((0.2..=1.0).contains(k)))
            .map(|(c, _)| c)
            .collect();
        assert!(own.len() >= 3, "{own:?}");
        faces.extend(own);
    }
    for cue in [Cue::Pain, Cue::Determined, Cue::Cry, Cue::Afraid, Cue::Sad] {
        assert!(faces.contains(&cue), "{cue:?} not in {faces:?}");
    }
    // The hardest of them grit their teeth, the softest weep.
    let by = |tough: bool| {
        ids.iter()
            .map(|id| s.get(id).unwrap())
            .max_by(|a, b| {
                let (x, y) = (a.stoic(), b.stoic());
                if tough {
                    x.total_cmp(&y)
                } else {
                    y.total_cmp(&x)
                }
            })
            .unwrap()
    };
    let share = |p: &Person, cue: Cue| {
        (0..100)
            .filter(|k| shows(p, *k as f32 / 100.0).unwrap().0 == cue)
            .count()
    };
    assert!(share(by(true), Cue::Determined) > share(by(false), Cue::Determined));
    assert!(share(by(false), Cue::Cry) > share(by(true), Cue::Cry));
}

#[test]
fn a_villager_in_the_players_hands_is_spared_like_the_player() {
    let mut s = village(5);
    let (who, _) = married(&s);
    s.player = Some(who.clone());
    for site in [Site::Belly, Site::Chest, Site::Head] {
        s.hurt(&who, site, 0.95, Cause::Blade, None, Witnesses::Nobody);
    }
    s.sicken(&who, Ailment::LungFever, 1.0);
    for _ in 0..60 {
        s.nourish(&who, 0.0, 0.0);
        s.tick_day();
        let p = s.get(&who).unwrap();
        assert!(p.alive() && p.body.vigour >= s.rules.body.spared - 1e-6);
    }
    // What the host reports counts, whatever they did in the village.
    assert!(s.condition(&who).weight < -0.4, "{:?}", s.condition(&who));
}

#[test]
fn whoever_is_looked_after_comes_to_and_remembers_it() {
    let mut s = village(8);
    let me = s.add_player("Raka", Sex::Male, 27, Rank::Commoner, None);
    let (who, _) = married(&s);
    assert!(!s.tend(&me, &who), "there is nothing to look after");
    s.hurt(
        &who,
        Site::Belly,
        0.95,
        Cause::Fall,
        None,
        Witnesses::Nobody,
    );
    s.hurt(&who, Site::Chest, 0.8, Cause::Fall, None, Witnesses::Nobody);
    assert!(s.condition(&who).faint);
    let before = s
        .get(&who)
        .unwrap()
        .bonds
        .get(&me)
        .map_or(0.0, |b| b.affection);
    assert!(s.tend(&me, &who));
    let (now, bond) = (s.condition(&who), s.get(&who).unwrap().bonds[&me].clone());
    assert!(
        !now.faint && now.pain > 0.5,
        "they come to, and it still hurts: {now:?}"
    );
    assert!(
        bond.affection > before + 0.1 && bond.obligation > 0.15,
        "{bond:?}"
    );
    // Not twice a day for the same thanks.
    let vigour = s.get(&who).unwrap().body.vigour;
    assert!(s.tend(&me, &who));
    let p = s.get(&who).unwrap();
    assert_eq!(
        (p.body.vigour, p.bonds[&me].affection),
        (vigour, bond.affection)
    );
    assert!(!s.tend(&who, &who));
}
