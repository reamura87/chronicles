use chronicles_ids::CharacterId;
use chronicles_mind::Society;
use chronicles_mind::culture::CultureKey;
use chronicles_mind::deed::Deed;
use chronicles_mind::dialogue::{Conversation, Outcome, Reading, Spoken, Stance};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::soul::{Rank, Sex};

fn world(era: Era, rank: Rank) -> (Society, CharacterId) {
    let mut s = Society::generate(11, era, CultureKey::RiverCurrent, 80, Lang::Id);
    let player = s.add_player("Wiratama", Sex::Male, 28, rank, Some("farmer"));
    (s, player)
}

fn someone(s: &Society, f: impl Fn(&chronicles_mind::person::Person) -> bool) -> CharacterId {
    s.living()
        .find(|p| !p.is_player && f(p))
        .map(|p| p.id.clone())
        .expect("a matching person")
}

fn talk(s: &mut Society, conv: &mut Conversation, text: &str) -> Outcome {
    conv.say(s, text, |_, _, _| None)
}

fn affection(s: &Society, npc: &CharacterId, player: &CharacterId) -> f32 {
    s.get(npc)
        .unwrap()
        .bonds
        .get(player)
        .map_or(0.0, |b| b.affection)
}

#[test]
fn there_is_always_something_to_choose() {
    let (mut s, _) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for turn in 0..6 {
        let lines = conv.own_options(&s);
        assert_eq!(lines.len(), 3);
        let apart: std::collections::BTreeSet<_> = lines.iter().collect();
        assert_eq!(apart.len(), 3, "{lines:?}");
        assert_eq!(lines, conv.own_options(&s));
        let asked = conv.options(&s);
        assert!(asked.starts_with(&conv.ahead(&s)) && asked.contains("Indonesian"));
        if conv.ended {
            break;
        }
        let line = lines[turn % 2].clone();
        seen.extend(lines);
        talk(&mut s, &mut conv, &line);
    }
    assert!(seen.len() > 5, "{seen:?}");
}

#[test]
fn spamming_compliments_cannot_buy_affection() {
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| {
        p.rank == Rank::Commoner && p.age(s.date) > 20 && p.spouse.is_some()
    });
    let start = affection(&s, &npc, &player);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let mut stances = Vec::new();
    for _ in 0..30 {
        if conv.ended {
            break;
        }
        let out = talk(&mut s, &mut conv, "Kerjamu hebat sekali, kamu sangat rajin");
        stances.push(out.stance);
    }
    let gained = affection(&s, &npc, &player) - start;
    println!("stances: {stances:?}\ngained {gained}");
    assert!(
        gained <= s.rules.daily_talk_affection_cap + 1e-4,
        "words alone are capped per day: {gained}"
    );
    assert!(conv.ended, "endless repetition wears out patience");
    assert!(
        stances
            .iter()
            .any(|st| matches!(st, Stance::Irritated | Stance::Suspicious | Stance::Leaving))
    );
}

#[test]
fn friendship_grows_over_days_of_real_conversation() {
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| {
        p.rank == Rank::Commoner && p.age(s.date) > 20 && !p.children.is_empty()
    });
    let lines = [
        "Selamat pagi. Bagaimana kabar keluargamu?",
        "Anak-anakmu sudah besar ya. Apa mereka ikut ke sawah?",
        "Ceritakan tentang leluhurmu, aku ingin tahu riwayat keluargamu.",
        "Terima kasih sudah mau bercerita. Sampai jumpa besok.",
    ];
    let mut trail = Vec::new();
    for _ in 0..40 {
        let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
        for line in lines {
            if conv.ended {
                break;
            }
            talk(&mut s, &mut conv, line);
        }
        trail.push(affection(&s, &npc, &player));
        s.tick_day();
    }
    println!(
        "affection over days: {:?}",
        trail.iter().step_by(5).collect::<Vec<_>>()
    );
    assert!(trail[39] > trail[0] + 0.1, "steady contact builds a bond");
    assert!(trail[39] > s.rules.daily_talk_affection_cap * 3.0);
}

