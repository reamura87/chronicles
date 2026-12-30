//! Replies without a voice: short bilingual templates chosen by stance and
//! filled with the right form of address for the era and the social gap.
use super::Stance;
use super::analyze::Analysis;
use super::judge::{Effect, Judgement, Proposal, Recall, Recalled, status};
use super::lexicon::Topic;
use super::situation::{Reason, tools, verb, why_doing};
use super::touch;
use crate::act::Act;
use crate::bond::Romance;
use crate::era::Era;
use crate::lang::Lang;
use crate::person::{Activity, Person};
use crate::rand::{index, roll};
use crate::society::Society;
use crate::soul::Emotion;
use crate::soul::{Rank, Sex};

/// How this person addresses the player.
pub fn address(society: &Society, npc: &Person, player: &Person, lang: Lang) -> String {
    let era = society.era;
    let gap = status(society, player) - status(society, npc);
    let female = player.sex == Sex::Female;
    let bond = npc.bonds.get(&player.id);
    let familiar = bond.is_some_and(|b| b.familiarity > 0.35 && b.affection > 0.2);
    let knows = bond.is_some_and(|b| b.familiarity > 0.15);
    let age_gap = npc.age(society.date) as i32 - player.age(society.date) as i32;
    let pre = era <= Era::Neolithic;
    let modern = era >= Era::Industrial;
    let s = |en: &str, id: &str| lang.pick(en, id).to_owned();
    if let Some(k) = npc.kin_of(&player.id) {
        use crate::bond::Kin::*;
        return match k {
            Parent => s(
                if female { "Mother" } else { "Father" },
                if female { "Ibu" } else { "Ayah" },
            ),
            Child => s("child", "Nak"),
            _ => player.name.clone(),
        };
    }
    if gap > 0.25 {
        if pre {
            return s(
                if age_gap < 0 { "elder" } else { "chief" },
                if age_gap < 0 { "Tetua" } else { "Kepala" },
            );
        }
        if modern {
            return s(
                if female { "ma'am" } else { "sir" },
                if female { "Bu" } else { "Pak" },
            );
        }
        return match player.rank {
            Rank::Sovereign => s("Your Majesty", "Yang Mulia"),
            Rank::Noble | Rank::Elite => s(
                if female { "my lady" } else { "my lord" },
                if female { "Lady" } else { "Lord" },
            ),
            _ => s(
                if female { "madam" } else { "sir" },
                if female { "Nyonya" } else { "Tuan" },
            ),
        };
    }
    if familiar || (knows && gap < -0.25) {
        return player.name.clone();
    }
    if age_gap >= 20 {
        return s(
            if modern { "young one" } else { "child" },
            if modern { "Dik" } else { "Nak" },
        );
    }
    if age_gap <= -20 {
        return s(
            if female { "grandmother" } else { "grandfather" },
            if female { "Nek" } else { "Kek" },
        );
    }
    if knows {
        return player.name.clone();
    }
    if pre {
        s("stranger", "orang asing")
    } else if modern {
        s(
            if female { "miss" } else { "mister" },
            if female { "Mbak" } else { "Mas" },
        )
    } else {
        s("stranger", "kisanak")
    }
}

type Pair = (&'static str, &'static str);

