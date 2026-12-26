//! Villagers talk to each other with the minds they talk to the player with,
//! and what the player said to one of them does not stay between the two.
use chronicles_ids::CharacterId;
use chronicles_mind::Society;
use chronicles_mind::bond::{Bond, Kin, Romance};
use chronicles_mind::culture::CultureKey;
use chronicles_mind::dialogue::among::{
    Chat, Matter, brings_up, burden, inclined, settles, strolls,
};
use chronicles_mind::dialogue::touch::Touch;
use chronicles_mind::dialogue::{Conversation, Stance};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::person::Person;
use chronicles_mind::soul::{Rank, Sex};

struct Village {
    s: Society,
    player: CharacterId,
    one: CharacterId,
    two: CharacterId,
}

/// The player and two grown women who are not of one house.
fn village(seed: u64) -> Village {
    let mut s = Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 80, Lang::Id);
    let player = s.add_player("Wiratama", Sex::Male, 28, Rank::Commoner, Some("farmer"));
    let today = s.date;
    let grown: Vec<&Person> = s
        .living()
        .filter(|p| !p.is_player && p.sex == Sex::Female && (19..60).contains(&p.age(today)))
        .collect();
    let one = grown[seed as usize % grown.len()];
    let two = grown
        .iter()
        .find(|p| p.id != one.id && p.house != one.house && p.kin_of(&one.id).is_none())
        .unwrap();
    let (one, two) = (one.id.clone(), two.id.clone());
    Village {
        s,
        player,
        one,
        two,
    }
}

impl Village {
    fn bond(&mut self, of: &CharacterId, with: &CharacterId) -> &mut Bond {
        self.s.get_mut(of).unwrap().bond(with)
    }

    fn friends(&mut self, a: &CharacterId, b: &CharacterId, how: f32) {
        for (x, y) in [(a, b), (b, a)] {
            let bond = self.bond(x, y);
            (bond.affection, bond.familiarity, bond.respect) = (0.8 * how, how, 0.4 * how);
            (bond.trust_good, bond.trust_bad) = (2.0 + 6.0 * how, 1.0);
            (bond.resentment, bond.fear) = (0.0, 0.0);
        }
    }

    fn person(&self, id: &CharacterId) -> &Person {
        self.s.get(id).unwrap()
    }

    /// The player says `line` to `to`.
    fn says(&mut self, to: &CharacterId, line: &str) -> Stance {
        let mut c = Conversation::begin(&mut self.s, to, 0.0).unwrap();
        c.say(&mut self.s, line, |_, _, _| None).stance
    }
}

/// Everything the two say, with how each line was taken.
fn talk(
    s: &mut Society,
    a: &CharacterId,
    b: &CharacterId,
    matters: usize,
    seed: u64,
) -> Vec<(String, String, Matter, Stance)> {
    let mut sides = [
        Conversation::between(s, a, b, 0.1).unwrap(),
        Conversation::between(s, b, a, 0.1).unwrap(),
    ];
    let mut chat = Chat::new(a, b, matters, seed);
    let mut out = Vec::new();
    while let Some((k, saying)) = chat.goes_on(s, true) {
        let o = chat.answer(s, &mut sides[1 - k], &saying);
        let who = [a, b].map(|i| s.name_of(i));
        let touch = o.touch.map_or(String::new(), |t| {
            format!("  <{:?} {:?}>", t.wish.touch, t.welcome)
        });
        out.push((
            format!("{}: {}", who[k], saying.raw),
            format!(
                "{}: {}  ({:?}){touch}",
                who[1 - k],
                o.performance.script(),
                o.stance
            ),
            saying.matter.clone(),
            o.stance,
        ));
        assert!(out.len() < 12, "they never stop");
    }
    out
}

const CRUEL: &str = "Kau tidak berguna. Lebih baik kau pergi dari desa ini.";

#[test]
#[ignore = "prints what villagers say, to be read"]
fn transcripts() {
    for seed in 0..10 {
        let mut v = village(seed);
        let (one, two, player) = (v.one.clone(), v.two.clone(), v.player.clone());
        let how = [0.9, 0.5, 0.05][seed as usize % 3];
        v.friends(&one, &two, how);
        v.friends(&player, &one, 0.4);
        v.friends(&player, &two, 0.4);
        match seed % 5 {
            0 | 1 => {
                v.says(&one, CRUEL);
            }
            2 => {
                v.says(
                    &two,
                    "Aku senang sekali punya teman sepertimu. Kau orang yang baik.",
                );
            }
            3 => {
                for (x, y) in [(&one, &two), (&two, &one)] {
                    let b = v.bond(x, y);
                    (b.romance, b.kin) = (Romance::Married, Some(Kin::Spouse));
                }
            }
            _ => v.bond(&one, &two).resentment = 0.7,
        }
        println!("\n--- {seed}: near {how}");
        let k = inclined(&v.s, &one, &two).unwrap();
        for (a, b, ..) in talk(&mut v.s, &one, &two, k.1 + 1, seed * 7 + 1) {
            println!("  {a}\n      {b}");
        }
        println!("  inclined {k:?}");
    }
}

