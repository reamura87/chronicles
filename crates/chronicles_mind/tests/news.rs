//! Terrible news: who believes it, what it does to them, and what a lie about
//! somebody they love costs.
use chronicles_ids::CharacterId;
use chronicles_mind::Society;
use chronicles_mind::body::{Cause, Site};
use chronicles_mind::culture::CultureKey;
use chronicles_mind::deed::Deed;
use chronicles_mind::dialogue::news::{Place, Take, Tidings, What};
use chronicles_mind::dialogue::passage::Passage;
use chronicles_mind::dialogue::perform::Cue;
use chronicles_mind::dialogue::touch::Touch;
use chronicles_mind::dialogue::{Conversation, Outcome, Stance};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::person::Person;
use chronicles_mind::society::Witnesses;
use chronicles_mind::soul::{Emotion, Rank, Sex};

fn world() -> (Society, CharacterId) {
    let mut s = Society::generate(11, Era::Medieval, CultureKey::RiverCurrent, 80, Lang::Id);
    let player = s.add_player("Wiratama", Sex::Male, 28, Rank::Commoner, Some("farmer"));
    (s, player)
}

fn someone(s: &Society, f: impl Fn(&Person) -> bool) -> CharacterId {
    s.living()
        .find(|p| !p.is_player && p.rank == Rank::Commoner && p.age(s.date) >= 20 && f(p))
        .map(|p| p.id.clone())
        .expect("a matching person")
}

fn alive(s: &Society, id: &CharacterId) -> bool {
    s.get(id).is_some_and(Person::alive)
}

/// Somebody with one living child, and that child.
fn parent(s: &Society) -> (CharacterId, CharacterId) {
    let who = someone(s, |p| {
        p.children.iter().filter(|c| alive(s, c)).count() == 1 && p.children.len() == 1
    });
    let child = s.get(&who).unwrap().children[0].clone();
    (who, child)
}

fn say(s: &mut Society, c: &mut Conversation, text: &str) -> Outcome {
    let out = c.say(s, text, |_, _, _| None);
    println!("> {text}\n  [{:?}] {}", out.stance, out.reply);
    out
}

/// What would pass over their face at this.
fn faces(s: &Society, c: &Conversation, text: &str) -> Vec<Cue> {
    let way = c.prepare(s, text).passage.feelings;
    way.iter().map(|f| f.cue).collect()
}

fn take(out: &Outcome) -> Take {
    let news = out.judgement.news.as_ref();
    news.expect("terrible news is heard as such").take
}

fn regard(s: &Society, who: &CharacterId, player: &CharacterId) -> (f32, f32, f32) {
    let b = s.get(who).unwrap().bonds.get(player).cloned();
    let b = b.unwrap_or_default();
    (b.affection, b.trust(), b.resentment)
}

#[test]
fn a_child_in_danger_strikes_them_and_they_go() {
    let (mut s, player) = world();
    let (who, child) = parent(&s);
    // The child did go under, and was pulled out hurt.
    s.hurt(
        &child,
        Site::Head,
        0.4,
        Cause::Fall,
        None,
        Witnesses::Nobody,
    );
    let fear = s.get(&who).unwrap().affect.get(Emotion::Fear);
    let before = regard(&s, &who, &player);
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    let line = "Anakmu tenggelam di sungai!";
    let way = faces(&s, &c, line);
    assert_eq!(way[0], Cue::Surprised, "{way:?}");
    assert!(way.contains(&Cue::Afraid), "{way:?}");
    let out = say(&mut s, &mut c, line);
    assert_eq!(take(&out), Take::Struck);
    assert_eq!(out.stance, Stance::Shaken);
    assert!(!out.ended, "the first line is still for the shock");
    assert!(s.get(&who).unwrap().affect.get(Emotion::Fear) > fear + 0.3);

    // Whatever comes next, they cannot stay to hear it.
    let out = say(&mut s, &mut c, "Di dekat jembatan, cepat!");
    assert_eq!(take(&out), Take::Going);
    assert!(out.ended);

    assert_eq!(s.look_into(&who), Some(true));
    let after = regard(&s, &who, &player);
    assert!(
        after.1 > before.1,
        "whoever told the truth is trusted: {after:?}"
    );
    assert!(after.0 >= before.0 && after.2 <= before.2 + 1e-4);
    assert_eq!(s.look_into(&who), None, "they look once");
}