fn templates(stance: Stance) -> &'static [Pair] {
    match stance {
        Stance::Warm => &[
            (
                "Ah, {a}. Good to see you.",
                "Ah, {a}. Senang bertemu denganmu.",
            ),
            (
                "{a}! Sit a while, if you have time.",
                "{a}! Duduklah sebentar, kalau ada waktu.",
            ),
            (
                "You always find me at the right moment, {a}.",
                "Kau selalu datang di saat yang tepat, {a}.",
            ),
        ],
        Stance::Polite => &[
            ("Yes, {a}?", "Ya, {a}?"),
            (
                "What can I do for you, {a}?",
                "Ada yang bisa saya bantu, {a}?",
            ),
            ("I'm listening.", "Saya mendengarkan."),
        ],
        Stance::Cold => &[
            ("Hm.", "Hm."),
            ("Is there something you want?", "Ada perlu apa?"),
            ("Say what you came to say.", "Katakan saja maksudmu."),
        ],
        Stance::Pleased => &[
            (
                "That's kind of you to say, {a}.",
                "Baik sekali kata-katamu, {a}.",
            ),
            (
                "You flatter me... but I'll take it.",
                "Kau memujiku... tapi kuterima juga.",
            ),
        ],
        Stance::Engaged => &[
            (
                "Ah, now that is something worth talking about.",
                "Nah, itu baru hal yang patut dibicarakan.",
            ),
            (
                "You want to know? Then listen.",
                "Kau ingin tahu? Kalau begitu dengarkan.",
            ),
        ],
        Stance::Moved => &[
            (
                "I... thank you. That means more than you know.",
                "Aku... terima kasih. Itu sangat berarti bagiku.",
            ),
            (
                "Few people would say that to me. Thank you, {a}.",
                "Jarang ada yang berkata begitu padaku. Terima kasih, {a}.",
            ),
        ],
        Stance::Intrigued => &[
            (
                "Is that so? Tell me more.",
                "Benarkah? Ceritakan lebih lanjut.",
            ),
            ("Where did you hear that?", "Dari mana kau dengar itu?"),
        ],
        Stance::Agreeable => &[
            (
                "Very well, {a}. I can do that.",
                "Baiklah, {a}. Bisa saya usahakan.",
            ),
            (
                "Alright. For you, I will.",
                "Baiklah. Untukmu, akan kulakukan.",
            ),
        ],
        Stance::Obeying => &[
            ("As you say, {a}.", "Sesuai perintah, {a}."),
            ("It will be done, {a}.", "Akan segera dilaksanakan, {a}."),
        ],
        Stance::Flustered => &[
            (
                "Oh... you shouldn't say such things.",
                "Ah... jangan berkata begitu.",
            ),
            ("{a}, people will talk.", "{a}, nanti orang bergunjing."),
        ],
        Stance::Softening => &[
            ("I hear you. Give me time.", "Aku dengar. Beri aku waktu."),
            (
                "Perhaps you mean it. We will see.",
                "Mungkin kau tulus. Kita lihat saja nanti.",
            ),
        ],
        Stance::Doubtful => &[
            ("I'm not sure I believe that.", "Aku tidak yakin itu benar."),
            ("Hm. Perhaps.", "Hm. Mungkin saja."),
        ],
        Stance::Suspicious => &[
            (
                "Sweet words. What is it you really want, {a}?",
                "Manis sekali kata-katamu. Sebenarnya apa maumu, {a}?",
            ),
            (
                "You are very generous with praise today.",
                "Hari ini kau murah sekali memuji.",
            ),
        ],
        Stance::Unconvinced => &[
            ("Words are easy.", "Kata-kata itu mudah."),
            (
                "Saying sorry does not undo it.",
                "Minta maaf tidak menghapus yang sudah terjadi.",
            ),
        ],
        Stance::Uncomfortable => &[
            ("Let's not speak of that.", "Jangan bicarakan itu."),
            (
                "I think you have the wrong idea, {a}.",
                "Kurasa kau salah paham, {a}.",
            ),
        ],
        Stance::Confused => &[
            (
                "I don't understand what you mean.",
                "Aku tidak mengerti maksudmu.",
            ),
            (
                "What is that? I have never heard of such a thing.",
                "Apa itu? Belum pernah aku dengar.",
            ),
        ],
        Stance::Inquiring => &[(
            "People have been saying things about you, {a}.",
            "Orang-orang membicarakanmu, {a}.",
        )],
        Stance::Irritated => &[
            ("You've said that already.", "Kau sudah bilang itu."),
            ("Yes, yes. Is there anything else?", "Ya, ya. Ada lagi?"),
        ],
        Stance::Offended => &[
            ("Mind how you speak to me.", "Jaga bicaramu padaku."),
            (
                "Is that how you address me?",
                "Begitukah caramu berbicara padaku?",
            ),
            (
                "I did not think you so ill-mannered.",
                "Tak kusangka kau sekasar itu.",
            ),
        ],
        Stance::Defiant => &[
            (
                "You don't give me orders.",
                "Kau tidak berhak memerintahku.",
            ),
            (
                "And who are you to command me?",
                "Memangnya kau siapa, berani menyuruhku?",
            ),
        ],
        Stance::Refusing => &[
            ("No, I can't.", "Tidak, aku tidak bisa."),
            ("I'm afraid not, {a}.", "Maaf, tidak bisa, {a}."),
        ],
        Stance::Confronting => &[("I know what you did.", "Aku tahu apa yang kau lakukan.")],
        Stance::Angry => &[
            ("Get away from me.", "Menjauhlah dariku."),
            ("You dare?", "Berani-beraninya kau?"),
        ],
        Stance::Afraid => &[
            (
                "Please... I want no trouble.",
                "Tolong... aku tidak mau cari masalah.",
            ),
            ("I-I'll do as you say.", "A-aku akan menurut."),
        ],
        Stance::Hurt => &[
            (
                "Why would you say that? I thought you were different, {a}.",
                "Kenapa kau berkata begitu? Kukira kau berbeda, {a}.",
            ),
            (
                "So that is what you think of me. All this time...",
                "Jadi begitu kau memandangku. Selama ini...",
            ),
            (
                "That hurts, {a}. More than you know.",
                "Itu menyakitkan, {a}. Lebih dari yang kau tahu.",
            ),
            (
                "You did not have to say it. You really did not.",
                "Kau tidak perlu mengatakannya. Sungguh tidak perlu.",
            ),
        ],
        // Terrible news brings its own words.
        Stance::Shaken => &[("No... no, that can't be.", "Tidak... tidak mungkin.")],
        Stance::Grieving => &[("Not now, {a}. Please.", "Jangan sekarang, {a}. Kumohon.")],
        Stance::Caring => &[(
            "I'm here, if you need me.",
            "Aku di sini, kalau kau butuh aku.",
        )],
        Stance::Leaving => &[
            (
                "I must get on, {a}. We will talk another time.",
                "Aku pamit dulu, {a}. Lain kali kita sambung.",
            ),
            (
                "Good talking to you, {a}, but I am expected. Goodbye.",
                "Senang mengobrol denganmu, {a}, tapi aku sudah ditunggu. Permisi.",
            ),
            (
                "Well, I have things to see to. Until next time, {a}.",
                "Nah, masih ada yang harus kuurus. Sampai jumpa, {a}.",
            ),
        ],
    }
}

/// What they say to somebody who simply tells them something: that they
/// listen, and want to hear the rest.
fn told(cold: bool) -> &'static [Pair] {
    if cold {
        &[
            ("Hm.", "Hm."),
            ("And?", "Lalu?"),
            ("Is that so.", "Begitu."),
        ]
    } else {
        &[
            ("Is that so? And then?", "Oh, begitu? Lalu?"),
            ("Really? Go on, {a}.", "Sungguh? Teruskan, {a}."),
            ("Hm. That's the first I hear of it.", "Hm. Aku baru dengar."),
            ("I see. And you?", "Begitu, ya. Kau sendiri bagaimana?"),
        ]
    }
}

/// Whether they want something answered, with a question mark or without.
pub(super) fn asks(text: &str) -> bool {
    let low = text.to_lowercase();
    text.contains('?')
        || ["ingin tahu", "penasaran apa", "want to know", "wonder if", "wondering"]
            .iter()
            .any(|w| low.contains(w))
}

/// The same words without what asks for an answer. While more is to come
/// (`open`) the sentence that is not at its end yet is held back, as nobody
/// can tell what becomes of it.
pub(super) fn unasking(raw: &str, open: bool) -> String {
    let mut out = String::new();
    let mut from = 0;
    let mut marks = raw.char_indices().peekable();
    while let Some((k, c)) = marks.next() {
        let next = marks.peek().map(|n| n.1);
        let ends = matches!(c, '.' | '!' | '?' | '\u{2026}')
            && next.is_none_or(|n| n.is_whitespace() || n == '[');
        if ends && (next.is_some() || !open) {
            let to = k + c.len_utf8();
            if !asks(&raw[from..to]) {
                out.push_str(&raw[from..to]);
            }
            from = to;
        }
    }
    if !open && !asks(&raw[from..]) {
        out.push_str(&raw[from..]);
    }
    // Faces alone say nothing.
    out.trim_start().to_owned()
}

/// What they say when it is the player who takes their leave.
/// Whether somebody takes their leave in these words.
fn takes_leave(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "pamit", "permisi", "sampai jumpa", "sampai nanti", "sampai bertemu", "sampai ketemu",
        "lain kali", "pergi dulu", "harus pergi", "harus pulang", "pulang dulu", "lanjut dulu",
        "selamat tinggal", "selamat jalan", "hati hati di jalan", "goodbye", "good bye", "bye",
        "farewell", "until next", "see you", "must go", "must be going", "another time",
        "excuse me",
    ];
    let low = format!(" {} ", crate::lang::tokenize(text).join(" "));
    WORDS.iter().any(|w| low.contains(&format!(" {w} ")))
}