#[test]
fn what_the_player_said_is_passed_on_and_asked_about() {
    let mut told = 0;
    for seed in 0..6 {
        let mut v = village(seed);
        let (one, two, player) = (v.one.clone(), v.two.clone(), v.player.clone());
        v.friends(&one, &two, 0.9);
        v.friends(&player, &two, 0.35);
        v.says(&one, CRUEL);
        let before = v.bond(&two, &player).clone();
        let matter = burden(&v.s, &one, &two).expect("it does not leave them alone");
        let Matter::Words { by, said } = &matter else {
            panic!()
        };
        assert_eq!(*by, player);
        assert_eq!(said.words, CRUEL);
        let live = v.person(&one).memory.said_by(&player)[0].live;
        let lines = talk(&mut v.s, &one, &two, 3, seed);
        if !lines
            .iter()
            .any(|(_, _, m, _)| matches!(m, Matter::Words { .. }))
        {
            continue;
        }
        told += 1;
        let line = lines
            .iter()
            .find(|l| matches!(l.2, Matter::Words { .. }))
            .unwrap();
        assert!(line.0.contains("Kau tidak berguna"), "{}", line.0);
        // The friend is on their side, and thinks less of the player.
        let after = v.bond(&two, &player).clone();
        assert!(after.affection < before.affection && after.respect < before.respect);
        // It weighs less now that it is shared, and is not told twice.
        assert!(v.person(&one).memory.said_by(&player)[0].live < live);
        assert!(burden(&v.s, &one, &two).is_none());
        // When the player comes, they want to know about it, once.
        let mut c = Conversation::begin(&mut v.s, &two, 0.0).unwrap();
        assert!(c.dossier.contains("Kau tidak berguna"));
        let o = c.say(&mut v.s, "Halo, apa kabar?", |_, _, moment| {
            assert!(moment.contains("they ask the player about it now"));
            None
        });
        assert!(o.reply.contains("Kau tidak berguna"), "{}", o.reply);
        assert!(o.reply.contains(&v.person(&one).name));
        let o = c.say(&mut v.s, "Hari ini cerah, ya.", |_, _, _| None);
        assert!(!o.reply.contains("Kau tidak berguna"), "{}", o.reply);
    }
    assert!(told >= 4, "told {told} times of 6");
}

#[test]
fn kind_words_travel_too() {
    let mut v = village(3);
    let (one, two, player) = (v.one.clone(), v.two.clone(), v.player.clone());
    v.friends(&one, &two, 0.9);
    v.friends(&player, &one, 0.6);
    v.says(
        &one,
        "Terima kasih, kau teman terbaik yang pernah kumiliki.",
    );
    let before = v.bond(&two, &player).clone();
    let matter = burden(&v.s, &one, &two).expect("they are glad about it");
    settles(&mut v.s, &one, &two, &matter);
    let after = v.bond(&two, &player).clone();
    assert!(after.affection > before.affection);
    assert_eq!(v.person(&two).memory.hearsay.len(), 1);
    // Nobody is called to account for kindness.
    assert!(v.person(&two).memory.hearsay[0].asked);
}

#[test]
fn nobody_pours_their_heart_out_to_a_stranger() {
    let mut v = village(2);
    let (one, two) = (v.one.clone(), v.two.clone());
    v.friends(&one, &two, 0.02);
    v.says(&one, CRUEL);
    assert!(burden(&v.s, &one, &two).is_none());
}

#[test]
fn a_wife_who_hears_of_sweet_words_to_another_asks_what_she_is() {
    let mut v = village(4);
    let (one, two, player) = (v.one.clone(), v.two.clone(), v.player.clone());
    v.friends(&one, &two, 0.9);
    v.friends(&player, &two, 0.9);
    v.friends(&player, &one, 0.7);
    for (x, y) in [(&player, &two), (&two, &player)] {
        let b = v.bond(x, y);
        (b.romance, b.kin) = (Romance::Married, Some(Kin::Spouse));
    }
    v.s.get_mut(&one).unwrap().traits.honesty = 0.95;
    v.says(&one, "Aku cinta padamu. Aku ingin selalu bersamamu.");
    let before = v.bond(&two, &player).clone();
    let matter = burden(&v.s, &one, &two).expect("the honest tell her");
    settles(&mut v.s, &one, &two, &matter);
    let after = v.bond(&two, &player).clone();
    assert!(after.affection < before.affection && after.resentment > before.resentment);
    let mut c = Conversation::begin(&mut v.s, &two, 0.0).unwrap();
    let o = c.say(&mut v.s, "Selamat pagi, sayang.", |_, _, _| None);
    assert!(
        matches!(o.stance, Stance::Hurt | Stance::Confronting),
        "{:?}: {}",
        o.stance,
        o.reply
    );
    assert!(o.reply.contains("cinta"), "{}", o.reply);
}

#[test]
fn villagers_keep_the_lines_that_touched_them_of_each_other() {
    let mut v = village(5);
    let (one, two) = (v.one.clone(), v.two.clone());
    v.friends(&one, &two, 0.7);
    for seed in 0..40 {
        talk(&mut v.s, &one, &two, 2, seed);
    }
    let most = v.s.rules.among.keep_lines;
    assert!(v.person(&two).memory.said_by(&one).len() <= most);
    assert!(v.person(&one).memory.said_by(&two).len() <= most);
}