#[test]
fn they_go_where_they_are_told_and_ask_only_when_they_are_not() {
    let (mut s, _) = world();
    let (who, _) = parent(&s);
    let place = |s: &Society| {
        let told = &s.get(&who).unwrap().memory.tidings;
        assert_eq!(told.len(), 1, "it is one thing to look into");
        told[0].place
    };
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    let out = say(&mut s, &mut c, "Anakmu terluka parah!");
    assert_eq!((take(&out), place(&s)), (Take::Struck, None));
    let out = say(&mut s, &mut c, "Di pasar!");
    assert_eq!((take(&out), place(&s)), (Take::Going, Some(Place::Market)));

    for line in ["Anakmu tenggelam di sungai!", "Anakmu jatuh ke sumur!"] {
        for seed in 11..15 {
            let mut s =
                Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 80, Lang::Id);
            s.add_player("Wiratama", Sex::Male, 28, Rank::Commoner, None);
            let (who, _) = parent(&s);
            let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
            let out = say(&mut s, &mut c, line);
            let p = s.get(&who).unwrap();
            assert!(p.memory.tidings.iter().all(|t| t.place.is_some()));
            assert!(!out.reply.contains("Di mana"), "{line}: {}", out.reply);
        }
    }
}

#[test]
fn a_lie_about_a_child_comes_back() {
    let (mut s, player) = world();
    let (who, _) = parent(&s);
    s.get_mut(&who).unwrap().bond(&player).affection = 0.4;
    let before = regard(&s, &who, &player);
    let line = "Anakmu tenggelam di sungai!";
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    say(&mut s, &mut c, line);
    assert!(say(&mut s, &mut c, "Ayo cepat!").ended);

    // The next morning they have been there, and there was nothing.
    s.tick_day();
    let after = regard(&s, &who, &player);
    assert!(after.0 < before.0 - 0.1, "{before:?} {after:?}");
    assert!(after.1 < before.1 - 0.15, "{before:?} {after:?}");
    assert!(after.2 > before.2 + 0.2, "{before:?} {after:?}");
    let p = s.get(&who).unwrap();
    assert_eq!(p.memory.player.count(Deed::Lie), 1);
    let said = p.memory.said.get(&player).unwrap();
    let words = said.iter().find(|x| x.words == line).unwrap();
    assert!(words.felt < -0.5, "the words are what they were: {words:?}");

    let sore = |st: Stance| matches!(st, Stance::Hurt | Stance::Angry);
    {
        // They may well come up to the player to ask.
        let mut s = s.clone();
        let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
        assert!(sore(c.opens(&s)) && c.opening(&s).contains(line));
        let out = c.open(&mut s, None);
        println!("  [{:?}] {}", out.stance, out.reply);
        assert!(out.reply.contains(line) && sore(out.stance));
        let out = say(&mut s, &mut c, "Maaf.");
        assert!(out.judgement.asks.is_none(), "asked once");
    }
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    let out = say(&mut s, &mut c, "Selamat pagi.");
    assert!(out.reply.contains(line), "{}", out.reply);
    assert!(sore(out.stance), "{:?}", out.stance);

    // A second time they do not run.
    let out = say(&mut s, &mut c, "Anakmu hilang di hutan!");
    assert_eq!(take(&out), Take::Unbelieved);
    assert!(!out.ended);
}

#[test]
fn whoever_takes_it_back_has_fooled_them() {
    let (mut s, player) = world();
    let (who, _) = parent(&s);
    let before = regard(&s, &who, &player);
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    say(&mut s, &mut c, "Anakmu meninggal!");
    let line = "Haha, aku cuma bercanda kok";
    let way = faces(&s, &c, line);
    let has = |cue| way.contains(&cue);
    assert!(has(Cue::Relieved) && has(Cue::Angry), "{way:?}");
    let out = say(&mut s, &mut c, line);
    assert_eq!(take(&out), Take::Fooled);
    assert!(matches!(out.stance, Stance::Hurt | Stance::Angry));
    let after = regard(&s, &who, &player);
    assert!(after.0 < before.0 && after.1 < before.1 && after.2 > before.2);
    let p = s.get(&who).unwrap();
    assert_eq!(p.memory.player.count(Deed::Lie), 1);
    assert!(
        p.memory.tidings.is_empty(),
        "there is nothing left to look into"
    );
}