/// Somebody who means to go says so, whatever else they have to say. This is
/// what is still missing from `text`.
pub(super) fn goodbye(text: &str, addr: &str, lang: Lang, seed: u64) -> Option<String> {
    if takes_leave(text) {
        return None;
    }
    let list = templates(Stance::Leaving);
    let (en, id) = list[index(seed, &[0xFA], list.len())];
    Some(lang.pick(en, id).replace("{a}", addr))
}

fn parting(cold: bool) -> &'static [Pair] {
    if cold {
        &[("Go, then.", "Ya, pergilah."), ("Hm.", "Hm.")]
    } else {
        &[
            ("Take care on the way, {a}.", "Hati-hati di jalan, {a}."),
            ("Until next time, {a}.", "Sampai bertemu lagi, {a}."),
            ("Yes. Look after yourself.", "Ya. Jaga dirimu."),
        ]
    }
}

/// Replies to particular acts when the listener is not moved either way.
fn act_templates(a: &Analysis, acts: &[Act], stance: Stance) -> Option<&'static [Pair]> {
    let calm = matches!(
        stance,
        Stance::Polite | Stance::Warm | Stance::Cold | Stance::Engaged | Stance::Pleased
    );
    if !calm {
        return None;
    }
    let cold = stance == Stance::Cold;
    let has = |x: Act| acts.contains(&x);
    let plain = !a.question && acts.iter().all(|x| matches!(x, Act::Tell | Act::SmallTalk));
    Some(if a.shrugs {
        if cold {
            &[("As you like.", "Ya sudah."), ("Hm.", "Hm.")]
        } else {
            &[
                (
                    "No matter, {a}. It was only a thought.",
                    "Tidak apa-apa, {a}. Aku cuma bertanya.",
                ),
                (
                    "Never mind, then. Let us leave it.",
                    "Ya sudah, tidak usah dibahas.",
                ),
                (
                    "Fair enough. I know little about it myself.",
                    "Wajar. Aku sendiri juga tidak banyak tahu.",
                ),
            ]
        }
    } else if has(Act::Greet) {
        if cold {
            &[("{a}.", "{a}."), ("Hm. You again.", "Hm. Kau lagi.")]
        } else {
            &[
                ("Greetings, {a}.", "Salam, {a}."),
                (
                    "Well met, {a}. What brings you here?",
                    "Salam, {a}. Ada keperluan apa?",
                ),
                ("Ah, {a}. Good day to you.", "Ah, {a}. Semoga harimu baik."),
            ]
        }
    } else if has(Act::Thank) {
        &[
            ("It was nothing.", "Bukan apa-apa."),
            ("You're welcome, {a}.", "Sama-sama, {a}."),
            ("Think nothing of it.", "Tak usah dipikirkan."),
        ]
    } else if has(Act::Confide) && !cold && !a.question {
        &[
            (
                "Go on. It stays between the two of us.",
                "Teruskan. Ini cuma di antara kita berdua.",
            ),
            (
                "Thank you for telling me that, {a}.",
                "Terima kasih sudah cerita padaku, {a}.",
            ),
            ("Hm. That can't be easy.", "Hm. Pasti tidak mudah."),
        ]
    } else if plain && a.tokens.len() > 2 {
        told(cold)
    } else if has(Act::SmallTalk) {
        &[
            (
                "Same as always. Work, and more work.",
                "Seperti biasa. Kerja, kerja lagi.",
            ),
            ("Can't complain.", "Lumayanlah."),
            ("The days pass, {a}.", "Hari berganti saja, {a}."),
        ]
    } else if has(Act::Ask) && !cold {
        &[
            ("What do you mean, {a}?", "Maksudmu bagaimana, {a}?"),
            ("Hm. Why do you ask?", "Hm. Kenapa kau tanya begitu?"),
            (
                "I'd have to think about that.",
                "Hm, harus kupikirkan dulu.",
            ),
        ]
    } else if has(Act::Ask) {
        &[
            ("Why do you want to know?", "Untuk apa kau ingin tahu?"),
            (
                "Who told you to ask me that?",
                "Siapa yang menyuruhmu menanyakan itu?",
            ),
        ]
    } else if has(Act::Joke) && !cold {
        &[
            ("Ha! You're a strange one, {a}.", "Ha! Kau ini aneh, {a}."),
            ("Heh. Not bad.", "Heh. Lumayan juga."),
        ]
    } else {
        return None;
    })
}

