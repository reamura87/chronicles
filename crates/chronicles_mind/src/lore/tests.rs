use super::*;
use crate::culture::CultureKey;
use crate::era::Era;

fn towns() -> impl Iterator<Item = Society> {
    [Era::Paleolithic, Era::Classical, Era::Medieval]
        .into_iter()
        .flat_map(|era| {
            (1..5).map(move |seed| {
                Society::generate(seed, era, CultureKey::RiverCurrent, 40, Lang::Id)
            })
        })
}

#[test]
fn everybody_has_a_family_that_could_have_been() {
    for s in towns() {
        for p in &s.people {
            let t = s.tree(&p.id).unwrap();
            assert_eq!(s.tree(&p.id).unwrap(), t);
            assert_eq!(t.parents.len(), 2, "{}", p.name);
            assert!(t.grandparents.len() >= 2 && t.grandparents.len() <= 4);
            for r in &t.parents {
                let gap = p.birth.year - r.born;
                assert!((16..=54).contains(&gap), "{} {gap}", p.name);
                assert!(r.died.is_none_or(|y| y >= p.birth.year && y <= s.date.year));
                assert!(r.id.is_some() || !p.parents.iter().any(|_| true));
            }
            let sexes: std::collections::BTreeSet<_> = t.parents.iter().map(|r| r.sex).collect();
            assert_eq!(sexes.len(), 2);
            // A couple are not brother and sister.
            if let Some(q) = p.spouse.as_ref().and_then(|id| s.get(id)) {
                assert_eq!(t.marital, Marital::Married);
                let theirs = s.tree(&q.id).unwrap().parents;
                assert_ne!(theirs[0].name.clone() + &theirs[1].name, {
                    t.parents[0].name.clone() + &t.parents[1].name
                });
                assert_eq!(t.in_laws.len(), 2);
                assert!(!t.siblings.iter().any(|r| r.id.as_ref() == Some(&q.id)));
            }
            for c in &t.children {
                let back = s.tree(c.id.as_ref().unwrap()).unwrap();
                assert!(back.parents.iter().any(|r| r.id.as_ref() == Some(&p.id)));
            }
        }
    }
}

#[test]
fn a_life_is_told_in_order_and_ends_today() {
    let mut chapters = 0;
    for s in towns() {
        for p in &s.people {
            let pages = s.chronicle(&p.id);
            assert_eq!(pages[0].chapter, Chapter::Birth, "{}: {pages:?}", p.name);
            assert!(pages.is_sorted_by_key(|x| x.year));
            assert!(pages.iter().all(|x| x.year <= s.date.year));
            assert!(
                pages
                    .iter()
                    .all(|x| !x.en.contains("  ") && !x.id.contains("  "))
            );
            chapters += pages.len();
            if let Some(c) = s.career(&p.id) {
                assert!(c.since >= p.birth.year + 12 && !c.teacher.is_empty());
                assert!(c.years < 4 || c.level > Level::Apprentice);
            }
        }
    }
    let people: usize = towns().map(|s| s.people.len()).sum();
    println!("{:.1} pages a life", chapters as f32 / people as f32);
    assert!(chapters > people * 3);
}

#[test]
fn widowed_is_not_unmarried() {
    let mut s = towns().last().unwrap();
    let (a, b) = s
        .people
        .iter()
        .find_map(|p| Some((p.id.clone(), p.spouse.clone()?)))
        .unwrap();
    s.die(&b, None);
    let t = s.tree(&a).unwrap();
    assert_eq!(t.marital, Marital::Widowed);
    assert!(t.partner.unwrap().died.is_some());
    let p = s.get(&a).unwrap();
    let says = s.tells(p, Ask::Marital, Lang::Id).unwrap();
    assert!(says.contains("sudah tiada"), "{says}");
}

#[test]
fn it_is_told_to_whoever_asks_and_to_nobody_else() {
    for (text, want) in [
        ("Siapa ayahmu?", Some(Ask::Father)),
        ("Siapa nama ayah kamu?", Some(Ask::Father)),
        ("Ceritakan tentang ibumu.", Some(Ask::Mother)),
        ("Who is your father?", Some(Ask::Father)),
        ("Siapa orang tuamu?", Some(Ask::Parents)),
        ("Kau punya saudara?", Some(Ask::Siblings)),
        ("Do you have any brothers?", Some(Ask::Siblings)),
        ("Siapa istrimu?", Some(Ask::Partner)),
        ("Apa kau sudah menikah?", Some(Ask::Marital)),
        ("Kamu punya anak?", Some(Ask::Children)),
        ("Ceritakan tentang dirimu.", Some(Ask::Life)),
        ("Siapa kau?", Some(Ask::Life)),
        ("Who are you?", Some(Ask::Life)),
        ("Sudah berapa lama kau jadi petani?", Some(Ask::Craft)),
        ("Siapa kepala prajurit di sini?", Some(Ask::Guard)),
        ("Siapa yang memerintah di sini?", Some(Ask::Ruler)),
        (
            "Bagaimana cara bicara dengan bangsawan?",
            Some(Ask::Manners),
        ),
        ("Apa akan ada perang?", Some(Ask::War)),
        // Their own family, an old man, and nothing at all.
        ("Ayahku sakit, kau tahu obatnya?", None),
        ("Kau lihat ayahku?", None),
        ("Siapa orang tua itu?", None),
        ("Ayahmu sudah pulang.", None),
        ("Mau ke mana?", None),
        ("Kamu lihat anak saya?", None),
    ] {
        assert_eq!(asked(text, text.contains('?')), want, "{text}");
    }
    let all = [
        Ask::Father,
        Ask::Mother,
        Ask::Parents,
        Ask::Grandparents,
        Ask::Siblings,
        Ask::Partner,
        Ask::Children,
        Ask::Marital,
        Ask::Life,
        Ask::Ruler,
        Ask::War,
        Ask::Manners,
    ];
    let mut shown = false;
    for mut s in towns() {
        let there: Vec<_> = s.people.iter().map(|p| p.id.clone()).collect();
        s.muster(3, &there);
        for p in &s.people {
            for (ask, lang) in all.iter().flat_map(|a| [(*a, Lang::Id), (*a, Lang::En)]) {
                let says = s.tells(p, ask, lang).unwrap();
                assert!(says.len() > 8 && says.len() < 420, "{ask:?}: {says}");
                assert!(
                    !says.contains("  ") && !says.contains(" ,"),
                    "{ask:?}: {says}"
                );
                if !shown && s.era == Era::Medieval {
                    println!("{ask:?}: {says}");
                }
            }
            assert!(s.tells(p, Ask::Guard, Lang::Id).is_some());
            shown |= s.era == Era::Medieval;
        }
    }
}