#[test]
fn what_they_know_decides_how_they_take_it() {
    let (mut s, player) = world();
    let hear = |s: &mut Society, who: &CharacterId, line: &str| -> Tidings {
        let mut c = Conversation::begin(s, who, 0.0).unwrap();
        say(s, &mut c, line).judgement.news.expect("news")
    };

    // Nobody of the kind.
    let alone = someone(&s, |p| p.children.is_empty() && p.spouse.is_none());
    assert_eq!(hear(&mut s, &alone, "Anakmu hilang!").take, Take::Nobody);

    // A child that has been ill for days is no news.
    let (who, child) = parent(&s);
    s.hurt(
        &child,
        Site::LeftLeg,
        0.7,
        Cause::Fall,
        None,
        Witnesses::Nobody,
    );
    assert_eq!(hear(&mut s, &who, "Anakmu terluka!").take, Take::Struck);
    s.day += 1;
    assert_eq!(hear(&mut s, &who, "Anakmu terluka!").take, Take::Aware);

    // Neither is one they have buried.
    s.die(&child, None);
    let t = hear(&mut s, &who, "Anakmu meninggal...");
    assert_eq!((t.take, t.days), (Take::Mourning, Some(0)));

    // They do not run for somebody they have reason not to trust.
    let wed = someone(&s, |p| p.spouse.as_ref().is_some_and(|x| alive(&s, x)));
    let b = s.get_mut(&wed).unwrap().bond(&player);
    b.betrayed(3.0, &chronicles_mind::rules::SoulRules::default());
    let line = if s.get(&wed).unwrap().sex == Sex::Male {
        "Istrimu diserang bandit!"
    } else {
        "Suamimu diserang bandit!"
    };
    assert_eq!(hear(&mut s, &wed, line).take, Take::Unbelieved);

    // Somebody they hardly know is somebody to help all the same.
    let far = s
        .living()
        .find(|q| {
            !q.is_player
                && q.id != alone
                && !s.get(&alone).unwrap().bonds.contains_key(&q.id)
                && s.living().filter(|x| x.name == q.name).count() == 1
        })
        .map(|q| q.name.clone())
        .unwrap();
    let t = hear(&mut s, &alone, &format!("{far} tenggelam di sungai!"));
    assert_eq!(t.take, Take::Alarmed);
}

#[test]
fn whoever_grieves_or_despairs_is_not_left_alone() {
    let (mut s, player) = world();
    let friend = someone(&s, |p| p.traits.agreeableness > 0.5);
    {
        let p = s.get_mut(&friend).unwrap();
        p.traits.emotionality = 0.9;
        p.traits.agreeableness = 0.9;
        let b = p.bond(&player);
        b.affection = 0.8;
        b.familiarity = 0.9;
    }
    let mut c = Conversation::begin(&mut s, &friend, 0.0).unwrap();
    let out = say(&mut s, &mut c, "Ibuku meninggal semalam.");
    assert_eq!((take(&out), out.stance), (Take::Caring, Stance::Caring));
    assert!(out.touch.is_none_or(|t| t.wish.touch == Touch::Hug));
    assert!(out.changes.affection >= 0.0);

    // Even whoever cannot stand the player does not want them dead.
    let enemy = someone(&s, |p| p.id != friend && p.traits.agreeableness < 0.6);
    let b = s.get_mut(&enemy).unwrap().bond(&player);
    b.resentment = 0.95;
    b.affection = -0.7;
    let mut c = Conversation::begin(&mut s, &enemy, 0.0).unwrap();
    let out = say(&mut s, &mut c, "Rumahku kebakaran");
    assert_eq!(take(&out), Take::Unmoved);
    for line in ["Aku mau mati saja", "Aku ingin bunuh diri"] {
        let mut c = Conversation::begin(&mut s, &enemy, 0.0).unwrap();
        let out = say(&mut s, &mut c, line);
        assert_eq!((take(&out), out.stance), (Take::Caring, Stance::Caring));
        assert!(!out.ended, "nobody walks away from that");
        assert!(out.changes.affection >= 0.0 && out.changes.resentment <= 0.0);
    }
}

#[test]
fn they_stay_with_the_players_trouble_for_as_long_as_it_takes() {
    let (mut s, _) = world();
    let who = someone(&s, |p| p.traits.agreeableness > 0.5 && p.spouse.is_some());
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    let mut said = Vec::new();
    for (k, line) in [
        "Ibuku meninggal minggu lalu.",
        "Aku tidak tahu harus bagaimana lagi",
        // No word to the listener, whatever the verb may look like.
        "Aku rindu dia",
        "Kau pernah kehilangan orang tua?",
        "Terima kasih",
    ]
    .into_iter()
    .enumerate()
    {
        let out = say(&mut s, &mut c, line);
        let news = out.judgement.news.expect(line);
        assert_eq!((news.take, news.again), (Take::Caring, k as u32), "{line}");
        assert_eq!(news.news.what, What::Died, "it is still about her: {line}");
        assert_eq!(out.stance, Stance::Caring, "{line}");
        assert!(!said.contains(&out.reply), "{}", out.reply);
        said.push(out.reply);
    }
    // Something else is something else.
    let out = say(&mut s, &mut c, "Selamat pagi, bagaimana kabarmu?");
    assert!(out.judgement.news.is_none());

    // Whoever is told a thing they have no part in listens, at the least.
    for (line, take) in [
        ("Aku kesepian", Take::Caring),
        ("Aku takut", Take::Caring),
        ("Aku sakit", Take::Caring),
    ] {
        let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
        assert_eq!(self::take(&say(&mut s, &mut c, line)), take, "{line}");
    }
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    let out = say(&mut s, &mut c, "Tadi aku melihat elang di atas sawah");
    assert!(!out.reply.contains("Lumayan") && !out.reply.contains("Seperti biasa"));
}