/// A reply and gesture without a voice. `avoid` is the person's previous
/// line; the same words are not said twice in a row.
#[allow(clippy::too_many_arguments)]
pub fn fallback(
    society: &Society,
    npc: &Person,
    player: &Person,
    a: &Analysis,
    j: &Judgement,
    lang: Lang,
    seed: u64,
    avoid: Option<&str>,
) -> (String, String) {
    let addr = address(society, npc, player, lang);
    if let Some(m) = &j.manipulation {
        let target_name = m.target.as_ref().map(|id| society.name_of(id));
        let line = super::manipulate::fallback_reply(m, &addr, target_name.as_deref(), lang);
        return (line, String::new());
    }
    let parts = j.stance == Stance::Leaving && j.acts.contains(&Act::Farewell);
    let sour = npc.bonds.get(&player.id).is_some_and(|b| b.regard() < -0.1);
    let list = if parts {
        parting(sour)
    } else {
        act_templates(a, &j.acts, j.stance).unwrap_or_else(|| templates(j.stance))
    };
    let start = index(seed, &[0xF0, society.day as u64], list.len());
    let mut text = String::new();
    for k in 0..list.len() {
        let (en, id) = list[(start + k) % list.len()];
        text = lang.pick(en, id).replace("{a}", &addr);
        if Some(text.as_str()) != avoid {
            break;
        }
    }
    // Specifics that make the reply about this line.
    if !a.anachronisms.is_empty() && j.stance == Stance::Confused {
        let id = &a.anachronisms[0];
        let what = crate::era::TECHNOLOGIES
            .iter()
            .find(|t| t.id == id)
            .map_or(id.as_str(), |t| t.name.get(lang));
        text = match lang {
            Lang::En => format!("A '{what}'? I have never heard of such a thing."),
            Lang::Id => format!("'{what}'? Belum pernah aku dengar benda semacam itu."),
        };
    }
    if j.stance == Stance::Inquiring || j.stance == Stance::Confronting {
        if let Some(g) = npc
            .grievances
            .iter()
            .find(|g| g.against == player.id && g.open())
        {
            let spec = g.deed.spec();
            let victim = g
                .victim
                .as_ref()
                .map(|v| society.name_of(v))
                .unwrap_or_else(|| lang.pick("me", "aku").to_owned());
            text = match (j.stance, lang) {
                (Stance::Inquiring, Lang::En) => format!(
                    "{addr}, people say you {} {victim}. Is it true?",
                    spec.verb.en
                ),
                (Stance::Inquiring, Lang::Id) => format!(
                    "{addr}, orang bilang kau {} {victim}. Benarkah itu?",
                    spec.verb.id
                ),
                (_, Lang::En) => format!(
                    "I know you {} {victim}. Did you think I wouldn't find out?",
                    spec.verb.en
                ),
                (_, Lang::Id) => format!(
                    "Aku tahu kau {} {victim}. Kau kira aku tak akan tahu?",
                    spec.verb.id
                ),
            };
        }
    }
    let choose = |list: &[Pair]| {
        let start = index(seed, &[0xF1, society.day as u64], list.len());
        (0..list.len())
            .map(|k| {
                let (en, id) = list[(start + k) % list.len()];
                lang.pick(en, id).replace("{a}", &addr)
            })
            .find(|t| Some(t.as_str()) != avoid)
            .unwrap_or_else(|| text.clone())
    };
    if let Some(h) = &j.asks {
        text = super::among::asks(h, npc, &society.name_of(&h.from), &addr, lang, seed);
    } else if let Some(t) = &j.news {
        text = super::news::words(society, (npc, player), (t, a), (&addr, lang), seed, avoid);
    } else if let Some(t) = &j.touch {
        text = choose(touch::words(t));
    } else if let Some(r) = &j.recalled {
        // Kind words said again are not always remarked upon.
        if r.why != Recall::Kept || roll(seed, &[0xF2]) < 0.6 {
            let when = ago(r.days, lang);
            text = choose(remembered(r))
                .replace("{When}", &capital(&when))
                .replace("{when}", &when)
                .replace("{w}", &r.words);
        }
    }
    for effect in j.effects.iter().filter(|_| j.news.is_none()) {
        if let Effect::Claim(c) = effect {
            let name = society.name_of(&c.about);
            text = match (j.stance, lang) {
                (Stance::Intrigued, Lang::En) => {
                    format!("{name}? I would not have thought it. Are you certain?")
                }
                (Stance::Intrigued, Lang::Id) => format!("{name}? Tak kusangka. Kau yakin?"),
                (_, Lang::En) => format!("{name}? I find that hard to believe."),
                (_, Lang::Id) => format!("{name}? Sulit dipercaya."),
            };
        }
    }
    let calm = matches!(
        j.stance,
        Stance::Polite | Stance::Warm | Stance::Cold | Stance::Engaged | Stance::Pleased
    );
    if j.touch.is_some() || j.recalled.is_some() || j.asks.is_some() || j.news.is_some() {
        // Said above.
    } else if let Some(p) = &j.proposal {
        if calm
            || matches!(
                j.stance,
                Stance::Agreeable | Stance::Obeying | Stance::Refusing | Stance::Defiant
            )
        {
            text = answer_proposal(npc, p, j.stance, &addr, lang);
        }
    } else if let Some(told) = ails(society, npc, player, a, j, lang, (seed, avoid)) {
        text = told;
    } else if let Some(told) = (calm && a.claims.is_empty())
        .then(|| crate::lore::asked(&a.text, a.question))
        .flatten()
        .and_then(|ask| society.tells(npc, ask, lang))
    {
        text = told;
    } else if j.explains && calm {
        text = explain(society, npc, a, &addr, lang);
    } else if calm
        && (a.topics.contains(&Topic::Weather)
            // Nobody makes small talk in a storm.
            || ((j.acts.contains(&Act::Greet) || j.acts.contains(&Act::SmallTalk))
                && super::situation::danger(society).is_some()))
    {
        text = about_weather(society, npc, lang);
    } else if calm && a.question && a.claims.is_empty() {
        if let Some(answer) = about_topic(society, npc, a, lang) {
            text = answer;
        }
    } else if matches!(j.stance, Stance::Engaged | Stance::Warm | Stance::Polite)
        && let Some(thread) = npc.memory.matching_topic(&player.id, &a.tokens)
    {
        let label = &thread.label;
        text = match lang {
            Lang::En => format!("Right, about {label} again — I have thought about it since, {addr}."),
            Lang::Id => format!("Iya, soal {label} lagi — sejak itu sempat kupikirkan juga, {addr}."),
        };
    }
    if a.question && j.stance == Stance::Engaged {
        if let Some(l) = society
            .houses
            .get(npc.house as usize)
            .and_then(|h| h.legends.first())
        {
            if a.topics.contains(&super::lexicon::Topic::Ancestors) {
                text = lang.pick(&l.en, &l.id).to_owned();
            }
        }
    }
    let age = npc.age(society.date);
    let small = matches!(j.stance, Stance::Polite | Stance::Warm | Stance::Engaged | Stance::Pleased);
    let said = j.touch.is_some() || j.recalled.is_some() || j.asks.is_some() || j.news.is_some();
    if age < crate::childhood::GROWN && small && !said && j.proposal.is_none() {
        if npc.bondage.is_some() {
            text = lang
                .pick(
                    "Not so loud. They are listening. Do you know the way home?",
                    "Jangan keras-keras. Mereka mendengar. Kau tahu jalan pulang?",
                )
                .to_owned();
        } else if !a.question || age <= 10 {
            text = (0..8)
                .map(|k| crate::childhood::chatter(age, seed.wrapping_add(k), lang))
                .find(|t| Some(*t) != avoid)
                .unwrap_or_default()
                .to_owned();
        }
    }
    if let Some(c) = &j.court {
        if let Some(says) = society.corrects(npc, c, lang) {
            text = says;
        } else if c.bows && a.text.is_empty() {
            let list: [Pair; 3] = [
                ("Rise, {a}. Speak.", "Bangkitlah, {a}. Bicaralah."),
                ("Good manners are rare these days. What is it, {a}?", "Jarang ada yang masih tahu sopan santun. Ada apa, {a}?"),
                ("I see you, {a}. You may speak.", "Kuterima hormatmu, {a}. Silakan bicara."),
            ];
            let (en, id) = list[index(seed, &[0xF8, society.day as u64], list.len())];
            text = lang.pick(en, id).replace("{a}", &addr);
        }
    }
    // Speaking up to a superior in Indonesian: "hamba" in the old eras, "saya"
    // later. Nobody humbles themselves before their own family or love.
    let own = npc.bonds.get(&player.id).is_some_and(|b| {
        b.kin.is_some()
            || matches!(
                b.romance,
                Romance::Courting | Romance::Betrothed | Romance::Married
            )
    });
    if lang == Lang::Id && !own && status(society, player) - status(society, npc) > 0.25 {
        let me = if society.era < Era::Industrial {
            "hamba"
        } else {
            "saya"
        };
        text = humble(&text, me);
    }
    let afraid = npc.affect.get(Emotion::Fear) > 0.3 && super::situation::danger(society).is_some();
    let gesture = match (j.stance, lang) {
        (Stance::Polite | Stance::Warm | Stance::Engaged | Stance::Cold, Lang::En) if afraid => {
            "glances anxiously at the sky"
        }
        (Stance::Polite | Stance::Warm | Stance::Engaged | Stance::Cold, Lang::Id) if afraid => {
            "melirik langit dengan cemas"
        }
        (Stance::Hurt, Lang::En) => "swallows and looks away",
        (Stance::Hurt, Lang::Id) => "menelan ludah dan membuang muka",
        (Stance::Shaken, Lang::En) => "goes white",
        (Stance::Shaken, Lang::Id) => "wajahnya memucat",
        (Stance::Grieving, Lang::En) => "looks down, eyes wet",
        (Stance::Grieving, Lang::Id) => "menunduk, matanya basah",
        (Stance::Caring, _) => {
            let first = j.news.as_ref().is_none_or(|t| t.again == 0);
            let urgent = j.news.as_ref().is_some_and(super::news::Tidings::urgent);
            let list: &[Pair] = if first {
                &[("comes a step closer", "mendekat selangkah")]
            } else if urgent {
                &[
                    ("is already moving", "sudah bergegas"),
                    ("rolls up both sleeves", "menggulung lengan baju"),
                ]
            } else {
                &[
                    ("nods slowly", "mengangguk pelan"),
                    ("listens without a word", "diam mendengarkan"),
                    ("looks at you gently", "menatapmu lembut"),
                    ("", ""),
                ]
            };
            let (en, id) = list[index(seed, &[0xF7, society.day as u64], list.len())];
            lang.pick(en, id)
        }
        (Stance::Leaving, _) if parts => lang.pick("lifts a hand", "melambaikan tangan"),
        (Stance::Offended | Stance::Angry, Lang::En) => "frowns",
        (Stance::Offended | Stance::Angry, Lang::Id) => "mengernyit",
        (Stance::Moved, Lang::En) => "looks away, eyes wet",
        (Stance::Moved, Lang::Id) => "memalingkan wajah, matanya basah",
        (Stance::Flustered, Lang::En) => "colours a little",
        (Stance::Flustered, Lang::Id) => "pipinya sedikit memerah",
        (Stance::Afraid, Lang::En) => "steps back",
        (Stance::Afraid, Lang::Id) => "mundur selangkah",
        (Stance::Leaving, Lang::En) => "turns to leave",
        (Stance::Leaving, Lang::Id) => "berbalik hendak pergi",
        (Stance::Refusing, Lang::En) => "shakes their head",
        (Stance::Refusing, Lang::Id) => "menggeleng",
        (Stance::Agreeable | Stance::Obeying, Lang::En) => "nods",
        (Stance::Agreeable | Stance::Obeying, Lang::Id) => "mengangguk",
        (Stance::Defiant, Lang::En) => "folds their arms",
        (Stance::Defiant, Lang::Id) => "melipat tangan",
        _ => "",
    };
    let gesture = j.touch.map_or(gesture, |t| touch::gesture(&t, lang));
    (text, gesture.to_owned())
}

