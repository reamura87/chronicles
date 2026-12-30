use super::*;
use crate::dialogue::Conversation;
use crate::soul::Sex;
use crate::{culture::CultureKey, era::Era};

fn village() -> (Society, CharacterId, CharacterId) {
    let mut s = Society::generate(11, Era::Medieval, CultureKey::RiverCurrent, 24, Lang::Id);
    let player = s.add_player("Arthur", Sex::Male, 27, crate::soul::Rank::Commoner, None);
    unattach(&mut s);
    let npc = s
        .people
        .iter()
        .find(|p| !p.is_player && p.sex == Sex::Female && (20..50).contains(&p.age(s.date)))
        .map(|p| p.id.clone())
        .expect("a grown woman");
    s.get_mut(&npc).unwrap().attracted_to = [Sex::Male].into_iter().collect();
    s.set_place(&player, s.get(&npc).unwrap().place);
    (s, npc, player)
}

fn ask(s: &mut Society, npc: &CharacterId, touch: Touch) -> Welcome {
    let mut talk = Conversation::begin(s, npc, 0.0).unwrap();
    let wish = crate::dialogue::touch::Wish {
        touch,
        giver: crate::dialogue::Speaker::Player,
        open: false,
    };
    let prepared = talk.prepare_touch(s, wish);
    talk.commit(s, prepared, None).touch.unwrap().welcome
}

#[test]
fn a_stranger_is_not_married_on_the_spot() {
    let (mut s, npc, player) = village();
    for touch in [Touch::Ring, Touch::Vows, Touch::Avow, Touch::Pinky] {
        assert!(
            matches!(ask(&mut s, &npc, touch), Welcome::Refused(_)),
            "{touch:?}"
        );
    }
    let b = &s.get(&npc).unwrap().bonds[&player];
    assert_eq!(Tie::of(Some(b)), Tie::Acquaintance);
    assert!(b.resentment < 0.05, "asking is no offence");
}

#[test]
fn step_by_step_from_acquaintance_to_marriage() {
    let (mut s, npc, player) = village();
    let mut tie = Tie::Acquaintance;
    while let Some(touch) = tie.next() {
        ripen(&mut s, &npc, &player, touch);
        let said = ask(&mut s, &npc, touch);
        assert!(!matches!(said, Welcome::Refused(_)), "{touch:?}: {said:?}");
        let both = [(&npc, &player), (&player, &npc)]
            .map(|(a, b)| Tie::of(s.get(a).unwrap().bonds.get(b)));
        assert_eq!(both[0], touch.leads_to().unwrap());
        assert!(both[1] >= Tie::Friend, "{both:?}");
        tie = both[0];
    }
    assert_eq!(s.get(&npc).unwrap().spouse.as_ref(), Some(&player));
    assert_eq!(s.get(&player).unwrap().spouse.as_ref(), Some(&npc));
    // Whoever is married is asked by nobody else, and asks nobody.
    let other = s
        .people
        .iter()
        .find(|p| p.sex == Sex::Female && p.id != npc && (20..60).contains(&p.age(s.date)))
        .map(|p| p.id.clone())
        .unwrap();
    s.get_mut(&other).unwrap().attracted_to = [Sex::Male].into_iter().collect();
    ripen(&mut s, &other, &player, Touch::Avow);
    assert_eq!(
        ask(&mut s, &other, Touch::Avow),
        Welcome::Refused(Refusal::Taken)
    );
    part(&mut s, &player, &npc);
    assert!(s.get(&npc).unwrap().spouse.is_none());
    assert_eq!(Tie::of(s.get(&npc).unwrap().bonds.get(&player)), Tie::Cold);
}

#[test]
fn whoever_is_not_drawn_to_them_says_no() {
    let (mut s, npc, player) = village();
    s.get_mut(&npc).unwrap().attracted_to = [Sex::Female].into_iter().collect();
    s.get_mut(&npc).unwrap().bond(&player).affection = 0.8;
    s.get_mut(&npc).unwrap().bond(&player).familiarity = 0.8;
    assert_eq!(
        ask(&mut s, &npc, Touch::Flower),
        Welcome::Refused(Refusal::Unwilling)
    );
    assert!(!matches!(
        ask(&mut s, &npc, Touch::Pinky),
        Welcome::Refused(_)
    ));
}

#[test]
fn a_yes_to_their_own_question_takes_the_step() {
    let (mut s, npc, player) = village();
    ripen(&mut s, &npc, &player, Touch::Avow);
    bind(&mut s, &npc, &player, Tie::Smitten);
    let mut talk = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    talk.comes_for(Overture::Asks(Touch::Avow));
    let first = talk.open(&mut s, None);
    assert!(first.reply.contains("kekasih"), "{}", first.reply);
    let prepared = talk.prepare(&s, "Ya, aku mau!");
    let out = talk.commit(&mut s, prepared, None);
    assert!(out.touch.unwrap().accepted());
    assert_eq!(
        Tie::of(s.get(&npc).unwrap().bonds.get(&player)),
        Tie::Sweetheart
    );
}

#[test]
fn people_come_up_to_the_player_for_different_reasons() {
    let (mut s, _, player) = village();
    let mut seen = std::collections::BTreeSet::new();
    let folk: Vec<CharacterId> = s.people.iter().map(|p| p.id.clone()).collect();
    for day in 0..12 {
        for (k, id) in folk.iter().enumerate() {
            if *id == player {
                continue;
            }
            let bond = s.get_mut(id).unwrap().bond(&player);
            bond.contact_days = (k % 5) as u32;
            bond.last_day = day - (k % 6) as i64;
            bond.affection = 0.1 * (k % 9) as f32 - 0.35;
            bond.familiarity = 0.1 * (k % 8) as f32;
            if let Some((why, much)) = overture(&s, id, &player) {
                assert!((0.0..=1.0).contains(&much));
                // A child comes with a question and with nothing else.
                let grown = s.get(id).unwrap().age(s.date) >= 18;
                assert_eq!(why == Overture::Curious, !grown);
                seen.insert(format!("{why:?}"));
                assert_eq!(overture(&s, id, &player), Some((why, much)));
            }
        }
        s.day += 1;
    }
    assert!(seen.len() >= 6, "{seen:?}");
}

#[test]
fn a_bond_without_friendship_is_saved_as_before() {
    let old = r#"{"affection":0.3,"familiarity":0.2,"last_day":4,"contact_days":2}"#;
    let b: Bond = serde_json::from_str(old).unwrap();
    assert_eq!(b.friendship, Friendship::None);
    assert!(!serde_json::to_string(&b).unwrap().contains("friendship"));
}