#[test]
fn whoever_insists_is_believed_once_and_a_stranger_in_need_is_not_left() {
    let (mut s, player) = world();
    let (who, _) = parent(&s);
    let b = s.get_mut(&who).unwrap().bond(&player);
    b.betrayed(3.0, &chronicles_mind::rules::SoulRules::default());
    let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    let out = say(&mut s, &mut c, "Anakmu tenggelam di sungai!");
    assert_eq!(take(&out), Take::Unbelieved);
    let urgent = |s: &Society| {
        let p = s.get(&who).unwrap();
        p.memory.tidings.iter().any(|t| t.urgent())
    };
    assert!(!urgent(&s));
    let out = say(&mut s, &mut c, "Aku tidak bohong! Dia di dekat jembatan!");
    assert_eq!((take(&out), out.ended), (Take::Persuaded, true));
    assert!(urgent(&s), "they go and see all the same");

    let alone = someone(&s, |p| p.children.is_empty() && p.spouse.is_none());
    let mut c = Conversation::begin(&mut s, &alone, 0.0).unwrap();
    assert_eq!(
        take(&say(&mut s, &mut c, "Anakmu hilang di hutan!")),
        Take::Nobody
    );
    let out = say(&mut s, &mut c, "Aku melihatnya masuk ke hutan sendirian");
    assert_eq!(take(&out), Take::Alarmed, "it is somebody's child");
    assert!(
        out.ended && out.reply.contains("hutan"),
        "they know where: {}",
        out.reply
    );
    let told = &s.get(&alone).unwrap().memory.tidings;
    assert_eq!((told.len(), told[0].place), (1, Some(Place::Woods)));
}

#[test]
fn whoever_knows_where_help_is_needed_goes_there() {
    let alone = |s: &Society| someone(s, |p| p.children.is_empty() && p.spouse.is_none());
    let (mut s, _) = world();
    let who = alone(&s);
    let tidings = |s: &Society| s.get(&who).unwrap().memory.tidings.clone();
    for (first, then, place) in [
        ("Ada yang tenggelam di danau!", None, Some(Place::Lake)),
        (
            "Kebakaran! Kebakaran!",
            Some("Di pasar!"),
            Some(Place::Market),
        ),
        ("Anakku hilang di hutan", None, Some(Place::Woods)),
        ("Rumahku kebakaran!", None, Some(Place::Theirs)),
    ] {
        // Whoever has been fooled before would stay where they are.
        (s, _) = world();
        let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
        let mut out = say(&mut s, &mut c, first);
        if let Some(line) = then {
            assert!(!out.ended, "{first}: where?");
            out = say(&mut s, &mut c, line);
        }
        assert!(out.ended, "{first}: {}", out.reply);
        let told = tidings(&s);
        assert_eq!(told.len(), 1, "{first}: {told:?}");
        assert_eq!(told[0].place, place, "{first}");
        assert!(told[0].urgent(), "{first}");
    }
    (s, _) = world();
    // Whoever stands before them needs them here, and a cat finds its way.
    for line in ["Aku tersesat di hutan", "Kucingku hilang di hutan"] {
        let mut c = Conversation::begin(&mut s, &who, 0.0).unwrap();
        let out = say(&mut s, &mut c, line);
        assert!(
            !out.ended && tidings(&s).is_empty(),
            "{line}: {}",
            out.reply
        );
    }
}

#[test]
fn whoever_has_to_run_does_not_stop_to_think() {
    let (mut s, _) = world();
    let (who, _) = parent(&s);
    let c = Conversation::begin(&mut s, &who, 0.0).unwrap();
    let danger = c.prepare(&s, "Anakmu tenggelam di sungai!").passage;
    let death = c.prepare(&s, "Anakmu sudah meninggal.").passage;
    assert!(danger.hurry && !death.hurry, "a death takes the words away");
    assert!(danger.silence() < 0.6, "{}", danger.silence());
    assert!(danger.silence() < death.silence());
    assert!(!danger.spoken().is_empty());

    // Whatever the voice or the dots in its words may say.
    let raw = "[afraid] Anakku... [think] di sungai? Tidak, tidak... di mana dia sekarang?";
    let cues = |way: &Passage| -> Vec<Cue> {
        let said = c.perform(&s, Stance::Shaken, way, raw, false);
        said.marks().map(|m| m.cue).collect()
    };
    let run = cues(&danger);
    assert!(
        !run.contains(&Cue::Think) && !run.contains(&Cue::Curious),
        "{run:?}"
    );
    assert!(cues(&death).contains(&Cue::Think));
}