/// What somebody answers whose body gives them no peace, when they are asked
/// how they are, or greeted while it is bad. Whoever hurt them hears it.
fn ails(
    society: &Society,
    npc: &Person,
    player: &Person,
    a: &Analysis,
    j: &Judgement,
    lang: Lang,
    (seed, avoid): (u64, Option<&str>),
) -> Option<String> {
    let has = |x: Act| j.acts.contains(&x);
    let health = a.topics.contains(&Topic::Health);
    let asked =
        a.question && (health || a.topics.contains(&Topic::Feelings) || has(Act::SmallTalk));
    let need = npc.body.need_of_care();
    let volunteers = has(Act::Greet) && need > 0.4 && roll(seed, &[0xF3]) < 0.65;
    if !asked && !volunteers {
        return None;
    }
    let by_you = npc
        .body
        .worst()
        .filter(|w| w.pain() > 0.06 && w.by.as_ref() == Some(&player.id));
    if let Some(w) = by_you {
        let site = w.site.name();
        let list: [Pair; 3] = [
            (
                "You ask me that? You did this to me.",
                "Kau masih bertanya? Kau sendiri yang melakukannya.",
            ),
            (
                "It hurts. You of all people should know why.",
                "Sakit. Kau yang paling tahu kenapa.",
            ),
            (
                "Please... don't come any closer.",
                "Tolong... jangan mendekat.",
            ),
        ];
        let (en, id) = list[index(seed, &[0xF4], list.len())];
        let text = match lang {
            Lang::En => format!("[pain] My {} still hurts. {en}", site.en),
            Lang::Id => format!("[pain] {}ku masih sakit. {id}", capital(site.id)),
        };
        return Some(text);
    }
    if j.stance.is_hostile() {
        return None;
    }
    let first = index(seed, &[0xF5, society.day as u64], 6);
    let told = (first..first + 3)
        .filter_map(|turn| crate::body::complaint(society, npc, lang, turn))
        .find(|t| avoid.is_none_or(|last| !last.contains(t.as_str())));
    if told.is_none() && health && asked {
        return Some(
            lang.pick(
                "I'm well, thank heaven. Why do you ask?",
                "Aku sehat, syukurlah. Kenapa?",
            )
            .to_owned(),
        );
    }
    let told = told?;
    Some(if volunteers && !asked {
        match lang {
            Lang::En => format!("Forgive me, I'm not at my best. {told}"),
            Lang::Id => format!("Maaf, aku sedang tidak enak badan. {told}"),
        }
    } else {
        told
    })
}