#[test]
fn a_village_that_never_heard_anything_still_loads() {
    let mut v = village(6);
    let (one, two) = (v.one.clone(), v.two.clone());
    v.friends(&one, &two, 0.9);
    v.says(&one, CRUEL);
    let mut old = serde_json::to_value(&v.s).unwrap();
    old["rules"].as_object_mut().unwrap().remove("among");
    let s: Society = serde_json::from_value(old).unwrap();
    assert_eq!(s.rules.among, chronicles_mind::rules::AmongRules::default());
    // What was told since is kept.
    let matter = burden(&v.s, &one, &two).unwrap();
    settles(&mut v.s, &one, &two, &matter);
    let text = serde_json::to_string(&v.s).unwrap();
    let mut s: Society = serde_json::from_str(&text).unwrap();
    s.after_load();
    assert_eq!(
        s.get(&two).unwrap().memory.hearsay,
        v.person(&two).memory.hearsay
    );
}

#[test]
fn nobody_talks_about_somebody_who_can_hear_it() {
    let mut kept = 0;
    for seed in 0..12 {
        let mut v = village(seed);
        let (one, two, player) = (v.one.clone(), v.two.clone(), v.player.clone());
        v.friends(&one, &two, 0.9);
        v.friends(&player, &two, 0.3);
        v.says(&one, CRUEL);
        for turn in 0..6 {
            let said = brings_up(&v.s, &one, &two, &[], false, turn);
            assert!(said.is_none_or(|s| !s.matter.private()), "{seed}");
            let alone = brings_up(&v.s, &one, &two, &[], true, turn);
            kept += usize::from(alone.is_some_and(|s| s.matter.private()));
        }
    }
    // Or this would say nothing.
    assert!(kept > 12, "they had nothing to hide: {kept}");
}

#[test]
fn only_two_who_love_each_other_walk_hand_in_hand() {
    let mut walks = [0; 2];
    for seed in 0..12 {
        for (k, lovers) in [false, true].into_iter().enumerate() {
            let mut v = village(seed);
            let (one, two) = (v.one.clone(), v.two.clone());
            v.friends(&one, &two, 0.95);
            if lovers {
                for (x, y) in [(&one, &two), (&two, &one)] {
                    let b = v.bond(x, y);
                    (b.romance, b.kin) = (Romance::Married, Some(Kin::Spouse));
                }
            }
            let Some((warm, seconds)) = strolls(&mut v.s, &one, &two, seed * 31 + 5) else {
                continue;
            };
            walks[k] += 1;
            assert!(warm > 0.5 && (30.0..100.0).contains(&seconds));
            let day = v.s.day;
            for (x, y) in [(&one, &two), (&two, &one)] {
                assert_eq!(v.person(x).memory.touched(y, Touch::HandInHand, day), 1);
            }
        }
    }
    assert_eq!(walks[0], 0);
    assert!(walks[1] >= 5, "{walks:?}");
}

#[test]
fn npcs_share_player_developed_topics_and_rotate_themes() {
    let mut v = village(7);
    let (one, two, player) = (v.one.clone(), v.two.clone(), v.player.clone());
    v.friends(&one, &two, 0.8);
    v.friends(&player, &one, 0.8);

    // Player develops a topic with NPC one.
    let mut c = Conversation::begin(&mut v.s, &one, 0.0).unwrap();
    let prep = c.prepare(&v.s, "Kita sebaiknya membuat menara pandang kayu di bukit utara.");
    c.commit(
        &mut v.s,
        prep,
        Some(chronicles_mind::dialogue::Spoken {
            reading: None,
            reply: "[smile] Dari bukit utara kita bisa melihat rombongan jauh sebelum tiba.".into(),
            gesture: String::new(),
            body: Vec::new(),
        }),
    );
    assert_eq!(v.person(&one).memory.topics.len(), 1);
    let label = v.person(&one).memory.topics[0].label.clone();

    // NPC one shares the player-developed topic with NPC two in public (not private).
    let mut saw_topic = false;
    for seed in 0..24 {
        if let Some(saying) = brings_up(&v.s, &one, &two, &[], false, seed)
            && matches!(saying.matter, Matter::Topic(_))
        {
            assert!(saying.text().contains(&label), "{}", saying.text());
            settles(&mut v.s, &one, &two, &saying.matter);
            saw_topic = true;
            break;
        }
    }
    assert!(saw_topic, "expected NPC one to share player topic '{label}' with NPC two");
    // NPC two now remembers the shared topic and both recorded recent theme tags.
    assert!(
        v.person(&two).memory.topics.iter().any(|t| t.label == label),
        "NPC two should adopt the shared topic"
    );
    assert!(v.person(&one).memory.recent_theme_hits(&format!("topic:{label}"), 4) > 0);
    assert!(v.person(&two).memory.recent_theme_hits(&format!("topic:{label}"), 4) > 0);
}