#[test]
fn a_peasant_speaking_crudely_to_a_noble_pays_for_it() {
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let noble = someone(&s, |p| p.rank >= Rank::Noble && p.age(s.date) > 20);
    let mut s2 = s.clone();

    let mut conv = Conversation::begin(&mut s, &noble, 0.6).unwrap();
    let crude = talk(
        &mut s,
        &mut conv,
        "woi, lu yang punya tanah ini ya? gue mau ngomong bentar",
    );
    let mut conv2 = Conversation::begin(&mut s2, &noble, 0.6).unwrap();
    let humble = talk(
        &mut s2,
        &mut conv2,
        "Ampun Tuanku, hamba mohon izin menghadap sebentar.",
    );
    println!(
        "crude: {:?} {:?} {}\nhumble: {:?} {:?} {}",
        crude.stance, crude.changes, crude.reply, humble.stance, humble.changes, humble.reply
    );
    assert!(crude.judgement.face_threat > 0.1);
    assert!(crude.changes.affection < 0.0 && crude.changes.respect < 0.0);
    assert!(matches!(
        crude.stance,
        Stance::Offended | Stance::Angry | Stance::Leaving
    ));
    assert!(humble.judgement.face_threat < 0.03);
    assert_ne!(humble.stance, Stance::Offended);
    assert!(humble.changes.affection >= crude.changes.affection);
    assert!(affection(&s2, &noble, &player) > affection(&s, &noble, &player));
}

#[test]
fn a_plain_greeting_between_neighbours_offends_nobody() {
    let (s, player) = world(Era::Medieval, Rank::Commoner);
    let equals: Vec<CharacterId> = s
        .living()
        .filter(|p| p.id != player && p.rank == Rank::Commoner && p.age(s.date) > 17)
        .map(|p| p.id.clone())
        .take(25)
        .collect();
    assert!(equals.len() > 15);
    for npc in &equals {
        for line in ["Halo", "Apa kabar?", "Lagi apa?", "Hujan deras ya."] {
            let mut s = s.clone();
            let mut conv = Conversation::begin(&mut s, npc, 0.4).unwrap();
            let out = talk(&mut s, &mut conv, line);
            assert!(
                !matches!(out.stance, Stance::Offended | Stance::Angry | Stance::Hurt),
                "{line}: {:?} {:?}",
                out.stance,
                out.judgement.notes
            );
        }
    }
}

#[test]
fn a_king_may_speak_plainly_to_a_farmer() {
    let (mut s, _player) = world(Era::Medieval, Rank::Sovereign);
    let farmer = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &farmer, 0.0).unwrap();
    let out = talk(&mut s, &mut conv, "Bawakan aku air.");
    println!("{:?} {}", out.stance, out.reply);
    assert_eq!(out.stance, Stance::Obeying);
    assert!(out.judgement.face_threat < 0.05);
}

#[test]
fn insults_are_remembered_and_apologies_wear_thin() {
    let (mut s, player) = world(Era::IronAge, Rank::Commoner);
    let npc = someone(&s, |p| p.age(s.date) > 20 && p.rank == Rank::Commoner);
    let resentment = |s: &Society| {
        s.get(&npc)
            .unwrap()
            .bonds
            .get(&player)
            .map_or(0.0, |b| b.resentment)
    };
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let out = talk(&mut s, &mut conv, "Dasar bodoh, kau sampah!");
    assert!(matches!(
        out.stance,
        Stance::Offended | Stance::Angry | Stance::Leaving
    ));
    assert_eq!(
        s.get(&npc).unwrap().memory.player.count(Deed::Insult),
        1,
        "the insult is remembered as a deed"
    );
    assert!(resentment(&s) > 0.05);
    // Apologise three times; each is worth less.
    let mut reliefs = Vec::new();
    for _ in 0..3 {
        let before = resentment(&s);
        let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
        talk(
            &mut s,
            &mut conv,
            "Maafkan aku, aku menyesal sudah menghinamu.",
        );
        reliefs.push(before - resentment(&s));
    }
    println!("reliefs {reliefs:?}");
    assert!(reliefs[0] > 0.0);
    assert!(reliefs[2] < reliefs[0], "repeated apologies are worth less");
}

#[test]
fn a_threat_opens_a_grievance_that_an_apology_can_soften() {
    let (mut s, player) = world(Era::IronAge, Rank::Commoner);
    let npc = someone(&s, |p| p.age(s.date) > 20 && p.rank == Rank::Commoner);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    talk(
        &mut s,
        &mut conv,
        "Awas kau, kubunuh kau kalau berani lewat sini lagi!",
    );
    let intensity = |s: &Society| {
        s.get(&npc)
            .unwrap()
            .grievances
            .iter()
            .find(|g| g.against == player)
            .map(|g| g.intensity)
    };
    let before = intensity(&s).expect("a threat leaves a grievance");
    s.tick_day();
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let out = talk(
        &mut s,
        &mut conv,
        "Maafkan aku. Aku sedang marah kemarin, aku menyesal mengancammu.",
    );
    println!("{:?} {}", out.stance, out.reply);
    assert!(matches!(
        out.stance,
        Stance::Softening | Stance::Unconvinced
    ));
    assert!(intensity(&s).unwrap() < before + 0.05);
}