/// When something was said, as people say it.
pub(super) fn ago(days: Option<i64>, lang: Lang) -> String {
    let (en, id) = match days {
        None => ("just now", "barusan"),
        Some(..=0) => ("earlier today", "tadi"),
        Some(1) => ("yesterday", "kemarin"),
        Some(n @ 2..=6) => {
            return match lang {
                Lang::En => format!("{n} days ago"),
                Lang::Id => format!("{n} hari lalu"),
            };
        }
        Some(7..=13) => ("last week", "minggu lalu"),
        Some(14..=59) => ("some weeks ago", "beberapa minggu lalu"),
        Some(60..=364) => ("months ago", "berbulan-bulan lalu"),
        Some(_) => ("years ago", "bertahun-tahun lalu"),
    };
    lang.pick(en, id).to_owned()
}

/// What the player said earlier, held up to them.
fn remembered(r: &Recalled) -> &'static [Pair] {
    match r.why {
        Recall::Asked if r.words.is_empty() => &[
            (
                "Remember what? You never told me that.",
                "Ingat apa? Kau belum pernah bilang itu padaku.",
            ),
            (
                "I would remember it, {a}. You have not told me.",
                "Kalau pernah, pasti kuingat, {a}. Kau belum pernah cerita.",
            ),
        ],
        Recall::Asked => &[
            (
                "Of course I remember. {When} you said, \"{w}\".",
                "Tentu aku ingat. {When} kau bilang, \"{w}\".",
            ),
            (
                "\"{w}\". That is what you said {when}. How could I forget?",
                "\"{w}\". Itu katamu {when}. Mana mungkin aku lupa?",
            ),
        ],
        Recall::Kept => &[
            (
                "You said that {when} too. I have kept it.",
                "{When} kau juga bilang begitu. Masih kusimpan.",
            ),
            (
                "Again? I never tire of hearing it.",
                "Lagi? Aku tak pernah bosan mendengarnya.",
            ),
        ],
        Recall::Broken => &[
            (
                "{When} you told me \"{w}\". And now this?",
                "{When} kau bilang, \"{w}\". Sekarang begini?",
            ),
            (
                "\"{w}\"... those were your words. Was that a lie?",
                "\"{w}\"... itu kata-katamu sendiri. Jadi itu bohong?",
            ),
            (
                "And I believed you when you said \"{w}\".",
                "Padahal aku percaya waktu kau bilang, \"{w}\".",
            ),
        ],
        Recall::Doubted => &[
            (
                "Kind words. But {when} you said \"{w}\". I have not forgotten.",
                "Manis sekali. Tapi {when} kau bilang, \"{w}\". Aku belum lupa.",
            ),
            (
                "I want to believe you. But \"{w}\"... it still hurts.",
                "Aku ingin percaya. Tapi \"{w}\"... itu masih terasa sakit.",
            ),
        ],
    }
}

pub(super) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// Yes or no to being asked or told to do something, with the real reason.
fn answer_proposal(npc: &Person, p: &Proposal, stance: Stance, addr: &str, lang: Lang) -> String {
    let doing = verb(npc, p.activity, lang);
    let reason = p.objection.as_ref().map(|r| r.say(lang));
    if p.already {
        return match (stance, lang) {
            (Stance::Defiant, Lang::En) => {
                "I'm doing it already. I don't need you ordering me about.".to_owned()
            }
            (Stance::Defiant, Lang::Id) => {
                "Ini juga sedang kukerjakan. Tak perlu kau suruh-suruh.".to_owned()
            }
            (_, Lang::En) => format!("That's just what I'm doing, {addr}."),
            (_, Lang::Id) => format!("Ini juga sedang kukerjakan, {addr}."),
        };
    }
    if p.agreed {
        return match (stance, lang) {
            (Stance::Obeying, Lang::En) => format!("Yes, {addr}. I'll {doing} at once."),
            (Stance::Obeying, Lang::Id) => format!("Baik, {addr}. Aku segera {doing}."),
            (_, Lang::En) => format!("Hm, you may be right. I'll {doing} now."),
            (_, Lang::Id) => format!("Hm, benar juga. Baiklah, aku {doing} sekarang."),
        };
    }
    let trade_mixup = matches!(
        p.objection,
        Some(Reason::NotMyTrade { .. } | Reason::NoTrade | Reason::Young)
    );
    match (stance, reason, lang) {
        (Stance::Defiant, Some(r), Lang::En) if !trade_mixup => {
            format!("Who are you to tell me to {doing}? {r}")
        }
        (Stance::Defiant, Some(r), Lang::Id) if !trade_mixup => {
            format!("Memangnya kau siapa, menyuruhku {doing}? {r}")
        }
        (Stance::Defiant, None, Lang::En) => format!("Who are you to tell me to {doing}?"),
        (Stance::Defiant, None, Lang::Id) => format!("Memangnya kau siapa, menyuruhku {doing}?"),
        (_, Some(r), _) if trade_mixup => r,
        (_, Some(r), Lang::En) => format!("Not now, {addr}. {r}"),
        (_, Some(r), Lang::Id) => format!("Nanti dulu, {addr}. {r}"),
        (_, None, Lang::En) => format!("I'd rather not, {addr}."),
        (_, None, Lang::Id) => format!("Aku belum mau {doing}, {addr}."),
    }
}