#[test]
fn a_question_is_answered_without_any_voice() {
    use crate::dialogue::Conversation;
    let mut s = Society::generate(11, Era::Medieval, CultureKey::RiverCurrent, 24, Lang::Id);
    let me = s.add_player("Arthur", Sex::Male, 27, crate::soul::Rank::Commoner, None);
    let npc = s
        .people
        .iter()
        .find(|p| !p.is_player && p.rank < crate::soul::Rank::Notable && p.age(s.date) > 24)
        .unwrap()
        .id
        .clone();
    s.set_place(&me, s.get(&npc).unwrap().place);
    let dad = s.tree(&npc).unwrap().parents[0].name.clone();
    let mut c = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let asks = c.prepare(&s, "Siapa nama ayahmu?");
    assert!(asks.moment.contains(&dad), "{}", asks.moment);
    let out = c.commit(&mut s, asks, None);
    assert!(out.reply.contains(&dad), "{dad}: {}", out.reply);
    // Unasked, no name of the family is given away to the voice.
    let plain = c.prepare(&s, "Hari ini ramai, ya.");
    assert!(!plain.moment.contains("What they can answer"));
}

#[test]
fn a_noble_puts_up_with_so_much_and_no_more() {
    use crate::dialogue::Conversation;
    let mut s = Society::generate(77, Era::Medieval, CultureKey::RiverCurrent, 24, Lang::Id);
    let me = s.add_player("Arthur", Sex::Male, 27, crate::soul::Rank::Commoner, None);
    let ruler = s
        .realm
        .holder(crate::politics::OfficeKind::Ruler)
        .unwrap()
        .clone();
    s.set_place(&me, s.get(&ruler).unwrap().place);
    let form = s.form_of(s.get(&ruler).unwrap()).id;
    // A rude one is shown the door.
    let mut rude = s.clone();
    let mut c = Conversation::begin(&mut rude, &ruler, 0.0).unwrap();
    let mut said = Vec::new();
    for line in [
        "Hei, kau.",
        "Kau sibuk?",
        "Apa kabar istrimu?",
        "Kau diam saja?",
        "Hei kau!",
    ] {
        if c.ended {
            break;
        }
        let p = c.prepare(&rude, line);
        said.push(c.commit(&mut rude, p, None).reply);
    }
    assert!(c.ended && said.len() >= 2, "{said:?}");
    assert!(said[0].contains(form), "{said:?}");
    // Nobody who rules takes a bow amiss, whoever they are.
    for seed in 0..12 {
        let mut s = Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 24, Lang::Id);
        s.seat = Some(crate::standing::Standing::Village);
        let me = s.add_player(
            "Wira",
            crate::soul::Sex::Male,
            24,
            crate::soul::Rank::Commoner,
            None,
        );
        let nobles: Vec<_> = s
            .people
            .iter()
            .filter(|p| s.courtly(p, s.get(&me).unwrap()).is_some())
            .map(|p| p.id.clone())
            .collect();
        for id in nobles {
            let mut s = s.clone();
            let mut c = Conversation::begin(&mut s, &id, 0.0).unwrap();
            let of = |s: &Society| s.get(&id).unwrap().bonds.get(&me).map_or(0., |b| b.respect);
            let before = of(&s);
            let p = c.prepare_bow(&s);
            let out = c.commit(&mut s, p, None);
            // They keep their hands to themselves.
            assert!(!out.reply.contains("Tangan"), "{seed}: {}", out.reply);
            assert!(
                of(&s) >= before,
                "{seed}: {} {}",
                out.reply,
                of(&s) - before
            );
        }
    }
    // A bow and the right word, and they listen.
    let mut c = Conversation::begin(&mut s, &ruler, 0.0).unwrap();
    let before = s
        .get(&ruler)
        .unwrap()
        .bonds
        .get(&me)
        .map_or(0., |b| b.respect);
    let p = c.prepare_bow(&s);
    let bow = c.commit(&mut s, p, None);
    assert!(!bow.reply.is_empty() && !bow.ended);
    let p = c.prepare(&s, &format!("Salam, {form}. Hamba mohon waktu sebentar."));
    let out = c.commit(&mut s, p, None);
    assert!(out.judgement.court.unwrap().slip.is_none());
    assert_eq!(c.grace(&s), Some(1.));
    assert!(s.get(&ruler).unwrap().bonds[&me].respect > before);
    let after = rude.get(&ruler).unwrap().bonds[&me].respect;
    assert!(after < before, "{after} {before}");
}