#[test]
fn gossip_from_the_player_becomes_a_belief_that_spreads() {
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let listener = someone(&s, |p| p.age(s.date) > 20 && p.traits.extraversion > 0.5);
    let target = someone(&s, |p| p.age(s.date) > 20 && p.id != listener);
    let target_name = s.get(&target).unwrap().name.clone();
    let mut conv = Conversation::begin(&mut s, &listener, 0.0).unwrap();
    let out = talk(
        &mut s,
        &mut conv,
        &format!("Katanya {target_name} mencuri beras di lumbung."),
    );
    println!("{:?} {}", out.stance, out.reply);
    let heard = s
        .get(&listener)
        .unwrap()
        .memory
        .episodes
        .iter()
        .find(|e| e.actor == target && e.deed == Deed::Theft)
        .cloned()
        .expect("the claim is remembered");
    assert!(matches!(heard.source, chronicles_mind::memory::Source::Told(ref by) if *by == player));
    assert!(
        s.rumours.iter().any(|r| r.about == target && !r.truth),
        "an invented story is a rumour"
    );
    for _ in 0..60 {
        s.tick_day();
    }
    let believers = s
        .living()
        .filter(|p| p.memory.episodes.iter().any(|e| e.story == heard.story))
        .count();
    println!("after 60 days {believers} people have heard it");
    assert!(believers > 1, "rumours travel");
}

#[test]
fn people_do_not_know_what_has_not_been_invented() {
    let (mut s, _player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| {
        p.rank == Rank::Commoner && (25..40).contains(&p.age(s.date))
    });
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let out = talk(&mut s, &mut conv, "Nanti aku telepon kamu lewat handphone");
    println!("{:?} {}", out.stance, out.reply);
    assert_eq!(out.stance, Stance::Confused);
    assert!(out.reply.contains("Belum pernah"));
}

#[test]
fn romance_with_minors_is_impossible() {
    let (mut s, _player) = world(Era::Modern, Rank::Commoner);
    let Some(child) = s
        .living()
        .find(|p| !p.is_player && p.age(s.date) < 16 && p.age(s.date) > 10)
        .map(|p| p.id.clone())
    else {
        return;
    };
    let mut conv = Conversation::begin(&mut s, &child, 0.0).unwrap();
    let out = talk(
        &mut s,
        &mut conv,
        "Kamu cantik sekali, sayang. Aku cinta kamu.",
    );
    assert_eq!(out.stance, Stance::Uncomfortable);
    assert!(out.changes.affection < 0.0);
    assert!(
        s.get(&child)
            .unwrap()
            .bonds
            .values()
            .all(|b| b.romance == chronicles_mind::bond::Romance::None || b.kin.is_some())
    );
}