/// What they are doing and why, when asked.
fn explain(society: &Society, npc: &Person, a: &Analysis, addr: &str, lang: Lang) -> String {
    let doing = npc.doing.name().get(lang).to_lowercase();
    let reason = why_doing(society, npc).say(lang);
    let own_trade = a
        .trade
        .as_deref()
        .is_some_and(|t| npc.job.as_deref() == Some(t));
    let named = a.target();
    let away_from_work = npc.doing != Activity::Work;
    let tools = tools(npc, lang);
    if own_trade && away_from_work {
        let back = tools.map_or_else(String::new, |t| match lang {
            Lang::En => format!(" I'll get back to {t} later."),
            Lang::Id => format!(" Nanti aku kembali ke {t}."),
        });
        return match lang {
            Lang::En => format!("Not now, {addr}. I'm {doing}. {reason}{back}"),
            Lang::Id => format!("Tidak sekarang, {addr}. Aku sedang {doing}. {reason}{back}"),
        };
    }
    if let Some(other) = named.filter(|n| *n != npc.doing && !a.negated && !own_trade) {
        let what = verb(npc, other, lang);
        return match lang {
            Lang::En => format!("I'm not here to {what}, {addr}. I'm {doing}. {reason}"),
            Lang::Id => format!("Aku tidak sedang {what}, {addr}. Aku sedang {doing}. {reason}"),
        };
    }
    if a.why {
        let wait = match (tools, away_from_work) {
            (Some(t), true) => match lang {
                Lang::En => format!(" {} can wait.", capital(t)),
                Lang::Id => format!(" {} bisa menunggu.", capital(t)),
            },
            _ => String::new(),
        };
        return format!("{reason}{wait}");
    }
    // At work, name the work itself: "weaving", not "working".
    match (npc.doing == Activity::Work, tools, lang) {
        (true, Some(t), Lang::En) => format!("At {t}, {addr}. {reason}"),
        (true, Some(_), Lang::Id) => format!(
            "Sedang {}, {addr}. {reason}",
            verb(npc, Activity::Work, lang)
        ),
        (_, _, Lang::En) => format!("{}, {addr}. {reason}", capital(&doing)),
        (_, _, Lang::Id) => format!("Sedang {doing}, {addr}. {reason}"),
    }
}

/// A plain answer about their family or work.
fn about_topic(society: &Society, npc: &Person, a: &Analysis, lang: Lang) -> Option<String> {
    if a.topics.contains(&Topic::Family) {
        let children = npc
            .children
            .iter()
            .filter(|c| society.get(c).is_some_and(Person::alive))
            .count();
        let spouse = npc.spouse.as_ref().map(|s| society.name_of(s));
        let partner =
            |en_m: &'static str, en_f: &'static str, id_m: &'static str, id_f: &'static str| {
                let female = npc
                    .spouse
                    .as_ref()
                    .and_then(|s| society.get(s))
                    .is_some_and(|s| s.sex == crate::soul::Sex::Female);
                lang.pick(
                    if female { en_f } else { en_m },
                    if female { id_f } else { id_m },
                )
            };
        return Some(match (spouse, children, lang) {
            (Some(name), 0, Lang::En) => format!(
                "It's just me and my {} {name}.",
                partner("husband", "wife", "", "")
            ),
            (Some(name), 0, Lang::Id) => format!(
                "Hanya aku dan {} {name}.",
                partner("", "", "suamiku", "istriku")
            ),
            (Some(name), n, Lang::En) => format!(
                "My {} {name} and our {n} {}. They keep me busy.",
                partner("husband", "wife", "", ""),
                if n == 1 { "child" } else { "children" }
            ),
            (Some(name), n, Lang::Id) => format!(
                "Ada {} {name} dan {n} anak kami. Merekalah yang membuatku sibuk.",
                partner("", "", "suamiku", "istriku")
            ),
            (None, 0, Lang::En) => "I have no family of my own yet.".to_owned(),
            (None, 0, Lang::Id) => "Aku belum berkeluarga.".to_owned(),
            (None, n, Lang::En) => format!(
                "I raise {n} {} on my own.",
                if n == 1 { "child" } else { "children" }
            ),
            (None, n, Lang::Id) => format!("Aku membesarkan {n} anak seorang diri."),
        });
    }
    if a.topics.contains(&Topic::Work) {
        let reason = match why_doing(society, npc) {
            r @ (Reason::MoneyShort | Reason::FoodShort) => r,
            _ => Reason::Livelihood,
        };
        return Some(
            match (npc.job.as_deref().and_then(crate::work::job), lang) {
                (Some(j), Lang::En) => format!("I'm a {}. {}", j.name.en, reason.say(lang)),
                (Some(j), Lang::Id) => format!("Aku {}. {}", j.name.id, reason.say(lang)),
                (None, _) => Reason::NoTrade.say(lang),
            },
        );
    }
    None
}

/// Words ending in "-ku" that are not "my ...".
const NOT_POSSESSIVE: &[&str] = &[
    "buku", "suku", "laku", "saku", "kuku", "paku", "siku", "baku", "kaku", "selaku", "berlaku",
    "perilaku", "melaku",
];
/// "ku-" verbs used in replies, with their stems.
const KU_VERBS: &[(&str, &str)] = &[
    ("kukerjakan", "kerjakan"),
    ("kupikirkan", "pikirkan"),
    ("kuterima", "terima"),
    ("kulakukan", "lakukan"),
    ("kusangka", "sangka"),
    ("kutemui", "temui"),
    ("kupikir", "pikir"),
    ("kurasa", "rasa"),
    ("kudengar", "dengar"),
];

