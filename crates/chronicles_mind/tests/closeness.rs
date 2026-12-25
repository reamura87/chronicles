//! What is said to somebody stays with them and goes on working, and
//! whether they want to be touched is theirs to say.
use chronicles_ids::CharacterId;
use chronicles_mind::Society;
use chronicles_mind::bond::{Bond, Kin, Romance};
use chronicles_mind::culture::CultureKey;
use chronicles_mind::deed::Deed;
use chronicles_mind::dialogue::touch::{Refusal, Touch, Welcome, Wish, welcome};
use chronicles_mind::dialogue::{Conversation, Outcome, Reading, Speaker, Spoken, Stance};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::person::Person;
use chronicles_mind::soul::{Rank, Sex};

/// A village, the player, and a grown villager of the other sex who is free.
fn village(seed: u64) -> (Society, CharacterId, CharacterId) {
    try_village(seed).expect("somebody free")
}

fn try_village(seed: u64) -> Option<(Society, CharacterId, CharacterId)> {
    let mut s = Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 80, Lang::Id);
    let player = s.add_player("Wiratama", Sex::Male, 28, Rank::Commoner, Some("farmer"));
    let today = s.date;
    let npc = s
        .living()
        .find(|p| {
            !p.is_player
                && p.sex == Sex::Female
                && p.spouse.is_none()
                && p.rank == Rank::Commoner
                && (19..45).contains(&p.age(today))
        })
        .map(|p| p.id.clone())?;
    Some((s, player, npc))
}

fn person<'a>(s: &'a mut Society, id: &CharacterId) -> &'a mut Person {
    s.get_mut(id).expect("a person")
}

fn bond<'a>(s: &'a mut Society, npc: &CharacterId, player: &CharacterId) -> &'a mut Bond {
    person(s, npc).bond(player)
}

fn affection(s: &Society, npc: &CharacterId, player: &CharacterId) -> f32 {
    s.get(npc)
        .unwrap()
        .bonds
        .get(player)
        .map_or(0.0, |b| b.affection)
}

fn say(s: &mut Society, npc: &CharacterId, lines: &[&str]) -> Vec<Outcome> {
    let mut conv = Conversation::begin(s, npc, 0.0).unwrap();
    lines
        .iter()
        .map(|line| conv.say(s, line, |_, _, _| None))
        .collect()
}

fn close(s: &mut Society, npc: &CharacterId, player: &CharacterId) {
    let b = bond(s, npc, player);
    b.affection = 0.7;
    b.familiarity = 0.9;
    b.reliable(6.0);
}

fn marry(s: &mut Society, npc: &CharacterId, player: &CharacterId) {
    let (a, b) = (s.idx(npc).unwrap(), s.idx(player).unwrap());
    s.wed(a, b);
    let b = bond(s, npc, player);
    b.affection = 0.75;
    b.familiarity = 0.9;
}

fn wants(s: &Society, npc: &CharacterId, player: &CharacterId, touch: Touch) -> Welcome {
    let wish = Wish {
        touch,
        giver: Speaker::Player,
        open: false,
    };
    welcome(s, s.get(npc).unwrap(), s.get(player).unwrap(), wish, 0, 0.0)
}

fn taken(w: Welcome) -> bool {
    !matches!(w, Welcome::Refused(_))
}

#[test]
fn every_sentence_is_kept_for_good() {
    let (mut s, player, npc) = village(11);
    let lines = [
        "Halo, apa kabar?",
        "Perahuku bocor semalam.",
        "Aku menanam tiga pohon mangga di belakang rumah.",
        "Adikku sakit sejak kemarin lusa.",
        "Kalau panen berhasil, aku mau beli kerbau.",
        "Langit sore ini merah sekali.",
    ];
    say(&mut s, &npc, &lines);
    for _ in 0..400 {
        s.tick_day();
    }
    let said = s.get(&npc).unwrap().memory.said_by(&player);
    for line in lines {
        assert!(said.iter().any(|x| x.words == line), "forgotten: {line}");
    }
    // Said again it is the same memory, and they know how often.
    let day = s.day;
    say(&mut s, &npc, &["perahuku bocor semalam"]);
    let said = s.get(&npc).unwrap().memory.said_by(&player);
    assert_eq!(said.len(), lines.len());
    let boat = said.iter().find(|x| x.words.contains("Perahu")).unwrap();
    assert_eq!((boat.times, boat.day), (2, day));
    assert!(boat.first.is_some_and(|d| d < day));
    // And it survives a save.
    let json = serde_json::to_string(&s).unwrap();
    let mut back: Society = serde_json::from_str(&json).unwrap();
    back.after_load();
    assert_eq!(back.get(&npc).unwrap().memory.said_by(&player), said);
}