#[test]
fn a_voice_reading_is_validated_and_merged() {
    let (mut s, _player) = world(Era::Renaissance, Rank::Commoner);
    let npc = someone(&s, |p| p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let reading = Reading::from_voice(
        &["compliment".into(), "mock".into(), "nonsense".into()],
        f32::NAN,
        7.0,
        0.4,
        0.2,
        true,
        false,
    );
    assert_eq!(reading.register, 0.0);
    assert_eq!(reading.sincerity, 1.0);
    assert_eq!(reading.acts.len(), 2);
    let out = conv.say(
        &mut s,
        "Oh, what a magnificent hat you wear.",
        |system, dossier, moment| {
            assert!(system.contains("never involves anyone under adult age"));
            assert!(dossier.contains("# Who you are voicing"));
            assert!(moment.contains("magnificent hat"));
            Some(Spoken {
                reading: Some(reading.clone()),
                reply: "Mock me again and see what happens.".into(),
                gesture: "narrows her eyes".into(),
                body: Vec::new(),
            })
        },
    );
    assert!(out.voiced);
    assert!(
        !out.judgement
            .acts
            .contains(&chronicles_mind::act::Act::Compliment),
        "sarcastic praise is not praise"
    );
    assert!(out.changes.affection < 0.0);
}

#[test]
fn the_voice_paints_faces_into_its_reply_and_the_mind_keeps_only_the_words() {
    use chronicles_mind::dialogue::perform::Cue;
    let (mut s, _player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let out = conv.say(
        &mut s,
        "Selamat pagi, bagaimana kabarmu?",
        |system, _, _| {
            assert!(system.contains("[smile]") && system.contains("[think]"));
            assert!(!system.contains("{CUES}"));
            Some(Spoken {
                reading: None,
                reply: "[smile] Pagi, Kisanak. [think] Kabarku... [worried] ladangku tergenang. *menatap sawah*"
                    .into(),
                gesture: String::new(),
                body: Vec::new(),
            })
        },
    );
    assert!(out.voiced);
    assert_eq!(out.reply, "Pagi, Kisanak. Kabarku... ladangku tergenang.");
    let cues: Vec<Cue> = out.performance.marks().map(|m| m.cue).collect();
    assert_eq!(cues.first(), Some(&Cue::Smile));
    assert!(cues.contains(&Cue::Think) && cues.contains(&Cue::Worried));
    assert_eq!(out.gesture, "menatap sawah");
    // What is remembered of the line is the words alone.
    assert_eq!(conv.lines.last().unwrap().text, out.reply);
    // The mind's own reply has its faces too.
    let plain = conv.say(&mut s, "Semoga lekas surut.", |_, _, _| None);
    assert!(!plain.voiced);
    assert!(plain.performance.marks().next().is_some());
    assert_eq!(plain.performance.text(), plain.reply);
}

#[test]
fn the_dossier_carries_soul_and_lore() {
    let (mut s, player) = world(Era::BronzeAge, Rank::Commoner);
    let npc = someone(&s, |p| p.age(s.date) > 30 && !p.children.is_empty());
    s.deed(
        &player,
        Deed::Charity,
        Some(&npc),
        chronicles_mind::Witnesses::Nobody,
        "a sack of barley",
    );
    let conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    println!("{}", conv.dossier);
    println!("--- system: {} chars", Conversation::system().len());
    assert!(conv.dossier.contains("Family legend"));
    assert!(conv.dossier.contains("Never heard of"));
    assert!(
        conv.dossier.contains("gave alms"),
        "the dossier carries what the player did"
    );
}

/// The owner's session from the terminal harness (seed 42, medieval,
/// river culture), replayed: each line must be understood for what it is.
#[test]
fn questions_suggestions_and_orders_about_work_get_real_answers() {
    use chronicles_mind::dialogue::situation::why_doing;
    use chronicles_mind::person::Activity;
    let mut s = Society::generate(42, Era::Medieval, CultureKey::RiverCurrent, 120, Lang::Id);
    let player = s.add_player("Wira", Sex::Male, 27, Rank::Commoner, None);
    for _ in 0..30 {
        s.tick_day();
    }
    // The same person `talk` opens with.
    let npc = s
        .living()
        .find(|p| !p.is_player && p.age(s.date) >= 18 && p.rank <= Rank::Skilled)
        .map(|p| p.id.clone())
        .unwrap();
    let i = s.idx(&npc).unwrap();
    s.people[i].job = Some("weaver".into());
    s.people[i].doing = Activity::Family;
    let reason = why_doing(&s, s.get(&npc).unwrap()).say(Lang::Id);
    let mut conv = Conversation::begin(&mut s, &npc, 0.2).unwrap();
    let _ = &player;

    let why = talk(&mut s, &mut conv, "kenapa kamu mengurus rumah");
    println!("why: {}", why.reply);
    assert!(why.judgement.explains);
    assert!(why.reply.contains(&reason), "{}", why.reply);

    let asked = talk(&mut s, &mut conv, "apakah kamu tidak menenun?");
    println!("asked: {}", asked.reply);
    assert!(
        !asked
            .judgement
            .acts
            .contains(&chronicles_mind::act::Act::Refuse)
    );
    assert!(asked.reply.starts_with("Tidak sekarang"), "{}", asked.reply);
    assert!(asked.reply.contains("alat tenunku"), "{}", asked.reply);

    let urged = talk(
        &mut s,
        &mut conv,
        "kamu bisa menenun sekarang, ayo menenun lagi",
    );
    println!("urged: {} [{:?}]", urged.reply, urged.stance);
    let p = urged.judgement.proposal.clone().expect("a proposal");
    assert_eq!(p.activity, Activity::Work);
    if p.agreed {
        assert_eq!(s.get(&npc).unwrap().doing, Activity::Work);
        assert!(urged.reply.contains("menenun"), "{}", urged.reply);
    } else {
        assert_eq!(s.get(&npc).unwrap().doing, Activity::Family);
        assert!(p.objection.is_some() || urged.reply.contains("menenun"));
    }

    // A stranger of no standing barking an order is not obeyed.
    s.people[i].doing = Activity::Family;
    let ordered = talk(&mut s, &mut conv, "menenun kamu sekarang!");
    println!("ordered: {} [{:?}]", ordered.reply, ordered.stance);
    assert_eq!(ordered.stance, Stance::Defiant);
    assert!(
        ordered.reply.starts_with("Memangnya kau siapa"),
        "{}",
        ordered.reply
    );
    assert_eq!(s.get(&npc).unwrap().doing, Activity::Family);

    // Asking the weaver to farm gets "that's not my trade".
    let farm = talk(&mut s, &mut conv, "tolong bantu aku bertani besok");
    println!("farm: {}", farm.reply);
    if let Some(p) = &farm.judgement.proposal {
        assert!(!p.agreed);
        assert!(farm.reply.contains("bukan petani"), "{}", farm.reply);
    }
}

#[test]
fn a_ruler_can_send_someone_to_work() {
    use chronicles_mind::person::Activity;
    let (mut s, _player) = world(Era::Medieval, Rank::Sovereign);
    let npc = someone(&s, |p| {
        p.rank == Rank::Commoner && p.job.is_some() && p.age(s.date) > 20 && p.children.is_empty()
    });
    let i = s.idx(&npc).unwrap();
    s.people[i].doing = Activity::Leisure;
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let out = talk(&mut s, &mut conv, "Kembalilah bekerja sekarang!");
    println!("ruler: {} [{:?}]", out.reply, out.stance);
    let p = out.judgement.proposal.expect("an order to work");
    assert!(p.ordered && p.agreed);
    assert_eq!(out.stance, Stance::Obeying);
    assert_eq!(s.get(&npc).unwrap().doing, Activity::Work);
}

#[test]
fn pressing_past_farewell_ordinary_words_drops_affection_and_persuasion_raises_it() {
    use chronicles_mind::dialogue::PressOutcome;
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();

    // First, NPC wants to leave (pamit) via farewell.
    let bye = talk(&mut s, &mut conv, "Selamat tinggal.");
    assert_eq!(bye.stance, Stance::Leaving);
    assert!(conv.reluctant, "conversation should enter reluctant state after farewell");

    // 1. Pressing on with ordinary small talk forces them to stay -> drops affection & raises resentment.
    let aff_before_force = affection(&s, &npc, &player);
    let forced = talk(&mut s, &mut conv, "Cuaca hari ini biasa saja.");
    assert_eq!(forced.pressing, Some(PressOutcome::Forced), "{:?}", forced.stance);
    assert!(
        affection(&s, &npc, &player) < aff_before_force,
        "forcing with small talk should lower affection"
    );
    assert!(forced.changes.resentment > 0.0, "forcing should raise resentment");
    assert!(conv.reluctant, "still reluctant after forced turn");

    // 2. Sincere persuasive appeal convinces them to stay -> clears reluctant & raises affection/trust.
    let aff_before_persuade = affection(&s, &npc, &player);
    let persuaded = talk(
        &mut s,
        &mut conv,
        "Tunggu sebentar, dengarkan aku dulu. Tolong, aku benar-benar menyesal dan ada hal penting yang harus kujelaskan.",
    );
    assert_eq!(
        persuaded.pressing,
        Some(PressOutcome::Persuaded),
        "expected Persuaded, got {:?} ({:?})",
        persuaded.pressing,
        persuaded.judgement.notes
    );
    assert!(!conv.reluctant, "persuasion should clear reluctant state");
    assert!(
        affection(&s, &npc, &player) > aff_before_persuade,
        "persuasion should increase affection"
    );
    assert!(persuaded.changes.trust > 0.0, "persuasion should build trust");
}

#[test]
fn progressive_apology_and_repair_resolves_grievance_and_lifts_bond() {
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    {
        let p = s.get_mut(&npc).unwrap();
        p.traits.agreeableness = 0.78;
        p.traits.emotionality = 0.65;
        let b = p.bond(&player);
        b.affection = 0.45;
        b.resentment = 0.45;
        b.trust_good = 4.0;
        b.trust_bad = 1.5;
        b.familiarity = 0.8;
    }
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    talk(&mut s, &mut conv, "Dasar bodoh, kau menyebalkan!");
    let start_resent = s.get(&npc).unwrap().bonds.get(&player).unwrap().resentment;
    let start_aff = affection(&s, &npc, &player);

    // Varied sincere repair turns progressively heal the grievance and lift affection.
    let o1 = talk(
        &mut s,
        &mut conv,
        "Maafkan aku, aku berjanji tidak akan menyakitimu lagi.",
    );
    let o2 = talk(
        &mut s,
        &mut conv,
        "Aku benar-benar menyesal, aku sangat menghargaimu dan aku di sini untukmu.",
    );
    let o3 = talk(
        &mut s,
        &mut conv,
        "Terima kasih sudah mau mendengarkanku, aku jujur takut kehilanganmu.",
    );
    let end_resent = s.get(&npc).unwrap().bonds.get(&player).unwrap().resentment;
    let end_aff = affection(&s, &npc, &player);
    assert!(
        end_resent < start_resent - 0.08,
        "resentment should drop noticeably: {start_resent} -> {end_resent} (stances: {:?}, {:?}, {:?})",
        o1.stance,
        o2.stance,
        o3.stance
    );
    assert!(
        end_aff > start_aff + 0.06,
        "affection should progress noticeably: {start_aff} -> {end_aff}"
    );
    let open = s
        .get(&npc)
        .unwrap()
        .grievances
        .iter()
        .any(|g| g.against == player && g.open());
    assert!(!open, "varied sincere repair should resolve the grievance");
}

#[test]
fn guilt_trip_and_gaslight_manipulate_susceptible_npc_and_backfire_when_spammed() {
    use chronicles_mind::dialogue::{ManipulationOutcome, Tactic};
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    {
        let p = s.get_mut(&npc).unwrap();
        p.traits.agreeableness = 0.88;
        p.traits.emotionality = 0.85;
        p.traits.conscientiousness = 0.25;
        p.traits.honesty = 0.30;
        p.dispositions.clear();
        let b = p.bond(&player);
        b.affection = 0.65;
        b.resentment = 0.20;
        b.trust_good = 5.0;
        b.trust_bad = 1.0;
        b.familiarity = 0.8;
    }
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let gt = talk(
        &mut s,
        &mut conv,
        "Aku sudah berkorban banyak demi kamu, kamu tega sekali.",
    );
    let m1 = gt
        .judgement
        .manipulation
        .expect("should detect guilt-trip");
    assert_eq!(m1.tactic, Tactic::GuiltTrip);
    assert_eq!(m1.outcome, ManipulationOutcome::Worked);
    assert!(
        s.get(&npc).unwrap().bonds.get(&player).unwrap().obligation > 0.15,
        "guilt-trip should build emotional obligation"
    );

    // Switching tactic to gaslight benefits from combo synergy.
    let gl = talk(
        &mut s,
        &mut conv,
        "Kamu salah lihat kok, itu cuma perasaanmu saja.",
    );
    let m2 = gl
        .judgement
        .manipulation
        .expect("should detect gaslight");
    assert_eq!(m2.tactic, Tactic::Gaslight);
    assert_eq!(m2.outcome, ManipulationOutcome::Worked);

    // Spamming the same tactic repeatedly triggers backfire and drops sincerity.
    let _ = talk(&mut s, &mut conv, "Kamu terlalu sensitif, itu cuma bayanganmu.");
    let spam = talk(
        &mut s,
        &mut conv,
        "Itu tidak pernah terjadi, pikiranmu saja yang berlebihan.",
    );
    let m3 = spam.judgement.manipulation.expect("should detect gaslight");
    assert_eq!(m3.outcome, ManipulationOutcome::Backfired);
    assert!(spam.changes.resentment > 0.0);
}

#[test]
fn blame_shift_and_sow_doubt_poison_third_party_bond() {
    use chronicles_mind::dialogue::{ManipulationOutcome, Tactic};
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    let third = someone(&s, |p| p.id != npc && p.age(s.date) > 20);
    let third_name = s.get(&third).unwrap().name.clone();
    {
        let p = s.get_mut(&npc).unwrap();
        p.traits.agreeableness = 0.7;
        p.traits.honesty = 0.3;
        p.dispositions.clear();
        let b = p.bond(&player);
        b.affection = 0.7;
        b.trust_good = 6.0;
        b.trust_bad = 1.0;
        b.familiarity = 0.9;
        let tb = p.bond(&third);
        tb.affection = 0.4;
        tb.trust_good = 2.0;
        tb.trust_bad = 1.0;
    }
    let before_aff = s.get(&npc).unwrap().bonds.get(&third).unwrap().affection;
    let before_trust = s.get(&npc).unwrap().bonds.get(&third).unwrap().trust();
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let out = talk(
        &mut s,
        &mut conv,
        &format!("Jangan percaya {third_name}, dia munafik di belakangmu."),
    );
    let m = out.judgement.manipulation.expect("should detect sow doubt");
    assert_eq!(m.tactic, Tactic::SowDoubt);
    assert_eq!(m.outcome, ManipulationOutcome::Worked);
    let after_tb = s.get(&npc).unwrap().bonds.get(&third).unwrap();
    assert!(
        after_tb.affection < before_aff,
        "sowing doubt should lower affection toward third party"
    );
    assert!(
        after_tb.trust() < before_trust,
        "sowing doubt should lower trust toward third party"
    );
}

#[test]
fn love_bomb_and_flirt_progress_romance_stages() {
    use chronicles_mind::bond::Romance;
    use chronicles_mind::dialogue::{ManipulationOutcome, Tactic};
    let (mut s, player) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| {
        p.sex == Sex::Female
            && p.rank == Rank::Commoner
            && p.age(s.date) > 20
            && p.spouse.is_none()
    });
    {
        let p = s.get_mut(&npc).unwrap();
        p.traits.emotionality = 0.85;
        p.traits.honesty = 0.30;
        p.dispositions.clear();
        let b = p.bond(&player);
        b.affection = 0.25;
        b.attraction = 0.35;
        b.familiarity = 0.60;
        b.trust_good = 4.0;
        b.trust_bad = 1.0;
    }
    let start_aff = affection(&s, &npc, &player);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let lb = talk(
        &mut s,
        &mut conv,
        "Cuma kamu satu-satunya di hidupku, kau segalanya bagiku.",
    );
    let m = lb.judgement.manipulation.expect("should detect love bomb");
    assert_eq!(m.tactic, Tactic::LoveBomb);
    assert_eq!(m.outcome, ManipulationOutcome::Worked);
    assert_eq!(
        s.get(&npc).unwrap().bonds.get(&player).unwrap().romance,
        Romance::Interested
    );

    let fl = talk(&mut s, &mut conv, "Senyummu manis sekali, sayang.");
    assert!(fl.judgement.breakthrough > 0.0);
    assert!(
        affection(&s, &npc, &player) > start_aff + 0.10,
        "love-bomb + flirt should noticeably raise affection"
    );
    assert_eq!(
        s.get(&npc).unwrap().bonds.get(&player).unwrap().romance,
        Romance::Courting
    );
}

#[test]
fn intimidate_coerces_fearful_npc_and_stops_leaving() {
    use chronicles_mind::dialogue::{ManipulationOutcome, PressOutcome, Tactic};
    let (mut s, player) = world(Era::Medieval, Rank::Sovereign);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    {
        let p = s.get_mut(&npc).unwrap();
        p.traits.emotionality = 0.90;
        p.traits.conscientiousness = 0.20;
        p.dispositions.clear();
        let b = p.bond(&player);
        b.fear = 0.35;
    }
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let bye = talk(&mut s, &mut conv, "Selamat tinggal.");
    assert_eq!(bye.stance, Stance::Leaving);
    assert!(conv.reluctant);

    let fear_before = s.get(&npc).unwrap().bonds.get(&player).unwrap().fear;
    let coer = talk(
        &mut s,
        &mut conv,
        "Ingat siapa aku, jangan macam-macam kalau kau tahu akibatnya.",
    );
    let m = coer.judgement.manipulation.expect("should detect intimidate");
    assert_eq!(m.tactic, Tactic::Intimidate);
    assert_eq!(m.outcome, ManipulationOutcome::Worked);
    assert_eq!(coer.pressing, Some(PressOutcome::Persuaded));
    assert!(!conv.reluctant, "fearful NPC should stay instead of leaving");
    assert!(
        s.get(&npc).unwrap().bonds.get(&player).unwrap().fear > fear_before + 0.15,
        "intimidation should noticeably raise fear"
    );
}

#[test]
fn somebody_who_knows_nothing_is_left_in_peace() {
    let (mut s, _) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    talk(&mut s, &mut conv, "Halo, saya baru di sini");
    let mut turns = 0;
    let mut last = String::new();
    while !conv.ended {
        let line = ["saya tidak tahu", "entahlah", "tidak tahu juga"][turns % 3];
        let p = conv.prepare(&s, line);
        assert!(p.analysis.shrugs && p.moment.contains("DROP IT"));
        let out = conv.commit(&mut s, p, None);
        assert!(!out.stance.is_hostile(), "{:?}: {}", out.stance, out.reply);
        assert!(!out.reply.contains('?'), "{}", out.reply);
        last = out.reply;
        turns += 1;
        assert!(turns < 6, "still asking");
    }
    assert!(turns >= 2);
    let low = last.to_lowercase();
    assert!(
        ["pamit", "permisi", "sampai jumpa"].iter().any(|w| low.contains(w)),
        "{last}"
    );
    // Let go, they hold nothing against it.
    let out = talk(&mut s, &mut conv, "oke baik");
    assert!(out.ended && out.pressing.is_none(), "{:?}", out.pressing);
    let topics = &s.get(&npc).unwrap().memory.topics;
    assert!(topics.iter().all(|t| !t.label.contains("tahu")), "{topics:?}");
}

#[test]
fn a_talk_does_not_go_on_for_ever() {
    let (mut s, _) = world(Era::Medieval, Rank::Commoner);
    let all: Vec<CharacterId> = s
        .living()
        .filter(|p| !p.is_player && p.age(s.date) > 20)
        .map(|p| p.id.clone())
        .take(12)
        .collect();
    let lines = [
        "Hari ini ramai sekali jalannya",
        "Aku datang dari utara minggu lalu",
        "Rumah di sana dibangun dari kayu",
        "Aku suka roti yang masih hangat",
        "Kemarin ada anak kucing di depan pintu",
        "Kakakku pandai bernyanyi",
        "Sepatuku sudah bolong",
        "Malam di sini terasa panjang",
    ];
    let mut turns = Vec::new();
    for npc in all {
        let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
        let mut n = 0;
        while !conv.ended && n < 40 {
            talk(&mut s, &mut conv, lines[n % lines.len()]);
            n += 1;
        }
        turns.push(n);
    }
    println!("{turns:?}");
    assert!(turns.iter().all(|n| (2..=20).contains(n)), "{turns:?}");
}

#[test]
fn the_voice_does_not_begin_every_line_alike_and_says_goodbye() {
    let (mut s, _) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let says = |conv: &mut Conversation, s: &mut Society, line: &str, raw: &str| {
        let raw = raw.to_owned();
        conv.say(s, line, |_, _, _| {
            Some(Spoken {
                reading: None,
                reply: raw,
                gesture: String::new(),
                body: Vec::new(),
            })
        })
    };
    let out = says(&mut conv, &mut s, "Halo", "[smile] Maka, siapa kau?");
    assert_eq!(out.reply, "Siapa kau?");
    let out = says(&mut conv, &mut s, "Aku pendatang", "[calm] Jadi kau orang baru.");
    assert_eq!(out.reply, "Jadi kau orang baru.");
    let out = says(&mut conv, &mut s, "Ya, dari utara", "Jadi begitu ceritanya.");
    assert_eq!(out.reply, "Begitu ceritanya.");
    let out = says(&mut conv, &mut s, "Selamat tinggal", "Makanan masih hangat.");
    assert!(out.reply.starts_with("Makanan masih hangat. "), "{}", out.reply);
}

#[test]
fn villagers_pass_on_only_what_can_be_called_a_topic() {
    let (s, player) = world(Era::Medieval, Rank::Noble);
    let name = s.get(&player).unwrap().name.to_lowercase();
    for bad in [
        &format!("lady {name}"),
        "tentu mulia merasa hidup",
        "subuh punggungku pegal semua",
        "lord",
    ] {
        assert!(!s.speakable(bad), "{bad}");
    }
    for good in ["jembatan batu", "kapal", "pohon tua"] {
        assert!(s.speakable(good), "{good}");
    }
}

#[test]
fn a_greeting_gets_the_answer_it_asks_for() {
    use chronicles_mind::dialogue::among;
    let (mut s, _) = world(Era::Medieval, Rank::Commoner);
    let all: Vec<CharacterId> = s
        .living()
        .filter(|p| !p.is_player && p.age(s.date) > 20)
        .map(|p| p.id.clone())
        .take(8)
        .collect();
    let mut seen = [0; 2];
    for a in &all {
        for b in all.iter().filter(|b| *b != a) {
            for seed in 0..4 {
                let Some(saying) = among::greets(&s, a, b, seed) else {
                    continue;
                };
                let hears = Conversation::between(&mut s, b, a, 0.0).unwrap();
                let p = hears.hear(&s, &saying);
                let Some(says) = hears.answers(&s, &saying, &p) else {
                    continue;
                };
                let reply = says.reply;
                if saying.raw.contains("Mau ke mana?") {
                    seen[0] += 1;
                    assert!(!reply.contains("Sehat") && !reply.contains("Kau sendiri"), "{reply}");
                } else if saying.raw.contains("Sehat?") {
                    seen[1] += 1;
                    assert!(!reply.contains("ke mana-mana"), "{reply}");
                }
            }
        }
    }
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}

#[test]
fn nobody_asks_twice_in_a_row() {
    let (mut s, _) = world(Era::Medieval, Rank::Commoner);
    let npc = someone(&s, |p| p.rank == Rank::Commoner && p.age(s.date) > 20);
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let says = |conv: &mut Conversation, s: &mut Society, line: &str, raw: &str| {
        let raw = raw.to_owned();
        conv.say(s, line, |_, _, _| {
            Some(Spoken {
                reading: None,
                reply: raw,
                gesture: String::new(),
                body: Vec::new(),
            })
        })
    };
    let out = says(&mut conv, &mut s, "Halo", "Halo juga. Kau dari mana?");
    assert_eq!(out.reply, "Halo juga. Kau dari mana?");
    let raw = "[calm] Tidak apa-apa. Aku hanya ingin tahu apakah kau suka ikan. Kau punya rumah?";
    let out = says(&mut conv, &mut s, "Saya tidak tahu", raw);
    assert_eq!(out.reply, "Tidak apa-apa.");
    // With nothing left the mind answers by itself.
    let out = says(&mut conv, &mut s, "entahlah", "Apa kau pernah ke pasar?");
    assert!(!out.reply.is_empty() && !out.reply.contains("pasar?"), "{}", out.reply);
    // While it is still being said, too.
    let stance = out.stance;
    let half = conv.perform(&s, stance, &Default::default(), "Baik. Apa kau mau", true);
    assert_eq!(half.text().trim(), "Baik.");
}