/// Replace the familiar "aku" and its "-ku"/"ku-" forms with a humbler pronoun.
pub fn humble(text: &str, me: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let lower = word.to_lowercase();
        let upper = word.chars().next().is_some_and(char::is_uppercase);
        let cap = |w: &str| {
            if upper { capital(w) } else { w.to_owned() }
        };
        let replaced = if lower == "aku" {
            cap(me)
        } else if let Some((_, stem)) = KU_VERBS.iter().find(|(w, _)| *w == lower) {
            format!("{} {stem}", cap(me))
        } else if lower.chars().count() > 4
            && lower.ends_with("ku")
            && !NOT_POSSESSIVE.contains(&lower.as_str())
        {
            let stem = &word[..word.len() - 2];
            format!("{stem} {me}")
        } else {
            word.clone()
        };
        out.push_str(&replaced);
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphabetic() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// What they say about the weather, from where they stand.
pub(super) fn about_weather(society: &Society, npc: &Person, lang: Lang) -> String {
    use crate::nature::{Hazard, Sky, describe};
    use crate::personality::{Blame, Facet, divine};
    let r = &society.rules.nature;
    let n = &society.nature;
    let pick = |en: &str, id: &str| lang.pick(en, id).to_owned();
    if !n.reported {
        return pick("The weather? Same as ever.", "Cuacanya? Biasa saja.");
    }
    let s = n.severity(r);
    let (h, level) = s.worst_acute();
    let drought = s.get(Hazard::Drought);
    let fear = npc.affect.get(Emotion::Fear);
    let ps = &npc.psyche;
    let land = npc
        .job
        .as_deref()
        .and_then(crate::work::job)
        .is_some_and(|j| j.trade == crate::work::Trade::Food);
    let age = npc.age(society.date);
    let mut out = if level >= r.shelter_danger {
        let scared = fear > 0.4 || ps.facet(Facet::Fearfulness) > 0.65;
        match (h, scared) {
            (Hazard::Flood, true) => pick(
                "The water keeps rising. I'm afraid we'll have to leave the house.",
                "Airnya terus naik. Aku takut kami harus meninggalkan rumah.",
            ),
            (Hazard::Flood, false) => pick(
                "Flooding again. We've moved everything up off the floor.",
                "Banjir lagi. Barang-barang sudah kami naikkan semua.",
            ),
            (Hazard::Storm, true) => pick(
                "Listen to that wind... I'm afraid the roof won't hold.",
                "Dengar angin itu... Aku takut atapnya tak kuat.",
            ),
            (Hazard::Storm, false) => pick(
                "Quite a wind. Let's hope the roofs hold.",
                "Anginnya kencang sekali. Semoga atap-atap bertahan.",
            ),
            (Hazard::Lightning, _) => pick(
                "The lightning keeps striking. Better to stay indoors.",
                "Petirnya menyambar terus. Lebih baik di dalam saja.",
            ),
            _ => pick(
                "It's bitterly cold. We're short of firewood.",
                "Dingin sekali. Kayu bakar kami tinggal sedikit.",
            ),
        }
    } else if drought >= 0.15 {
        let days = n.dry_days;
        let first = match (days, lang) {
            (0, _) => pick(
                "This dry season is dragging on.",
                "Kemarau ini panjang sekali.",
            ),
            (d, Lang::En) => format!("Not a drop of rain in {d} days."),
            (d, Lang::Id) => format!("Sudah {d} hari tak turun hujan."),
        };
        let second = if land {
            pick(
                "The fields are cracking and the young rice is yellowing.",
                "Sawah mulai retak dan padi muda menguning.",
            )
        } else {
            pick(
                "Food is getting dear, and the well is low.",
                "Bahan makanan makin mahal, dan air sumur makin surut.",
            )
        };
        format!("{first} {second}")
    } else if n.now.sky == Sky::Rain || n.now.sky == Sky::Storm {
        let ended_drought = n.history.last().is_some_and(|d| {
            d.hazard == Hazard::Drought && d.ended.is_some_and(|e| society.day - e <= 3)
        });
        if ended_drought {
            pick("Rain at last! Thank heaven.", "Akhirnya hujan! Syukurlah.")
        } else if land {
            pick("Good rain for the fields.", "Hujan yang bagus untuk sawah.")
        } else {
            pick(
                "Rain, rain. The roads are all mud.",
                "Hujan terus. Jalanan jadi becek.",
            )
        }
    } else if let Some((h, _)) = n.warning(r) {
        match h {
            Hazard::Flood => pick(
                "The river's high and the rain won't stop. I don't like it.",
                "Sungai sudah tinggi dan hujan tak berhenti. Perasaanku tak enak.",
            ),
            _ => pick(
                "The sky looks strange. I think a storm is coming.",
                "Langitnya aneh. Kurasa badai akan datang.",
            ),
        }
    } else if n.ongoing.is_some() || society.households[npc.household as usize].comfort < 0.5 {
        pick(
            "We're still clearing up after the last of it.",
            "Kami masih membereskan sisa-sisa kemarin.",
        )
    } else {
        let what = describe(n, r, lang);
        match lang {
            Lang::En => format!("{}. A good day for work.", capital(what.en)),
            Lang::Id => format!("{}. Hari yang baik untuk bekerja.", capital(what.id)),
        }
    };
    // What they make of it, and what they remember.
    let disaster = level >= r.shelter_danger || drought >= 0.3;
    if disaster {
        let powers = divine(npc, lang);
        let form = crate::culture::faith(npc.faith).form;
        let blame = match (ps.control.main(), form) {
            (Blame::Fate, crate::culture::FaithForm::Secular) => Blame::Own,
            (Blame::Fate, crate::culture::FaithForm::Contemplative) => Blame::Own,
            (b, _) => b,
        };
        let belief = match (blame, h == Hazard::Drought || drought >= 0.3, lang) {
            (Blame::Fate, true, Lang::En) => {
                format!("We pray every day for {powers} to send rain.")
            }
            (Blame::Fate, true, Lang::Id) => {
                format!("Setiap hari kami berdoa agar {powers} menurunkan hujan.")
            }
            (Blame::Fate, false, Lang::En) => format!("May {powers} spare us."),
            (Blame::Fate, false, Lang::Id) => format!("Semoga {powers} melindungi kita."),
            (Blame::Powers, _, Lang::En) => "And those in power? Not a word from them.".to_owned(),
            (Blame::Powers, _, Lang::Id) => "Lalu para penguasa? Diam saja.".to_owned(),
            (Blame::Own, true, Lang::En) => "We're digging the well deeper.".to_owned(),
            (Blame::Own, true, Lang::Id) => "Kami menggali sumur lebih dalam.".to_owned(),
            (Blame::Own, false, Lang::En) => "We did what we could to get ready.".to_owned(),
            (Blame::Own, false, Lang::Id) => "Kami sudah bersiap sebisanya.".to_owned(),
        };
        out = format!("{out} {belief}");
        let hazard = if drought >= 0.3 && level < r.shelter_danger {
            Hazard::Drought
        } else {
            h
        };
        if let Some(d) = ps
            .dreads
            .iter()
            .find(|d| d.hazard == hazard && d.strength > 0.3)
        {
            out = match lang {
                Lang::En => format!(
                    "{out} Ever since {}, I can't sleep when it's like this.",
                    d.year
                ),
                Lang::Id => format!(
                    "{out} Sejak tahun {}, aku tak bisa tidur kalau begini.",
                    d.year
                ),
            };
        } else if let Some(past) = n.remembered(hazard).filter(|d| d.great(r) && age > 30) {
            out = match lang {
                Lang::En => format!("{out} Still, it's nothing next to {}.", past.name(r, lang)),
                Lang::Id => format!(
                    "{out} Tapi ini belum seberapa dibanding {}.",
                    past.name(r, lang)
                ),
            };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::humble;

    #[test]
    fn speaking_up_uses_a_humble_pronoun() {
        assert_eq!(
            humble("Baik, Paduka. Aku segera menenun di alat tenunku.", "hamba"),
            "Baik, Paduka. Hamba segera menenun di alat tenun hamba."
        );
        assert_eq!(
            humble("Ini juga sedang kukerjakan. Bukuku di saku.", "saya"),
            "Ini juga sedang saya kerjakan. Buku saya di saku."
        );
    }
}