#[test]
fn asked_whether_they_remember_they_quote_it() {
    let (mut s, _player, npc) = village(11);
    say(
        &mut s,
        &npc,
        &["Perahuku bocor semalam.", "Aku menanam tiga pohon mangga."],
    );
    s.tick_day();
    let out = say(
        &mut s,
        &npc,
        &["Kau ingat apa yang kubilang soal pohon mangga?"],
    );
    println!("{}", out[0].reply);
    assert!(
        out[0].reply.contains("tiga pohon mangga"),
        "{}",
        out[0].reply
    );
    assert!(out[0].reply.to_lowercase().contains("kemarin"));
    // What was never said is not made up.
    let out = say(&mut s, &npc, &["Kau ingat ceritaku tentang harimau putih?"]);
    println!("{}", out[0].reply);
    assert!(!out[0].reply.contains('"'), "{}", out[0].reply);
}

#[test]
fn cruel_words_cut_deepest_after_kind_ones() {
    let cut = |before: Option<&str>| {
        let (mut s, player, npc) = village(11);
        close(&mut s, &npc, &player);
        if let Some(line) = before {
            say(&mut s, &npc, &[line]);
            s.tick_day();
            // The same bond in both worlds: only the words differ.
            close(&mut s, &npc, &player);
        }
        let start = affection(&s, &npc, &player);
        let out = say(
            &mut s,
            &npc,
            &["Aku menyesal pernah mengenalmu. Aku benci kamu."],
        );
        (start - affection(&s, &npc, &player), out[0].clone())
    };
    let (plain, _) = cut(None);
    let (broken, out) = cut(Some("Aku sayang kamu, kau sangat berarti bagiku."));
    println!("without {plain}, after kind words {broken}: {}", out.reply);
    assert!(plain > 0.0 && broken > plain * 1.05, "{plain} {broken}");
    assert!(
        out.reply.contains("sayang kamu"),
        "the kind words are held up to the player: {}",
        out.reply
    );
}

#[test]
fn kind_words_are_doubted_while_cruel_ones_are_fresh() {
    let gained = |before: Option<&str>| {
        let (mut s, player, npc) = village(11);
        close(&mut s, &npc, &player);
        if let Some(line) = before {
            say(&mut s, &npc, &[line]);
            s.tick_day();
        }
        close(&mut s, &npc, &player);
        bond(&mut s, &npc, &player).resentment = 0.0;
        person(&mut s, &npc).grievances.clear();
        let start = affection(&s, &npc, &player);
        let out = say(
            &mut s,
            &npc,
            &["Kau sangat berarti bagiku, aku ada untukmu."],
        );
        (affection(&s, &npc, &player) - start, out[0].clone())
    };
    let (plain, _) = gained(None);
    let (doubted, out) = gained(Some("Kau tidak berguna. Aku benci kamu."));
    println!(
        "without {plain}, after cruel words {doubted}: {}",
        out.reply
    );
    assert!(plain > 0.0 && doubted < plain * 0.9, "{plain} {doubted}");
}

#[test]
fn words_go_on_working_for_days_and_wear_off() {
    let drift = |line: &str| {
        let (mut s, player, npc) = village(11);
        close(&mut s, &npc, &player);
        say(&mut s, &npc, &[line]);
        // Compare with the same days without the word's afterlife.
        let mut still = s.clone();
        still.rules.words.echo = 0.0;
        let gap =
            |s: &Society, t: &Society| affection(s, &npc, &player) - affection(t, &npc, &player);
        let mut way = Vec::new();
        for _ in 0..90 {
            s.tick_day();
            still.tick_day();
            way.push(gap(&s, &still));
        }
        way
    };
    let cruel = drift("Aku menyesal pernah mengenalmu. Aku benci kamu.");
    let kind = drift("Aku sayang kamu, kau sangat berarti bagiku.");
    println!("cruel {:?}\nkind {:?}", &cruel[..20], &kind[..20]);
    assert!(cruel[20] < -0.004, "{}", cruel[20]);
    assert!(kind[20] > 0.001, "{}", kind[20]);
    // It wears off: the later weeks hardly add to it, and it stays bounded.
    assert!((cruel[89] - cruel[45]).abs() < 0.3 * cruel[45].abs() + 0.002);
    assert!(cruel.iter().chain(&kind).all(|x| x.abs() < 0.08));
}

#[test]
fn older_saves_keep_what_they_remembered() {
    let (mut s, player, npc) = village(11);
    let mut json = serde_json::to_value(&s).unwrap();
    let i = s.idx(&npc).unwrap();
    json["people"][i]["memory"]["sayings"] =
        serde_json::json!([[-3, "Aku akan selalu menolongmu."]]);
    json["rules"].as_object_mut().unwrap().remove("words");
    s = serde_json::from_value(json).unwrap();
    s.after_load();
    Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let memory = &s.get(&npc).unwrap().memory;
    assert!(memory.sayings.is_empty());
    assert_eq!(
        memory.said_by(&player)[0].words,
        "Aku akan selalu menolongmu."
    );
}

#[test]
fn how_near_two_are_decides_what_is_welcome() {
    let (mut s, player, npc) = village(11);
    // Strangers shake hands and no more.
    assert!(taken(wants(&s, &npc, &player, Touch::Handshake)));
    for t in [
        Touch::Hug,
        Touch::KissCheek,
        Touch::KissLips,
        Touch::Carry,
        Touch::HandInHand,
    ] {
        assert!(!taken(wants(&s, &npc, &player, t)), "{t:?} with a stranger");
    }
    // A dear friend may be held, and is not kissed on the lips.
    close(&mut s, &npc, &player);
    assert!(taken(wants(&s, &npc, &player, Touch::Hug)));
    assert!(!taken(wants(&s, &npc, &player, Touch::KissLips)));
    // Husband and wife.
    marry(&mut s, &npc, &player);
    for t in Touch::ALL {
        let w = wants(&s, &npc, &player, t);
        assert!(taken(w), "{t:?} with the husband: {w:?}");
    }
    // Not while she is angry with him.
    bond(&mut s, &npc, &player).resentment = 0.6;
    for t in Touch::ALL {
        assert_eq!(
            wants(&s, &npc, &player, t),
            Welcome::Refused(Refusal::Sore),
            "{t:?}"
        );
    }
}

#[test]
fn nobody_under_age_and_no_kin_is_kissed() {
    let (mut s, player, npc) = village(11);
    let today = s.date;
    let young: Vec<CharacterId> = s
        .living()
        .filter(|p| (4..18).contains(&p.age(today)))
        .map(|p| p.id.clone())
        .collect();
    assert!(young.len() > 5);
    for id in &young {
        close(&mut s, id, &player);
        for kin in [None, Some(Kin::Child), Some(Kin::Sibling)] {
            bond(&mut s, id, &player).kin = kin;
            for t in Touch::ALL {
                let hands = matches!(t, Touch::Handshake | Touch::Salim);
                assert_eq!(taken(wants(&s, id, &player, t)), hands, "{t:?} {kin:?}");
            }
        }
    }
    for kin in [
        Kin::Parent,
        Kin::Child,
        Kin::Sibling,
        Kin::ParentInLaw,
        Kin::ChildInLaw,
    ] {
        close(&mut s, &npc, &player);
        bond(&mut s, &npc, &player).kin = Some(kin);
        assert_eq!(
            wants(&s, &npc, &player, Touch::KissLips),
            Welcome::Refused(Refusal::Kin)
        );
        assert!(taken(wants(&s, &npc, &player, Touch::Hug)), "{kin:?}");
    }
}

#[test]
fn somebody_in_love_is_shy_and_somebody_married_says_no() {
    let (mut s, player, npc) = village(11);
    close(&mut s, &npc, &player);
    {
        let b = bond(&mut s, &npc, &player);
        b.romance = Romance::Courting;
        b.attraction = 0.7;
    }
    person(&mut s, &npc).values.tradition = 0.3;
    assert!(taken(wants(&s, &npc, &player, Touch::HandInHand)));
    assert!(taken(wants(&s, &npc, &player, Touch::KissLips)));
    person(&mut s, &npc).values.tradition = 0.9;
    assert_eq!(
        wants(&s, &npc, &player, Touch::KissLips),
        Welcome::Refused(Refusal::Unwed)
    );
    // Married to somebody else.
    let other = s
        .living()
        .find(|p| p.sex == Sex::Male && p.id != player && p.spouse.is_none() && p.age(s.date) > 20)
        .map(|p| p.id.clone())
        .unwrap();
    person(&mut s, &npc).spouse = Some(other);
    bond(&mut s, &npc, &player).romance = Romance::None;
    assert_eq!(
        wants(&s, &npc, &player, Touch::KissCheek),
        Welcome::Refused(Refusal::Taken)
    );
}

#[test]
fn whoever_grieves_takes_comfort_from_somebody_they_trust() {
    use chronicles_mind::soul::Emotion;
    let (mut s, player, npc) = village(11);
    {
        let b = bond(&mut s, &npc, &player);
        b.affection = 0.22;
        b.familiarity = 0.3;
        b.reliable(4.0);
    }
    assert!(!taken(wants(&s, &npc, &player, Touch::Hug)));
    person(&mut s, &npc).affect.feel(Emotion::Grief, 0.8);
    assert!(taken(wants(&s, &npc, &player, Touch::Hug)));
    let grief = s.get(&npc).unwrap().affect.get(Emotion::Grief);
    let out = say(&mut s, &npc, &["Sini, aku peluk kamu."]);
    println!("{:?} {}", out[0].stance, out[0].reply);
    assert!(
        out[0]
            .touch
            .is_some_and(|t| t.accepted() && t.comfort > 0.5)
    );
    assert_eq!(out[0].stance, Stance::Moved);
    assert!(s.get(&npc).unwrap().affect.get(Emotion::Grief) < grief);
}

#[test]
fn no_means_no() {
    let (mut s, player, npc) = village(11);
    bond(&mut s, &npc, &player).affection = 0.1;
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let mut told = Vec::new();
    for line in [
        "Boleh aku cium kamu?",
        "Ayolah, cium aku.",
        "Sini kucium bibirmu!",
    ] {
        if conv.ended {
            break;
        }
        let before = affection(&s, &npc, &player);
        let out = conv.say(&mut s, line, |_, _, _| None);
        println!("{line} -> {:?} {}", out.stance, out.reply);
        assert!(out.touch.is_some_and(|t| !t.accepted()));
        told.push((before - affection(&s, &npc, &player), out.stance));
    }
    assert!(told[0].0 > 0.0);
    assert!(
        told[1].0 > told[0].0,
        "going on after a no costs more: {told:?}"
    );
    assert!(matches!(told[1].1, Stance::Angry | Stance::Afraid));
    assert!(conv.ended, "they do not stay for a third time");
    let memory = &s.get(&npc).unwrap().memory;
    assert!(
        memory.player.count(Deed::Insult) >= 1,
        "it is remembered as a wrong"
    );
    assert!(memory.said_by(&player).iter().all(|x| x.denied));
}

#[test]
fn a_hand_may_be_held_out_without_a_word() {
    let (mut s, player, npc) = village(11);
    marry(&mut s, &npc, &player);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    for touch in [Touch::Handshake, Touch::Hug, Touch::KissBrow, Touch::Carry] {
        let wish = Wish {
            touch,
            giver: Speaker::Player,
            open: false,
        };
        let before = affection(&s, &npc, &player);
        let ready = conv.prepare_touch(&s, wish);
        assert!(ready.moment.contains("says nothing"), "{}", ready.moment);
        let shown = ready.preview.touch;
        // The voice's own reading of it does not change what they did.
        let voice = Spoken {
            reading: Some(Reading::from_voice(&[], 0.0, 0.9, 0.0, 0.0, false, false)),
            reply: "[smile] Sini.".into(),
            gesture: String::new(),
            body: Vec::new(),
        };
        let out = conv.commit(&mut s, ready, Some(voice));
        assert_eq!(out.touch, shown);
        assert!(out.touch.is_some_and(|t| t.accepted()), "{touch:?} {out:?}");
        assert!(affection(&s, &npc, &player) >= before, "{touch:?}");
        assert!(!conv.lines[conv.lines.len() - 2].gesture.is_empty());
    }
}

#[test]
fn a_wife_kisses_her_husband_goodbye_and_a_stranger_does_not() {
    let mut seen = std::collections::BTreeMap::new();
    let mut parted = 0;
    for (mut s, player, npc) in (100..).filter_map(try_village).take(30) {
        for wed in [false, true] {
            if wed {
                marry(&mut s, &npc, &player);
            }
            let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
            conv.say(&mut s, "Aku ke sawah dulu.", |_, _, _| None);
            let out = conv.say(&mut s, "Sampai jumpa nanti.", |_, _, _| None);
            match out.touch {
                Some(t) => {
                    assert!(wed, "a stranger: {t:?}");
                    assert!(t.accepted() && t.by == Speaker::Npc);
                    *seen.entry(t.wish.touch).or_insert(0) += 1;
                    parted += 1;
                }
                None => assert!(out.ended),
            }
        }
    }
    println!("{seen:?}");
    assert!((12..=29).contains(&parted), "{parted} of 30");
    assert!(seen.len() >= 3, "not everybody the same way: {seen:?}");
}
