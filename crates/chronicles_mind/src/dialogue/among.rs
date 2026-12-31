//! What villagers say to each other.
//!
//! Two who meet talk with the minds they talk to the player with. One of
//! them says what is on their mind; the other hears it, feels it, answers it
//! and remembers it: a [`Conversation`] with the one who speaks in the
//! player's place. What is on their mind is found here and put into words: a
//! greeting, the weather, love, worry about the other one, a wrong that has
//! not healed, what somebody did, and what somebody said.
//!
//! What the player says to one of them is not over with that talk. It is
//! passed on to those they trust, in the player's own words. Whoever hears
//! it thinks of the player as somebody who is fond of the teller would, and
//! asks the player about it when they next talk ([`Hearsay`]).
use super::analyze::{Analysis, Claim, analyze};
use super::judge::{Effect, Judgement};
use super::passage::{Feeling, Passage};
use super::perform::Cue;
use super::reply::{self, ago};
use super::touch::{self, Answer, Touch, Wish};
use super::{Conversation, Outcome, Prepared, Speaker, Spoken, Stance};
use crate::act::Act;
use crate::bond::{Romance, push};
use crate::lang::Lang;
use crate::memory::{Episode, Hearsay, Said};
use crate::person::{Activity, Person};
use crate::rand::{clamp01, index, roll};
use crate::rules::AmongRules;
use crate::society::Society;
use crate::soul::{Disposition, Emotion, Sex};
use chronicles_ids::CharacterId;

/// What somebody brings up.
#[derive(Debug, Clone, PartialEq)]
pub enum Matter {
    Greeting,
    Weather,
    Work,
    /// Varied everyday observation or curiosity about village life and plans.
    Curiosity,
    /// A topic developed earlier with the player or another villager.
    Topic(crate::memory::TopicThread),
    /// The other one does not look well.
    Care,
    Thanks,
    Love,
    Sorry,
    Grudge,
    /// What `by` said to them.
    Words {
        by: CharacterId,
        said: Said,
    },
    /// What somebody did.
    News(Episode),
    Goodbye,
}

impl Matter {
    /// Whether it is the same thing to talk about, whatever the details.
    fn like(&self, other: &Matter) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// Whether they would rather not be heard.
    pub fn private(&self) -> bool {
        matches!(
            self,
            Matter::Words { .. } | Matter::News(_) | Matter::Grudge
        )
    }
}

/// A line somebody says of their own accord.
#[derive(Debug, Clone)]
pub struct Saying {
    pub matter: Matter,
    /// The words, with tags for the faces they are said with.
    pub raw: String,
    /// How the speaker stands to it.
    pub stance: Stance,
    pub analysis: Analysis,
}

impl Saying {
    /// The words alone.
    pub fn text(&self) -> &str {
        &self.analysis.text
    }
}

type Pair = (&'static str, &'static str);

/// The words without their tags.
fn bare(raw: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in raw.chars() {
        match c {
            '[' => inside = true,
            ']' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn lovers(a: &Person, b: &CharacterId) -> bool {
    a.bonds.get(b).is_some_and(|x| {
        matches!(
            x.romance,
            Romance::Married | Romance::Courting | Romance::Betrothed
        ) || x.kin == Some(crate::bond::Kin::Spouse)
    })
}

/// How near somebody is to them, `[0, 1]`.
fn near(a: &Person, b: &CharacterId) -> f32 {
    a.bonds.get(b).map_or(0.0, touch::nearness)
}

/// Words that would hurt a wife or a husband to hear of.
fn romantic(s: &Said) -> bool {
    matches!(s.act, Act::Flirt | Act::Confess)
        || matches!(
            s.touch,
            Some(Touch::KissLips | Touch::KissCheek | Touch::KissBrow)
        ) && !s.denied
}

/// How much of what was said still moves them.
fn weight(s: &Said) -> f32 {
    s.felt.abs() * (0.3 + 0.7 * s.live)
}

/// What kind of words are passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Cruel,
    /// Sweet words from somebody they did not want them from.
    Unwanted,
    Kind,
}

fn sort(s: &Said) -> Sort {
    match (s.felt < 0.0, romantic(s)) {
        (true, true) => Sort::Unwanted,
        (true, false) => Sort::Cruel,
        _ => Sort::Kind,
    }
}

/// What `a` could bring up with `b`, and how much each of it presses.
fn matters(society: &Society, a: &Person, b: &Person, r: &AmongRules) -> Vec<(Matter, f32)> {
    let day = society.day;
    let bond = a.bonds.get(&b.id).cloned().unwrap_or_default();
    let close = touch::nearness(&bond);
    let open = 0.55 + 0.6 * a.traits.extraversion;
    let cooldown = |theme: &str| {
        if a.memory.recent_theme_hits(theme, 4) > 0 {
            0.25
        } else {
            1.0
        }
    };
    let mut out = vec![
        (
            Matter::Weather,
            if society.nature.reported {
                (r.weather + society.nature.severity(&society.rules.nature).acute())
                    * cooldown("weather")
            } else {
                0.0
            },
        ),
        (
            Matter::Work,
            if a.job.is_some() {
                r.work * cooldown("work")
            } else {
                0.0
            },
        ),
        (Matter::Curiosity, 0.24 * open * cooldown("curiosity")),
    ];
    let shared_topic = a
        .memory
        .topics
        .iter()
        .filter(|t| {
            t.with != b.id
                && !t.shared_with.contains(&b.id)
                && day - t.last_day <= 14
                && society.speakable(&t.label)
        })
        .max_by(|x, y| {
            let score = |t: &crate::memory::TopicThread| {
                let player_boost = if society.player.as_ref() == Some(&t.with) {
                    1.25
                } else {
                    1.0
                };
                (0.42 + 0.12 * t.depth.min(3) as f32) * player_boost
            };
            score(x).total_cmp(&score(y))
        });
    if let Some(t) = shared_topic {
        let player_boost = if society.player.as_ref() == Some(&t.with) {
            1.25
        } else {
            1.0
        };
        let w = (0.42 + 0.12 * t.depth.min(3) as f32) * open * player_boost;
        out.push((Matter::Topic(t.clone()), w));
    }
    let sore = a
        .grievances
        .iter()
        .filter(|g| g.against == b.id && g.open())
        .map(|g| g.intensity)
        .fold(bond.resentment, f32::max);
    if sore > r.grudge_from {
        out.push((
            Matter::Grudge,
            1.4 * sore * (1.2 - 0.6 * a.traits.agreeableness),
        ));
    }
    let wronged = b.grievances.iter().any(|g| g.against == a.id && g.open());
    if wronged && a.has(Disposition::Forgiving) || wronged && a.affect.get(Emotion::Guilt) > 0.1 {
        out.push((Matter::Sorry, 0.6 + a.affect.get(Emotion::Guilt)));
    }
    if lovers(a, &b.id) && bond.resentment < 0.35 && bond.affection > 0.15 {
        out.push((
            Matter::Love,
            r.love * (0.6 + bond.affection) * cooldown("love"),
        ));
    }
    // An illness and a wound are seen sooner than a heavy heart.
    let low = touch::distress(b).max(1.6 * b.body.need_of_care());
    if low > r.care_from && bond.affection > 0.0 {
        out.push((
            Matter::Care,
            (0.5 + low) * (0.5 + a.traits.agreeableness) * cooldown("care"),
        ));
    }
    if bond.obligation > 0.25 && bond.resentment < 0.2 {
        out.push((Matter::Thanks, bond.obligation));
    }
    // Nobody pours their heart out to somebody they do not trust.
    if bond.trust() > r.trust_to_tell && close > r.near_to_tell {
        for (by, said) in &a.memory.said {
            if *by == b.id {
                continue;
            }
            // Few tell a wife what her husband whispers to others. For those
            // who do it is no small thing.
            let theirs = lovers(b, by);
            let tells = a.traits.honesty > 0.7 || a.has(Disposition::Gossip);
            let presses = |s: &Said| match romantic(s) && theirs {
                true if tells => weight(s).max(r.tell_love),
                true => 0.0,
                false => weight(s),
            };
            // Kindness is told sooner than a wound is shown.
            let from = |s: &Said| {
                if s.felt < 0.0 {
                    r.tell_from
                } else {
                    r.tell_kind
                }
            };
            let best = said
                .iter()
                .filter(|s| !s.words.is_empty() && !s.words.trim_end().ends_with('?'))
                .filter(|s| day - s.day <= r.tell_days && !s.told.contains(&b.id))
                .filter(|s| presses(s) >= from(s))
                .max_by(|x, y| presses(x).total_cmp(&presses(y)));
            if let Some(s) = best {
                let by_player = if society.player.as_ref() == Some(by) {
                    1.3
                } else {
                    0.7
                };
                let pull = r.tell * presses(s) * open * by_player * (0.6 + 0.6 * close);
                out.push((
                    Matter::Words {
                        by: by.clone(),
                        said: s.clone(),
                    },
                    pull,
                ));
            }
        }
    }
    let news = a
        .memory
        .episodes
        .iter()
        .filter(|e| e.actor != a.id && e.actor != b.id && e.target.as_ref() != Some(&b.id))
        .filter(|e| e.target.is_some() && !b.memory.knows(e.story))
        .filter(|e| e.deed.is_harm() || e.deed.spec().benefit >= 0.4)
        .max_by(|x, y| (x.salience * x.certainty).total_cmp(&(y.salience * y.certainty)));
    if let Some(e) = news {
        let chatty = if a.has(Disposition::Gossip) { 1.6 } else { 1.0 };
        out.push((
            Matter::News(e.clone()),
            r.news * open * chatty * (0.3 + e.salience),
        ));
    }
    out
}

fn say(
    society: &Society,
    a: &Person,
    b: &Person,
    matter: Matter,
    (stance, act): (Stance, Act),
    list: &[Pair],
    seed: u64,
) -> Saying {
    let lang = society.lang;
    let (en, id) = list[index(seed, &[0xA0, society.day as u64], list.len())];
    let mut raw = lang
        .pick(en, id)
        .replace("{b}", &reply::address(society, a, b, lang));
    match &matter {
        Matter::Words { by, said } => {
            let when = ago(Some(society.day - said.day), lang);
            raw = raw
                .replace("{When}", &capital(&when))
                .replace("{when}", &when)
                .replace("{p}", &society.name_of(by))
                .replace("{w}", &said.quote());
        }
        Matter::Topic(t) => {
            let with_name = society.name_of(&t.with);
            raw = raw
                .replace("{p}", &with_name)
                .replace("{topic}", &t.label);
        }
        Matter::News(e) => {
            let me = lang.pick("me", "aku");
            let victim = match &e.target {
                Some(t) if *t == a.id => me.to_owned(),
                Some(t) => society.name_of(t),
                None => String::new(),
            };
            raw = raw
                .replace("{p}", &society.name_of(&e.actor))
                .replace("{verb}", e.deed.spec().verb.get(lang))
                .replace("{v}", &victim);
        }
        _ => {}
    }
    let text = bare(&raw);
    let analysis = Analysis {
        // It is taken for what it is meant as, however it is worded.
        acts: vec![(act, 0.9)],
        lang,
        rudeness: 0.0,
        wound: 0.0,
        tender: 0.0,
        touch: None,
        claims: Vec::new(),
        denies: false,
        marriage: false,
        remembers: false,
        news: None,
        tactic: None,
        activity: None,
        trade: None,
        why: false,
        asks_doing: false,
        ..analyze(&text, society.era, lang, &b.name, &[])
    };
    Saying {
        matter,
        raw,
        stance,
        analysis,
    }
}

/// What `a` says to `b` as they meet.
pub fn greets(society: &Society, a: &CharacterId, b: &CharacterId, seed: u64) -> Option<Saying> {
    let (a, b) = (society.get(a)?, society.get(b)?);
    let bond = a.bonds.get(&b.id).cloned().unwrap_or_default();
    let close = touch::nearness(&bond);
    let sore = bond.resentment > 0.35 || bond.affection < -0.15;
    let (stance, list): (Stance, &[Pair]) = if sore {
        (
            Stance::Cold,
            &[
                ("[cold] Oh. It's you, {b}.", "[cold] Oh. Kau rupanya, {b}."),
                ("[annoyed] Hm. {b}.", "[annoyed] Hm. {b}."),
            ],
        )
    } else if lovers(a, &b.id) {
        (
            Stance::Warm,
            &[
                (
                    "[love] There you are, {b}.",
                    "[love] Akhirnya ketemu juga, {b}.",
                ),
                (
                    "[smile] {b}... I was looking for you.",
                    "[smile] {b}... dari tadi aku mencarimu.",
                ),
                (
                    "[love] Come here a moment, {b}.",
                    "[love] Sini sebentar, {b}.",
                ),
            ],
        )
    } else if bond.romance == Romance::Interested {
        (
            Stance::Flustered,
            &[
                ("[shy] Oh... {b}. Hello.", "[shy] Eh... {b}. Halo."),
                (
                    "[shy] {b}! I... did not see you there.",
                    "[shy] {b}! Aku... tidak lihat kau di situ.",
                ),
            ],
        )
    } else if close > 0.4 {
        (
            Stance::Warm,
            &[
                (
                    "[smile] {b}! Where have you been?",
                    "[smile] {b}! Dari mana saja kau?",
                ),
                (
                    "[smile] Good to see you, {b}. How are you?",
                    "[smile] Senang ketemu kau, {b}. Apa kabar?",
                ),
                (
                    "[laugh] There you are, {b}! I was just thinking of you.",
                    "[laugh] Nah, ini dia orangnya! Baru saja kupikirkan, {b}.",
                ),
            ],
        )
    } else {
        (
            Stance::Polite,
            &[
                ("[calm] {b}. Are you well?", "[calm] {b}. Sehat?"),
                (
                    "[smile] Good day, {b}. How are things?",
                    "[smile] Halo, {b}. Apa kabar?",
                ),
                ("[nod] {b}. Out early?", "[nod] {b}. Mau ke mana?"),
            ],
        )
    };
    let mut s = say(
        society,
        a,
        b,
        Matter::Greeting,
        (stance, Act::Greet),
        list,
        seed,
    );
    if lovers(a, &b.id) {
        s.analysis.tender = 0.35;
    }
    // Friends who have not met for a while, and strangers, reach out.
    let last = society.day - bond.last_day;
    let warm = 0.4 * a.traits.extraversion + 0.3 * a.traits.emotionality;
    let reaches = if sore || bond.romance == Romance::Interested {
        None
    } else if close > 0.5 && roll(seed, &[0xA1]) < 0.25 + warm + 0.1 * last.min(4) as f32 {
        Some(Touch::Hug)
    } else if bond.familiarity < 0.12 && roll(seed, &[0xA1]) < 0.5 {
        Some(Touch::Handshake)
    } else {
        None
    };
    s.analysis.touch = reaches.and_then(|t| wishes(society, a, b, t));
    Some(s)
}

/// `a` reaches out to `b`, if they themselves would like to.
fn wishes(society: &Society, a: &Person, b: &Person, touch: Touch) -> Option<Wish> {
    let own = Wish {
        touch,
        giver: Speaker::Npc,
        open: false,
    };
    let times = a.memory.touched(&b.id, touch, society.day);
    let welcome = touch::welcome(society, a, b, own, times, 0.2);
    let glad = !matches!(welcome, touch::Welcome::Refused(_));
    (glad && times < 2).then_some(Wish {
        giver: Speaker::Player,
        ..own
    })
}

/// What `a` brings up with `b` next, if there is anything they have not
/// talked about yet. What is nobody else's business waits until they are
/// `alone`.
pub fn brings_up(
    society: &Society,
    a: &CharacterId,
    b: &CharacterId,
    already: &[Matter],
    alone: bool,
    seed: u64,
) -> Option<Saying> {
    let (a, b) = (society.get(a)?, society.get(b)?);
    let rules = &society.rules.among;
    let mut options = matters(society, a, b, rules);
    options
        .retain(|(m, w)| *w > 0.0 && !already.iter().any(|x| x.like(m)) && (alone || !m.private()));
    // What presses most comes first, mostly.
    let sum: f32 = options.iter().map(|(_, w)| w * w).sum();
    let mut at = roll(seed, &[0xA2, already.len() as u64]) * sum;
    let (matter, _) = options.into_iter().find(|(_, w)| {
        at -= w * w;
        at <= 0.0
    })?;
    let bond = a.bonds.get(&b.id).cloned().unwrap_or_default();
    let line = |m: Matter, stance: Stance, act: Act, list: &[Pair]| {
        say(society, a, b, m, (stance, act), list, seed)
    };
    Some(match &matter {
        Matter::Weather => {
            let mut s = line(matter, Stance::Engaged, Act::Tell, &[("{b}", "{b}")]);
            let text = reply::about_weather(society, a, society.lang);
            s.raw = text.clone();
            s.analysis.text = text;
            s
        }
        Matter::Work => {
            let lang = society.lang;
            let doing = super::situation::verb(a, Activity::Work, lang);
            let mut s = line(
                matter,
                Stance::Engaged,
                Act::Tell,
                &[
                    (
                        "[tired] I have been {d} since dawn. My back aches.",
                        "[tired] Dari subuh aku {d}. Punggungku pegal semua.",
                    ),
                    (
                        "[calm] There is no end to it, {b}. {D} again tomorrow.",
                        "[calm] Tidak ada habisnya, {b}. Besok {d} lagi.",
                    ),
                    (
                        "[proud] The work went well today, {b}.",
                        "[proud] Hari ini kerjaku lancar, {b}.",
                    ),
                    (
                        "[curious] Do you think we have enough stores laid by, {b}?",
                        "[curious] Menurutmu persediaan kita cukup sampai pekan depan, {b}?",
                    ),
                    (
                        "[smile] {D} feels lighter when the road is quiet like this.",
                        "[smile] {D} terasa lebih ringan kalau suasana tenang begini.",
                    ),
                ],
            );
            s.raw = s
                .raw
                .replace("{d}", &doing)
                .replace("{D}", &capital(&doing));
            s.analysis.text = bare(&s.raw);
            s
        }
        Matter::Curiosity => line(
            matter,
            Stance::Engaged,
            Act::Ask,
            &[
                (
                    "[curious] Has anybody new come by today, {b}?",
                    "[curious] Hari ini ada orang baru yang lewat, {b}?",
                ),
                (
                    "[smile] What are you planning to finish before dusk, {b}?",
                    "[smile] Rencanamu hari ini mau menyelesaikan apa sebelum petang, {b}?",
                ),
                (
                    "[think] I heard the elders trading old stories by the hearth last night.",
                    "[think] Semalam para tetua bercerita panjang soal masa lalu desa ini.",
                ),
                (
                    "[curious] Quiet around here today, isn't it, {b}?",
                    "[curious] Desa terasa sepi hari ini ya, {b}?",
                ),
                (
                    "[smile] I saw fine birds heading north at sunrise, {b}.",
                    "[smile] Tadi fajar kulihat kawanan burung terbang rendah ke utara, {b}.",
                ),
                (
                    "[think] Do you ever wonder what lies past the far ridge, {b}?",
                    "[think] Pernah terpikir apa yang ada di balik bukit jauh sana, {b}?",
                ),
            ],
        ),
        Matter::Topic(t) => {
            let mut s = line(
                matter.clone(),
                Stance::Engaged,
                Act::Tell,
                &[
                    (
                        "[curious] Earlier {p} and I talked about {topic}, {b}. It made me think — what do you make of it?",
                        "[curious] Tadi aku dan {p} berbincang soal {topic}, {b}. Menurutmu sendiri bagaimana?",
                    ),
                    (
                        "[think] {p} brought up {topic}, {b}. I have not stopped turning it over in my mind.",
                        "[think] {p} sempat menyinggung soal {topic}, {b}. Sampai sekarang masih kupikirkan.",
                    ),
                    (
                        "[smile] You should hear what {p} said about {topic}, {b}.",
                        "[smile] Kau harus dengar pendapat {p} soal {topic}, {b}.",
                    ),
                ],
            );
            s.analysis.mentions = vec![t.with.clone()];
            s.analysis.question = true;
            s
        }
        Matter::Care => {
            let mut s = line(
                matter,
                Stance::Uncomfortable,
                Act::Comfort,
                if b.body.ill() > 0.12 && b.body.ill() >= b.body.pain() {
                    &[
                        (
                            "[worried] That cough again, {b}. You should be in bed.",
                            "[worried] Batukmu belum reda juga, {b}. Mestinya kau berbaring.",
                        ),
                        (
                            "[worried] You are burning up, {b}. Have you taken anything for it?",
                            "[worried] Badanmu panas, {b}. Sudah minum obat?",
                        ),
                        (
                            "[sad] You've grown so thin, {b}. Eat something, please.",
                            "[sad] Kau makin kurus, {b}. Makanlah walau sedikit.",
                        ),
                    ]
                } else if b.body.pain() > 0.12 {
                    &[
                        (
                            "[worried] Does it still hurt, {b}? Let me see.",
                            "[worried] Masih sakit, {b}? Sini, biar kulihat.",
                        ),
                        (
                            "[worried] Don't move so much, {b}. The wound will open.",
                            "[worried] Jangan banyak bergerak, {b}. Nanti lukanya terbuka lagi.",
                        ),
                        (
                            "[afraid] Who did this to you, {b}?",
                            "[afraid] Kenapa bisa begini, {b}?",
                        ),
                    ]
                } else if b.body.need_of_care() > 0.25 {
                    &[
                        (
                            "[worried] You can hardly stand, {b}. Lean on me.",
                            "[worried] Berdiri saja kau goyah, {b}. Pegang aku.",
                        ),
                        (
                            "[worried] You are pale, {b}. When did you last eat?",
                            "[worried] Kau pucat, {b}. Kapan terakhir kau makan?",
                        ),
                    ]
                } else {
                    &[
                        (
                            "[worried] {b}, your eyes are red. What happened?",
                            "[worried] {b}, matamu sembap. Ada apa?",
                        ),
                        (
                            "[worried] You do not look well, {b}. I am here.",
                            "[worried] Kau tidak kelihatan baik, {b}. Aku di sini.",
                        ),
                        (
                            "[sad] Don't carry it alone, {b}.",
                            "[sad] Jangan kau tanggung sendiri, {b}.",
                        ),
                    ]
                },
            );
            s.analysis.tender = 0.4;
            s.analysis.question = false;
            if near(a, &b.id) > 0.35 {
                s.analysis.touch = wishes(society, a, b, Touch::Hug);
            }
            s
        }
        Matter::Thanks => line(
            matter,
            Stance::Moved,
            Act::Thank,
            &[
                (
                    "[grateful] {b}, thank you for helping me back then.",
                    "[grateful] {b}, terima kasih sudah membantuku waktu itu.",
                ),
                (
                    "[grateful] I have not forgotten what I owe you, {b}.",
                    "[grateful] Aku belum lupa budi baikmu, {b}.",
                ),
            ],
        ),
        Matter::Love => {
            let female = b.sex == Sex::Female;
            let praise: Pair = if female {
                (
                    "[shy] You are lovely today, {b}.",
                    "[shy] Kau cantik hari ini, {b}.",
                )
            } else {
                (
                    "[shy] You look fine today, {b}.",
                    "[shy] Kau gagah hari ini, {b}.",
                )
            };
            let mut s = line(
                matter,
                Stance::Warm,
                Act::Compliment,
                &[
                    (
                        "[love] I missed you all day, {b}.",
                        "[love] Seharian ini aku merindukanmu, {b}.",
                    ),
                    praise,
                    (
                        "[smile] Your hands are cold. [love] Give them here.",
                        "[smile] Tanganmu dingin. [love] Sini, kuhangatkan.",
                    ),
                    (
                        "[smile] Come sit by me once the dusk settles, {b}.",
                        "[smile] Nanti saat senja turun, duduklah bersamaku sebentar, {b}.",
                    ),
                    (
                        "[love] Walking beside you makes the village feel smaller, {b}.",
                        "[love] Kalau ada kau di dekatku, hari terasa lebih ringan, {b}.",
                    ),
                ],
            );
            s.analysis.tender = 0.6;
            let hand = s.raw.contains("anganmu") || s.raw.contains("hands");
            let draw = roll(seed, &[0xA3]);
            let touch = match draw {
                _ if hand => Touch::HandInHand,
                x if x < 0.3 => Touch::KissCheek,
                x if x < 0.5 => Touch::Hug,
                x if x < 0.7 => Touch::KissLips,
                _ => Touch::HandInHand,
            };
            s.analysis.touch = wishes(society, a, b, touch);
            s
        }
        Matter::Sorry => line(
            matter,
            Stance::Softening,
            Act::Apologize,
            &[
                (
                    "[ashamed] {b}... about what I did. I was wrong. [pleading] Forgive me.",
                    "[ashamed] {b}... soal yang dulu itu. Aku yang salah. [pleading] Maafkan aku.",
                ),
                (
                    "[ashamed] I cannot sleep for thinking of it, {b}. [sad] I am sorry.",
                    "[ashamed] Aku tidak bisa tidur memikirkannya, {b}. [sad] Maafkan aku.",
                ),
            ],
        ),
        Matter::Grudge => {
            let wrong = a
                .grievances
                .iter()
                .filter(|g| g.against == b.id && g.open())
                .max_by(|x, y| x.intensity.total_cmp(&y.intensity));
            let mut s = line(
                matter,
                Stance::Confronting,
                Act::Challenge,
                &[
                    (
                        "[angry] Don't pretend you forgot, {b}. I have not.",
                        "[angry] Jangan pura-pura lupa, {b}. Aku belum lupa.",
                    ),
                    (
                        "[cold] I am not done with you, {b}. [angry] Did you think I would forget?",
                        "[cold] Aku belum selesai denganmu, {b}. [angry] Kau kira aku lupa?",
                    ),
                ],
            );
            if let Some(g) = wrong {
                s.analysis.claims = vec![Claim {
                    about: b.id.clone(),
                    deed: g.deed,
                    victim: g.victim.clone().or_else(|| Some(a.id.clone())),
                    by_speaker: false,
                }];
            }
            s.analysis.question = false;
            s
        }
        Matter::Words { by, said } => {
            let theirs = lovers(b, by);
            let friend = bond.affection > 0.2;
            let own = society.get(by).is_some_and(|p| near(a, &p.id) > 0.35);
            let hurt: &[Pair] = &[
                (
                    "[sad] {When} {p} said to me, \"{w}\". [cry] I cannot stop thinking of it.",
                    "[sad] {When} {p} bilang padaku, \"{w}\". [cry] Aku tidak bisa berhenti memikirkannya.",
                ),
                (
                    "[sad] May I tell you something, {b}? {When} {p} said, \"{w}\". It still hurts.",
                    "[sad] Boleh aku cerita, {b}? {When} {p} bilang, \"{w}\". Rasanya masih sakit.",
                ),
                (
                    "[angry] Do you know what {p} said to me {when}? \"{w}\". [sad] And I thought we were friends.",
                    "[angry] Tahu apa yang {p} bilang padaku {when}? \"{w}\". [sad] Padahal kukira kami berteman.",
                ),
            ];
            let glad: &[Pair] = &[
                (
                    "[smile] {When} {p} said to me, \"{w}\". [love] I was happy all day.",
                    "[smile] {When} {p} bilang padaku, \"{w}\". [love] Seharian aku senang.",
                ),
                (
                    "[smile] Listen to this, {b}. {p} said, \"{w}\". [shy] I did not know what to say.",
                    "[smile] Dengar ini, {b}. {p} bilang, \"{w}\". [shy] Aku sampai tidak tahu harus jawab apa.",
                ),
            ];
            let torn: &[Pair] = &[
                (
                    "[worried] {b}, what am I to do? {When} {p} said to me, \"{w}\".",
                    "[worried] {b}, aku harus bagaimana? {When} {p} bilang padaku, \"{w}\".",
                ),
                (
                    "[ashamed] Don't laugh, {b}. {p} said to me, \"{w}\". [worried] I do not feel that way.",
                    "[ashamed] Jangan tertawa, {b}. {p} bilang padaku, \"{w}\". [worried] Padahal aku tidak begitu.",
                ),
            ];
            let honest: &[Pair] = &[
                (
                    "[ashamed] You should hear this from me, {b}. {When} {p} said to me, \"{w}\".",
                    "[ashamed] Lebih baik kau dengar dari aku, {b}. {When} {p} bilang padaku, \"{w}\".",
                ),
                (
                    "[worried] {b}... there is something you must know. {p} said to me, \"{w}\".",
                    "[worried] {b}... ada yang harus kau tahu. {p} bilang padaku, \"{w}\".",
                ),
            ];
            let (stance, list) = match sort(said) {
                _ if theirs && romantic(said) => (Stance::Uncomfortable, honest),
                Sort::Cruel if own || friend => (Stance::Hurt, hurt),
                Sort::Cruel => (Stance::Hurt, &hurt[1..]),
                Sort::Unwanted => (Stance::Uncomfortable, torn),
                Sort::Kind => (Stance::Pleased, glad),
            };
            let mut s = line(matter.clone(), stance, Act::Confide, list);
            s.analysis.mentions = vec![by.clone()];
            s.analysis.question = false;
            s
        }
        Matter::News(e) => {
            let own = e.target.as_ref() == Some(&a.id);
            let list: &[Pair] = if e.deed.is_harm() && own {
                &[
                    (
                        "[sad] {p} {verb} {v}, {b}. I still shake when I think of it.",
                        "[sad] {p} {verb} {v}, {b}. Aku masih gemetar kalau ingat.",
                    ),
                    (
                        "[afraid] Be careful of {p}. {p} {verb} {v}.",
                        "[afraid] Hati-hati dengan {p}. Dia {verb} {v}.",
                    ),
                ]
            } else if e.deed.is_harm() {
                &[
                    (
                        "[worried] Have you heard, {b}? {p} {verb} {v}.",
                        "[worried] Kau sudah dengar, {b}? {p} {verb} {v}.",
                    ),
                    (
                        "[afraid] Don't tell anybody. {p} {verb} {v}.",
                        "[afraid] Jangan bilang siapa-siapa. {p} {verb} {v}.",
                    ),
                ]
            } else {
                &[
                    (
                        "[smile] Have you heard, {b}? {p} {verb} {v}. There are good people yet.",
                        "[smile] Kau sudah dengar, {b}? {p} {verb} {v}. Masih ada orang baik.",
                    ),
                    (
                        "[smile] {p} {verb} {v}, did you know?",
                        "[smile] {p} {verb} {v}, kau tahu?",
                    ),
                ]
            };
            let act = if e.deed.is_harm() {
                Act::Gossip
            } else {
                Act::Tell
            };
            let mut s = line(
                matter.clone(),
                if e.deed.is_harm() {
                    Stance::Uncomfortable
                } else {
                    Stance::Pleased
                },
                act,
                list,
            );
            s.analysis.mentions = vec![e.actor.clone()];
            s.analysis.claims = vec![Claim {
                about: e.actor.clone(),
                deed: e.deed,
                victim: e.target.clone(),
                by_speaker: false,
            }];
            s
        }
        Matter::Greeting | Matter::Goodbye => return None,
    })
}

/// What `a` says to `b` as they part.
pub fn parts(society: &Society, a: &CharacterId, b: &CharacterId, seed: u64) -> Option<Saying> {
    let (a, b) = (society.get(a)?, society.get(b)?);
    let bond = a.bonds.get(&b.id).cloned().unwrap_or_default();
    let sore = bond.resentment > 0.35 || bond.affection < -0.15;
    let list: &[Pair] = if sore {
        &[
            ("[cold] Enough. I am going.", "[cold] Sudahlah. Aku pergi."),
            (
                "[annoyed] I have nothing more to say to you.",
                "[annoyed] Tidak ada lagi yang perlu kukatakan.",
            ),
        ]
    } else if lovers(a, &b.id) {
        &[
            (
                "[love] Don't be late tonight, {b}.",
                "[love] Jangan pulang terlalu malam, {b}.",
            ),
            (
                "[smile] I'll see you at home, {b}.",
                "[smile] Sampai ketemu di rumah, {b}.",
            ),
        ]
    } else if touch::nearness(&bond) > 0.4 {
        &[
            (
                "[smile] I must go on, {b}. Take care of yourself.",
                "[smile] Aku lanjut dulu, {b}. Jaga dirimu.",
            ),
            ("[smile] See you later, {b}.", "[smile] Sampai nanti, {b}."),
        ]
    } else {
        &[
            ("[nod] I'll be going, {b}.", "[nod] Aku pergi dulu, {b}."),
            (
                "[calm] Well then, {b}. Until next time.",
                "[calm] Baiklah, {b}. Sampai jumpa.",
            ),
        ]
    };
    let stance = if sore { Stance::Cold } else { Stance::Leaving };
    Some(say(
        society,
        a,
        b,
        Matter::Goodbye,
        (stance, Act::Farewell),
        list,
        seed,
    ))
}

/// How a listener takes what somebody said to somebody else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// With the one who tells it.
    Teller,
    /// With the one who said it.
    Other,
    Neither,
    /// It was said to somebody else, and should have been said to them.
    Jilted,
}

fn sides(b: &Person, a: &CharacterId, by: &CharacterId, said: &Said) -> Side {
    let (d, p) = (near(b, a), near(b, by));
    if lovers(b, by) && romantic(said) {
        Side::Jilted
    } else if d > 0.3 && d + 0.12 >= p {
        Side::Teller
    } else if p > 0.35 {
        Side::Other
    } else {
        Side::Neither
    }
}

/// What is left on the face of the one who said something when the other
/// answers like this.
pub fn takes(teller: &Person, stance: Stance, matter: &Matter) -> (Cue, f32) {
    let soft = teller.traits.emotionality;
    match stance {
        Stance::Angry | Stance::Offended | Stance::Irritated | Stance::Defiant => {
            if teller.has(Disposition::HotTempered) || matches!(matter, Matter::Grudge) {
                (Cue::Annoyed, 0.6)
            } else {
                (Cue::Sad, 0.35 + 0.35 * soft)
            }
        }
        Stance::Hurt => (Cue::Worried, 0.5),
        Stance::Afraid | Stance::Uncomfortable => (Cue::Worried, 0.4),
        // Somebody understands.
        Stance::Moved => match matter {
            Matter::Words { said, .. } if said.felt < 0.0 => (Cue::Relieved, 0.4 + 0.3 * soft),
            _ => (Cue::Smile, 0.55),
        },
        Stance::Warm | Stance::Pleased | Stance::Flustered => (Cue::Smile, 0.5),
        Stance::Softening => (Cue::Relieved, 0.5),
        Stance::Doubtful | Stance::Unconvinced | Stance::Suspicious => (Cue::Doubt, 0.4),
        Stance::Cold | Stance::Leaving => (Cue::Calm, 0.4),
        _ => (Cue::Calm, 0.45),
    }
}

/// Two who have stopped to talk: whose turn it is, and what is left to say.
/// Each of the two has a [`Conversation`] in which they listen to the other.
#[derive(Debug, Clone)]
pub struct Chat {
    who: [CharacterId; 2],
    seed: u64,
    matters: Vec<Matter>,
    /// Matters still to come.
    left: usize,
    /// Who speaks next.
    turn: usize,
    greeted: bool,
    over: bool,
}

impl Chat {
    /// `a` has come up to `b`, with `matters` things to talk about.
    pub fn new(a: &CharacterId, b: &CharacterId, matters: usize, seed: u64) -> Self {
        Self {
            who: [a.clone(), b.clone()],
            seed,
            matters: Vec::new(),
            left: matters,
            turn: 0,
            greeted: false,
            over: false,
        }
    }

    pub fn who(&self) -> &[CharacterId; 2] {
        &self.who
    }

    /// The next line and which of the two says it, or nothing more. Somebody
    /// may stand by and hear it, unless they are `alone`.
    pub fn goes_on(&mut self, society: &Society, alone: bool) -> Option<(usize, Saying)> {
        if self.over {
            return None;
        }
        let k = self.turn;
        let (a, b) = (&self.who[k], &self.who[1 - k]);
        let seed = self.seed ^ (self.matters.len() as u64 + 1).wrapping_mul(0x9E37_79B9);
        if !self.greeted {
            self.greeted = true;
            return Some((k, greets(society, a, b, seed)?));
        }
        while self.left > 0 {
            self.left -= 1;
            // Whoever has something on their mind has the word; else the
            // other one.
            for k in [self.turn, 1 - self.turn] {
                let (a, b) = (&self.who[k], &self.who[1 - k]);
                if let Some(s) = brings_up(society, a, b, &self.matters, alone, seed) {
                    self.matters.push(s.matter.clone());
                    self.turn = 1 - k;
                    return Some((k, s));
                }
            }
        }
        self.over = true;
        // The one who came goes on.
        Some((0, parts(society, &self.who[0], &self.who[1], seed)?))
    }

    /// What was said has been answered.
    pub fn answered(&mut self, matter: &Matter, stance: Stance, ended: bool) {
        // After a quarrel, or tears, there is no small talk.
        let heavy = match matter {
            Matter::Grudge | Matter::Care => true,
            Matter::Words { said, .. } => said.felt < 0.0,
            _ => false,
        };
        if ended || heavy || stance.is_hostile() {
            self.left = 0;
        }
    }

    /// The other one hears `saying` and answers it.
    pub fn answer(
        &mut self,
        society: &mut Society,
        listener: &mut Conversation,
        saying: &Saying,
    ) -> Outcome {
        let prepared = listener.hear(society, saying);
        let spoken = listener.answers(society, saying, &prepared);
        let outcome = listener.commit(society, prepared, spoken);
        let (a, b) = (listener.player.clone(), listener.npc.clone());
        settles(society, &a, &b, &saying.matter);
        self.answered(&saying.matter, outcome.stance, outcome.ended);
        outcome
    }
}

impl Conversation {
    /// Somebody listens to `speaker`: the player, or another villager.
    pub fn between(
        society: &mut Society,
        listener: &CharacterId,
        speaker: &CharacterId,
        audience: f32,
    ) -> Result<Conversation, &'static str> {
        Self::with(society, listener, speaker.clone(), audience)
    }

    /// Read and pre-judge what another villager says.
    pub fn hear(&self, society: &Society, saying: &Saying) -> Prepared {
        let (Some(b), Some(a)) = (society.get(&self.npc), society.get(&self.player)) else {
            return self.prepare(society, saying.text());
        };
        let mut p = self.weigh_up(society, b, a, saying.analysis.clone());
        let j: &mut Judgement = &mut p.preview;
        let warm = near(b, &a.id);
        let soft = b.traits.emotionality;
        let hot = hot(b);
        let feel = |cue: Cue, strength: f32, seconds: f32| Feeling {
            cue,
            strength,
            seconds,
        };
        let (feelings, silent) = match &saying.matter {
            Matter::Words { by, said } => {
                // What was said is not said to the listener. How they take it
                // goes by whom of the two they are with.
                let sort = sort(said);
                let side = sides(b, &a.id, by, said);
                let deep = 0.45 + 0.5 * weight(said).min(0.6);
                (j.trust, j.ends, j.touch) = (0.15, false, None);
                (j.resentment, j.fear, j.respect, j.attraction) = (0.0, 0.0, 0.0, 0.0);
                j.effects.clear();
                let (stance, affection, feelings, silent) = match (sort, side) {
                    (_, Side::Jilted) => {
                        let then = if hot { Cue::Jealous } else { Cue::Sad };
                        let then = feel(then, 0.75, 1.0);
                        (
                            Stance::Hurt,
                            -0.01,
                            vec![feel(Cue::Surprised, 0.7, 0.9), then],
                            1,
                        )
                    }
                    (Sort::Cruel, Side::Teller) => {
                        let shock = feel(Cue::Surprised, 0.4 + 0.3 * deep, 0.6);
                        let then = if hot {
                            vec![
                                shock,
                                feel(Cue::Angry, 0.4 + 0.4 * deep, 1.0),
                                feel(Cue::Sad, 0.5, 1.0),
                            ]
                        } else {
                            vec![
                                shock,
                                feel(Cue::Sad, 0.35 + 0.4 * deep, 1.0),
                                feel(Cue::Worried, 0.5, 1.0),
                            ]
                        };
                        (Stance::Moved, 0.012, then, 1)
                    }
                    (Sort::Cruel, Side::Other) => {
                        (Stance::Doubtful, 0.0, vec![feel(Cue::Doubt, 0.55, 1.0)], 0)
                    }
                    (Sort::Cruel, Side::Neither) => (
                        Stance::Uncomfortable,
                        0.004,
                        vec![feel(Cue::Worried, 0.45, 1.0)],
                        0,
                    ),
                    (Sort::Unwanted, _) => {
                        let shock = feel(Cue::Surprised, 0.5, 0.7);
                        (
                            Stance::Engaged,
                            0.006,
                            vec![shock, feel(Cue::Curious, 0.5, 1.0)],
                            1,
                        )
                    }
                    (Sort::Kind, _) => {
                        (Stance::Pleased, 0.006, vec![feel(Cue::Smile, 0.6, 1.0)], 0)
                    }
                };
                (j.stance, j.affection) = (stance, affection);
                if sort == Sort::Cruel && side == Side::Teller && warm > 0.4 {
                    // Nothing to say to that. They hold them.
                    let own = Wish {
                        touch: Touch::Hug,
                        giver: Speaker::Npc,
                        open: false,
                    };
                    let times = b.memory.touched(&a.id, Touch::Hug, society.day);
                    let welcome = touch::welcome(society, b, a, own, times, self.audience);
                    let back = wishes(society, a, b, Touch::Hug).is_some();
                    if back && !matches!(welcome, touch::Welcome::Refused(_)) {
                        j.touch = Some(Answer {
                            wish: own,
                            by: Speaker::Npc,
                            welcome,
                            warmth: warm,
                            comfort: touch::distress(a).max(0.5 * weight(said) + 0.2),
                            pressed: 0,
                        });
                    }
                }
                (feelings, silent)
            }
            Matter::Grudge => {
                // Whether they own up to it is theirs.
                j.effects.retain(|e| !matches!(e, Effect::Claim(_)));
                (j.ends, j.touch) = (false, None);
                let owns = b.affect.get(Emotion::Guilt) > 0.15
                    || b.has(Disposition::Humble)
                    || b.traits.agreeableness > 0.55 && warm > 0.2;
                if hot && !owns {
                    j.stance = Stance::Angry;
                    (vec![feel(Cue::Angry, 0.75, 1.0)], 0)
                } else if owns {
                    (j.stance, j.resentment) = (Stance::Uncomfortable, 0.0);
                    (vec![feel(Cue::Ashamed, 0.6, 1.0)], 0)
                } else {
                    j.stance = Stance::Hurt;
                    let shock = feel(Cue::Surprised, 0.45, 0.6);
                    (vec![shock, feel(Cue::Sad, 0.4 + 0.3 * soft, 1.0)], 1)
                }
            }
            Matter::Care if !j.stance.is_hostile() => {
                // Being asked is what makes it come up.
                let low = touch::distress(b);
                j.stance = Stance::Moved;
                let ails = crate::body::shows(b, 0.4).filter(|_| b.body.need_of_care() > 0.12);
                let then = if low * soft > 0.35 {
                    Cue::Cry
                } else {
                    Cue::Sad
                };
                let (then, k) = ails.unwrap_or((then, 0.4 + 0.4 * low));
                (vec![feel(then, k, 1.0)], 0)
            }
            _ => return p,
        };
        p.passage = Passage {
            feelings,
            silent,
            hurry: false,
        };
        p
    }

    /// What the listener says to it, where the mind's usual answers to the
    /// player would miss the point.
    pub fn answers(&self, society: &Society, saying: &Saying, p: &Prepared) -> Option<Spoken> {
        let (b, a) = (society.get(&self.npc)?, society.get(&self.player)?);
        let j = &p.preview;
        let close = near(b, &a.id) > 0.4;
        let sore = b
            .bonds
            .get(&a.id)
            .is_some_and(|x| x.resentment > 0.35 || x.affection < -0.15);
        let low = touch::distress(b) > 0.45;
        let cool = saying.stance == Stance::Cold;
        let usual = j.touch.is_some()
            || j.recalled.is_some()
            || j.asks.is_some()
            || j.stance.is_hostile()
            || matches!(
                j.stance,
                Stance::Afraid | Stance::Hurt | Stance::Unconvinced | Stance::Suspicious
            );
        let list: &[Pair] = match &saying.matter {
            Matter::Words { by, said } => {
                hears_words(sides(b, &a.id, by, said), sort(said), hot(b))
            }
            Matter::Grudge => match j.stance {
                Stance::Angry => &[
                    ("You started it, {a}!", "Kau yang mulai lebih dulu, {a}!"),
                    (
                        "Still that? Say it to my face, then!",
                        "Masih soal itu juga? Ayo, bilang di depan mukaku!",
                    ),
                ],
                Stance::Uncomfortable => &[
                    (
                        "I know, {a}. I was wrong.",
                        "Aku tahu, {a}. Aku memang salah.",
                    ),
                    (
                        "You have every right to be angry.",
                        "Kau memang berhak marah padaku.",
                    ),
                ],
                _ => &[
                    (
                        "How long will you hold it against me, {a}?",
                        "Sampai kapan kau mau begini terus, {a}?",
                    ),
                    (
                        "I thought we had put that behind us.",
                        "Kukira soal itu sudah selesai di antara kita.",
                    ),
                ],
            },
            // An embrace has its own words.
            _ if usual => return None,
            Matter::Care if b.body.need_of_care() > 0.12 => {
                let told = crate::body::complaint(
                    society,
                    b,
                    society.lang,
                    p.preview.stance as usize + society.day as usize,
                )?;
                let face = if b.body.pain() > b.body.ill() {
                    "[pain]"
                } else {
                    "[tired]"
                };
                return Some(Spoken {
                    reading: None,
                    reply: format!("{face} {told}"),
                    gesture: String::new(),
                    body: Vec::new(),
                });
            }
            Matter::Care => &[
                (
                    "I'm all right... no. [cry] No, I am not.",
                    "Aku tidak apa-apa... tidak. [cry] Aku tidak baik-baik saja.",
                ),
                (
                    "It has been too much lately, {a}. Thank you for asking.",
                    "Belakangan ini rasanya berat, {a}. Terima kasih sudah bertanya.",
                ),
                (
                    "I hardly sleep, {a}.",
                    "Aku susah tidur belakangan ini, {a}.",
                ),
            ],
            Matter::Greeting if sore => &[
                ("[cold] What do you want?", "[cold] Ada perlu apa?"),
                ("[cold] Hm.", "[cold] Hm."),
            ],
            Matter::Greeting if cool && close => &[
                (
                    "[worried] {a}... are you angry with me?",
                    "[worried] {a}... kau marah padaku?",
                ),
                (
                    "[sad] No smile for me today, {a}?",
                    "[sad] Tidak ada senyum untukku hari ini, {a}?",
                ),
            ],
            Matter::Greeting if cool => &[
                ("[calm] Good day to you too.", "[calm] Halo juga, {a}."),
                ("[doubt] What have I done?", "[doubt] Aku salah apa?"),
            ],
            Matter::Greeting if low => &[
                ("[sad] Oh... {a}. So-so.", "[sad] Eh... {a}. Ya, begitulah."),
                (
                    "[tired] I have been better, {a}.",
                    "[tired] Sedang tidak begitu baik, {a}.",
                ),
            ],
            Matter::Greeting | Matter::Curiosity if meant(&saying.raw).is_some() => {
                meant(&saying.raw)?
            }
            Matter::Greeting if close => &[
                (
                    "[smile] Well enough, {a}. And you?",
                    "[smile] Baik-baik saja, {a}. Kau sendiri?",
                ),
                (
                    "[laugh] Same as ever, {a}. You look well!",
                    "[laugh] Ya, begini-begini saja, {a}. Kau kelihatan segar!",
                ),
                (
                    "[smile] {a}! Good that you came by.",
                    "[smile] {a}! Untung kau lewat sini.",
                ),
            ],
            Matter::Greeting => &[
                (
                    "[calm] Well, {a}. And you?",
                    "[calm] Baik, {a}. Kau sendiri?",
                ),
                (
                    "[nod] Good day to you, {a}.",
                    "[nod] Baik, {a}. Terima kasih.",
                ),
            ],
            Matter::Weather => under_the_sky(society, close),
            Matter::Work if saying.raw.starts_with("[proud]") => {
                if close {
                    &[
                        (
                            "[smile] I am glad to hear it, {a}.",
                            "[smile] Syukurlah kalau begitu, {a}.",
                        ),
                        (
                            "[laugh] Then you can help me tomorrow!",
                            "[laugh] Kalau begitu, besok giliran bantu aku, ya!",
                        ),
                    ]
                } else {
                    &[
                        ("[nod] Good for you, {a}.", "[nod] Syukurlah, {a}."),
                        (
                            "[smile] It shows. You look content.",
                            "[smile] Kelihatan. Wajahmu cerah.",
                        ),
                    ]
                }
            }
            Matter::Work if close => &[
                (
                    "[smile] Sit down for a while, {a}. It won't run away.",
                    "[smile] Duduklah sebentar, {a}. Kerjaan tidak akan lari.",
                ),
                (
                    "[laugh] And you call that work?",
                    "[laugh] Begitu saja sudah mengeluh?",
                ),
                (
                    "[worried] Don't overdo it, {a}. You will fall ill.",
                    "[worried] Jangan dipaksakan, {a}. Nanti kau sakit.",
                ),
            ],
            Matter::Work => &[
                (
                    "[nod] It is the same everywhere.",
                    "[nod] Ya, di mana-mana sama saja.",
                ),
                (
                    "[calm] May it bring something in, {a}.",
                    "[calm] Semoga hasilnya baik, {a}.",
                ),
            ],
            Matter::Curiosity => &[
                (
                    "[curious] True enough. Maybe something interesting will turn up soon.",
                    "[curious] Benar juga. Siapa tahu sebentar lagi ada kabar baru.",
                ),
                (
                    "[laugh] Now you have me curious too, {a}.",
                    "[laugh] Jadi ikut penasaran juga aku, {a}.",
                ),
            ],
            Matter::Topic(_) => &[
                (
                    "[think] Hm. I have never given it much thought, {a}.",
                    "[think] Hm. Aku belum pernah memikirkannya, {a}.",
                ),
                (
                    "[smile] The things you two talk about!",
                    "[smile] Ada-ada saja yang kalian bicarakan!",
                ),
                (
                    "[nod] I would have to hear that for myself.",
                    "[nod] Aku harus dengar sendiri dulu ceritanya.",
                ),
                (
                    "[calm] I know too little of it to say, {a}.",
                    "[calm] Aku kurang paham soal begitu, {a}.",
                ),
            ],
            Matter::Thanks => &[
                (
                    "[smile] It was nothing, {a}.",
                    "[smile] Ah, itu bukan apa-apa, {a}.",
                ),
                (
                    "[shy] Anybody would have done it.",
                    "[shy] Siapa pun pasti begitu juga.",
                ),
            ],
            Matter::Love => &[
                ("[shy] Oh, you...", "[shy] Kau ini..."),
                ("[love] So did I, {a}.", "[love] Aku juga, {a}."),
                (
                    "[smile] Careful, somebody will hear you. [shy] Say it again.",
                    "[smile] Hush, nanti ada yang dengar. [shy] Coba bilang sekali lagi.",
                ),
            ],
            Matter::Goodbye if sore => &[
                ("[cold] Go, then.", "[cold] Ya, pergilah."),
                ("[cold] Good.", "[cold] Baguslah."),
            ],
            Matter::Goodbye if cool && close => &[
                ("[sad] {a}... wait.", "[sad] {a}... tunggu dulu."),
                (
                    "[ashamed] Go safely, all the same.",
                    "[ashamed] Biar begitu, hati-hati di jalan.",
                ),
            ],
            Matter::Goodbye if cool => &[
                ("[calm] As you like.", "[calm] Terserah kau saja."),
                ("[calm] Good day.", "[calm] Ya sudah."),
            ],
            Matter::Goodbye if close => &[
                (
                    "[smile] Take care, {a}.",
                    "[smile] Hati-hati di jalan, {a}.",
                ),
                (
                    "[smile] Come by again, {a}.",
                    "[smile] Nanti mampir lagi, ya, {a}.",
                ),
            ],
            Matter::Goodbye => &[
                ("[nod] Good day, {a}.", "[nod] Mari, {a}."),
                ("[calm] Yes. Good day.", "[calm] Ya. Mari."),
            ],
            // The mind knows what to say to these.
            Matter::Sorry | Matter::News(_) => return None,
        };
        let lang = society.lang;
        let seed = self.line_seed(society);
        let (en, id) = list[index(seed, &[0xA4, society.day as u64], list.len())];
        let mut reply = lang
            .pick(en, id)
            .replace("{a}", &reply::address(society, b, a, lang));
        if let Matter::Words { by, .. } = &saying.matter {
            reply = reply.replace("{p}", &society.name_of(by));
        }
        Some(Spoken {
            reading: None,
            reply,
            gesture: String::new(),
            body: Vec::new(),
        })
    }
}

/// What is said to a greeting or a question that wants an answer of its own.
fn meant(raw: &str) -> Option<&'static [Pair]> {
    const ALL: &[(Pair, &[Pair])] = &[
        (
            ("Out early?", "Mau ke mana?"),
            &[
                (
                    "[calm] Nowhere in particular, {a}.",
                    "[calm] Tidak ke mana-mana, {a}.",
                ),
                (
                    "[smile] Only stretching my legs.",
                    "[smile] Cuma jalan-jalan sebentar.",
                ),
            ],
        ),
        (
            ("Are you well?", "Sehat?"),
            &[
                (
                    "[nod] Well, thank you. And you, {a}?",
                    "[nod] Sehat, syukurlah. Kau sendiri, {a}?",
                ),
                ("[smile] Well enough, {a}.", "[smile] Sehat, {a}."),
            ],
        ),
        (
            ("Where have you been?", "Dari mana saja kau?"),
            &[
                (
                    "[laugh] Here and there, {a}.",
                    "[laugh] Dari sana-sini saja, {a}.",
                ),
                (
                    "[smile] Never far away, {a}.",
                    "[smile] Tidak jauh-jauh, {a}.",
                ),
            ],
        ),
        (
            ("thinking of you", "Baru saja kupikirkan"),
            &[
                (
                    "[laugh] Nothing bad, I hope!",
                    "[laugh] Semoga bukan yang jelek-jelek!",
                ),
                (
                    "[smile] And here I am, {a}.",
                    "[smile] Nah, orangnya datang, {a}.",
                ),
            ],
        ),
        (
            ("There you are", "Akhirnya ketemu"),
            &[
                (
                    "[smile] Did you miss me, {a}?",
                    "[smile] Kangen, ya, {a}?",
                ),
                ("[love] Here I am, {a}.", "[love] Ini aku, {a}."),
            ],
        ),
        (
            ("looking for you", "aku mencarimu"),
            &[
                (
                    "[smile] Now you have found me, {a}.",
                    "[smile] Sekarang sudah ketemu, {a}.",
                ),
                ("[love] So was I, {a}.", "[love] Aku juga, {a}."),
            ],
        ),
        (
            ("Come here a moment", "Sini sebentar"),
            &[
                ("[smile] Yes, {a}?", "[smile] Ya, {a}?"),
                ("[love] I am here, {a}.", "[love] Aku di sini, {a}."),
            ],
        ),
        (
            ("anybody new come by", "orang baru yang lewat"),
            &[
                (
                    "[calm] None that I saw, {a}.",
                    "[calm] Aku tidak lihat, {a}.",
                ),
                (
                    "[think] I was not paying heed, {a}.",
                    "[think] Aku tidak memperhatikan, {a}.",
                ),
            ],
        ),
        (
            ("planning to finish", "menyelesaikan apa"),
            &[
                (
                    "[smile] As much as I can, {a}. No more.",
                    "[smile] Sebisanya saja, {a}.",
                ),
                (
                    "[tired] Only what cannot wait.",
                    "[tired] Yang tidak bisa ditunda saja dulu.",
                ),
            ],
        ),
        (
            ("old stories by the hearth", "bercerita panjang"),
            &[
                (
                    "[smile] They always find one more to tell.",
                    "[smile] Mereka memang tidak pernah kehabisan cerita.",
                ),
                (
                    "[sad] A pity I was not there.",
                    "[sad] Sayang aku tidak ikut mendengar.",
                ),
            ],
        ),
        (
            ("Quiet around here", "terasa sepi"),
            &[
                (
                    "[nod] It is. I do not mind it.",
                    "[nod] Iya. Aku malah suka begini.",
                ),
                (
                    "[calm] They will all be busy, {a}.",
                    "[calm] Mungkin semua sedang sibuk, {a}.",
                ),
            ],
        ),
        (
            ("fine birds", "kawanan burung"),
            &[
                (
                    "[smile] I must have slept through it!",
                    "[smile] Wah, aku pasti masih tidur!",
                ),
                (
                    "[surprised] So many? I would have liked to see that.",
                    "[surprised] Banyak? Aku jadi ingin lihat.",
                ),
            ],
        ),
        (
            ("past the far ridge", "balik bukit"),
            &[
                (
                    "[smile] Now and then, {a}. More hills, I suppose.",
                    "[smile] Kadang-kadang, {a}. Paling-paling bukit lagi.",
                ),
                (
                    "[think] I have enough to do on this side of it.",
                    "[think] Di sisi sini saja urusanku sudah banyak.",
                ),
            ],
        ),
    ];
    let list = ALL
        .iter()
        .find(|((en, id), _)| raw.contains(en) || raw.contains(id));
    list.map(|(_, answers)| *answers)
}

fn hot(p: &Person) -> bool {
    p.has(Disposition::HotTempered) || p.traits.agreeableness < 0.4
}

/// What is said to somebody who tells what a third one said to them. The
/// faces that lead into it come with the feelings of it.
fn hears_words(side: Side, sort: Sort, hot: bool) -> &'static [Pair] {
    match (sort, side) {
        (_, Side::Jilted) if hot => &[(
            "So {p} says such things to you. [cold] Good to know.",
            "Oh, jadi {p} bicara semanis itu padamu. [cold] Baik. Aku jadi tahu.",
        )],
        (_, Side::Jilted) => &[(
            "{p} said that... to you? I see.",
            "{p} bilang begitu... padamu? Begitu, ya.",
        )],
        (Sort::Unwanted, _) => &[
            (
                "Really? [curious] And you, {a}? What do you feel?",
                "Sungguh? [curious] Kau sendiri bagaimana, {a}?",
            ),
            (
                "[think] Tell {p} plainly, {a}. That is the kindest way.",
                "[think] Bilang terus terang saja pada {p}, {a}. Itu yang paling baik.",
            ),
        ],
        (Sort::Cruel, Side::Teller) if hot => &[
            (
                "{p} said that? That goes too far! [sad] Are you all right, {a}?",
                "{p} bilang begitu? Keterlaluan! [sad] Kau tidak apa-apa, {a}?",
            ),
            (
                "Who does {p} think they are? [sad] You did not deserve that, {a}.",
                "Memangnya {p} pikir dia siapa? [sad] Kau tidak pantas diperlakukan begitu, {a}.",
            ),
        ],
        (Sort::Cruel, Side::Teller) => &[
            (
                "{p} said that to you? [worried] Don't keep it to yourself, {a}.",
                "{p} bilang begitu padamu? [worried] Jangan kau simpan sendiri, {a}.",
            ),
            (
                "You did not deserve that, {a}. [worried] I am here.",
                "Kau tidak pantas menerima kata-kata itu, {a}. [worried] Aku di sini.",
            ),
        ],
        (Sort::Cruel, Side::Other) => &[
            (
                "{p}? [worried] Perhaps there is a lot on their mind.",
                "{p}? [worried] Mungkin dia sedang banyak pikiran.",
            ),
            (
                "I know {p}, {a}. It was not meant like that.",
                "Aku kenal {p}, {a}. Dia pasti tidak bermaksud begitu.",
            ),
        ],
        (Sort::Cruel, Side::Neither) => &[
            (
                "Is that so... People say all kinds of things.",
                "Begitu, ya... Orang memang suka bicara sembarangan.",
            ),
            (
                "That is harsh. And what did you do?",
                "Kasar sekali. Lalu kau bagaimana?",
            ),
        ],
        (Sort::Kind, _) => &[
            (
                "Well! I did not know {p} could be so sweet.",
                "Wah. Tidak kusangka {p} bisa semanis itu.",
            ),
            (
                "It shows on your face, {a}.",
                "Pantas wajahmu cerah begitu, {a}.",
            ),
            (
                "So that is why. [laugh] You have been smiling ever since!",
                "Oh, itu sebabnya. [laugh] Dari tadi kau senyum-senyum terus!",
            ),
        ],
    }
}

/// What one says to the other about the weather they both stand in.
fn under_the_sky(society: &Society, close: bool) -> &'static [Pair] {
    use crate::nature::{Hazard, Sky};
    let (r, n) = (&society.rules.nature, &society.nature);
    let s = n.severity(r);
    if s.acute() >= r.shelter_danger {
        &[
            (
                "[worried] Then what are we standing here for? Go home, {a}.",
                "[worried] Lalu kenapa kita masih di luar? Pulanglah, {a}.",
            ),
            (
                "[afraid] I have not slept for listening to it.",
                "[afraid] Semalaman aku tidak bisa tidur mendengarnya.",
            ),
        ]
    } else if s.get(Hazard::Drought) >= 0.15 {
        &[
            (
                "[worried] Our well is low as well.",
                "[worried] Sumur kami juga sudah surut.",
            ),
            (
                "[sad] The old people say it was like this once before.",
                "[sad] Kata orang tua, dulu pernah juga begini.",
            ),
        ]
    } else if matches!(n.now.sky, Sky::Rain | Sky::Storm | Sky::Snow) {
        if close {
            &[
                (
                    "[smile] Come closer, {a}. You are getting wet.",
                    "[smile] Sini, {a}, agak merapat. Kau kebasahan.",
                ),
                (
                    "[cold] It goes right through to the bones.",
                    "[tired] Dinginnya sampai ke tulang.",
                ),
            ]
        } else {
            &[
                (
                    "[nod] Let it fill the wells.",
                    "[nod] Biarlah, supaya sumur-sumur terisi.",
                ),
                (
                    "[calm] It will pass by evening.",
                    "[calm] Nanti sore juga reda.",
                ),
            ]
        }
    } else {
        &[
            (
                "[smile] Yes. Good for drying the washing.",
                "[smile] Iya, enak buat menjemur.",
            ),
            (
                "[calm] May it stay like this for a while.",
                "[calm] Semoga begini terus sampai panen.",
            ),
            (
                "[nod] Yes. On days like this one forgets one's troubles.",
                "[nod] Iya. Hari begini rasanya beban jadi ringan.",
            ),
        ]
    }
}

/// The words `a` cannot keep from `b`, if there are any.
pub fn burden(society: &Society, a: &CharacterId, b: &CharacterId) -> Option<Matter> {
    let (x, y) = (society.get(a)?, society.get(b)?);
    matters(society, x, y, &society.rules.among)
        .into_iter()
        .find(|(m, w)| *w > 0.0 && matches!(m, Matter::Words { .. }))
        .map(|(m, _)| m)
}

/// What is different once `a` has said it to `b`: a burden shared is lighter,
/// and what the player said to one is known to both.
pub fn settles(society: &mut Society, a: &CharacterId, b: &CharacterId, matter: &Matter) {
    let day = society.day;
    let rules = society.rules.among.clone();
    // Record discussed theme tag on both villagers to prevent repetition across chats.
    let theme_tag = match matter {
        Matter::Weather => Some("weather".to_owned()),
        Matter::Work => Some("work".to_owned()),
        Matter::Curiosity => Some("curiosity".to_owned()),
        Matter::Love => Some("love".to_owned()),
        Matter::Care => Some("care".to_owned()),
        Matter::Topic(t) => Some(format!("topic:{}", t.label)),
        _ => None,
    };
    if let Some(tag) = theme_tag {
        if let Some(p) = society.get_mut(a) {
            p.memory.note_theme(&tag);
        }
        if let Some(p) = society.get_mut(b) {
            p.memory.note_theme(&tag);
        }
    }
    match matter {
        Matter::Topic(t) => {
            let player_id = society.player.clone();
            if let Some(p) = society.get_mut(a) {
                p.memory.mark_topic_shared(&t.with, &t.label, b);
            }
            if let Some(p) = society.get_mut(b) {
                p.memory.adopt_shared_topic(a, player_id.as_ref(), day, t);
            }
        }
        Matter::Grudge => {
            // Said is half forgiven, if the other one owns up to it.
            let owned = society.get(b).is_some_and(|p| {
                p.memory
                    .said_by(a)
                    .last()
                    .is_some_and(|s| s.stance == Stance::Uncomfortable)
            });
            if let Some(p) = society.get_mut(a) {
                let keep = if owned { 0.75 } else { 1.0 };
                p.bond(b).resentment *= keep;
                for g in p
                    .grievances
                    .iter_mut()
                    .filter(|g| g.against == *b && g.open())
                {
                    g.intensity *= keep;
                }
                p.affect
                    .calm(Emotion::Anger, if owned { 0.6 } else { 0.95 });
            }
        }
        Matter::Thanks => {
            if let Some(p) = society.get_mut(a) {
                p.bond(b).obligation *= 0.4;
            }
        }
        Matter::Sorry => {
            if let Some(p) = society.get_mut(a) {
                p.affect.calm(Emotion::Guilt, 0.6);
            }
        }
        Matter::Words { by, said } => {
            let (Some(teller), Some(listener)) = (society.get(a), society.get(b)) else {
                return;
            };
            let side = sides(listener, a, by, said);
            let (close, trust) = (
                near(listener, a),
                listener.bonds.get(a).map_or(0.4, |x| x.trust()),
            );
            let (from, name) = (teller.name.clone(), society.name_of(by));
            let sort = sort(said);
            if let Some(p) = society.get_mut(a) {
                let own = p.memory.said.get_mut(by).into_iter().flatten();
                for s in own.filter(|s| crate::memory::same_words(&s.words, &said.words)) {
                    s.told.push(b.clone());
                    // Told to somebody who understands, it weighs less.
                    if side == Side::Teller {
                        s.live *= rules.relief;
                    }
                }
                if sort == Sort::Cruel && side == Side::Teller {
                    p.affect.calm(Emotion::Sadness, 0.8);
                    p.affect.calm(Emotion::Anger, 0.85);
                }
            }
            let strength = weight(said) * trust * rules.hearsay;
            let Some(p) = society.get_mut(b) else { return };
            let bond = p.bond(by);
            match (sort, side) {
                (_, Side::Jilted) => {
                    // It is not how it was taken that counts, but that it was
                    // said.
                    let blow = 2.0 * strength.max(rules.tell_love * trust * rules.hearsay);
                    push(&mut bond.affection, -blow, -1.0, 1.0);
                    push(&mut bond.resentment, blow, 0.0, 1.0);
                    p.affect.feel(Emotion::Jealousy, 0.35);
                    p.affect.feel(Emotion::Sadness, 0.2);
                }
                (Sort::Cruel, Side::Teller) => {
                    push(&mut bond.affection, -strength * (0.4 + close), -1.0, 1.0);
                    push(&mut bond.respect, -strength, -1.0, 1.0);
                    push(&mut bond.resentment, 0.6 * strength * close, 0.0, 1.0);
                    p.affect.feel(Emotion::Anger, 0.1 * close);
                }
                (Sort::Cruel, _) => push(&mut bond.affection, -0.3 * strength, -1.0, 1.0),
                (Sort::Unwanted, _) => {}
                (Sort::Kind, _) => {
                    push(&mut bond.affection, 0.4 * strength, -1.0, 1.0);
                    push(&mut bond.respect, 0.4 * strength, -1.0, 1.0);
                }
            }
            let words = said.quote();
            p.think(
                day,
                format!("{name} said to {from}: \"{words}\"."),
                format!("{name} bilang pada {from}: \"{words}\"."),
            );
            p.memory.hears_of(Hearsay {
                from: a.clone(),
                by: by.clone(),
                words,
                felt: said.felt,
                sweet: romantic(said),
                day,
                // Only what concerns them is worth asking about.
                asked: !(side == Side::Jilted || sort == Sort::Cruel && side == Side::Teller),
            });
        }
        _ => {}
    }
}

/// How likely the two stop to talk when they come across each other, and for
/// how many matters, `[0, 1]` and from 1.
pub fn inclined(society: &Society, a: &CharacterId, b: &CharacterId) -> Option<(f32, usize)> {
    let (x, y) = (society.get(a)?, society.get(b)?);
    if !x.alive() || !y.alive() {
        return None;
    }
    let r = &society.rules.among;
    let social = 0.5 * (x.traits.extraversion + y.traits.extraversion);
    let close = 0.5 * (near(x, b) + near(y, a));
    let pressing = [(x, y), (y, x)]
        .into_iter()
        .flat_map(|(p, q)| matters(society, p, q, r))
        .map(|(_, w)| w)
        .fold(0.0, f32::max);
    let k = clamp01(0.15 + 0.35 * social + 0.35 * close + 0.3 * pressing);
    Some((
        k,
        1 + usize::from(social + close > 0.9) + usize::from(pressing > 0.8),
    ))
}

/// Two who love each other may go a little way hand in hand once they have
/// talked; `a` holds out the hand. Tells how warmly they go, `[0, 1]`, and for
/// how many seconds of play. Both of them remember it.
pub fn strolls(
    society: &mut Society,
    a: &CharacterId,
    b: &CharacterId,
    seed: u64,
) -> Option<(f32, f32)> {
    let (x, y) = (society.get(a)?, society.get(b)?);
    if !lovers(x, b) || !lovers(y, a) {
        return None;
    }
    let rules = &society.rules.among;
    let warm = near(x, b).min(near(y, a));
    if roll(seed, &[0xA7]) >= rules.stroll * warm {
        return None;
    }
    let wish = wishes(society, x, y, Touch::HandInHand)?;
    let times = y.memory.touched(a, Touch::HandInHand, society.day);
    let welcome = touch::welcome(society, y, x, wish, times, 0.2);
    if matches!(welcome, touch::Welcome::Refused(_)) {
        return None;
    }
    let seconds = rules.stroll_seconds * (0.7 + 0.6 * roll(seed, &[0xA8]));
    let (day, budget) = (society.day, rules.keep_lines);
    for (own, other) in [(a, b), (b, a)] {
        let Some(p) = society.get_mut(own) else {
            continue;
        };
        p.memory.hear(
            other,
            Said {
                day,
                first: None,
                times: 1,
                words: String::new(),
                act: Act::SmallTalk,
                stance: Stance::Warm,
                felt: 0.12 * warm,
                live: 0.0,
                touch: Some(Touch::HandInHand),
                denied: false,
                told: Vec::new(),
            },
        );
        p.memory.keep_lines(other, budget);
        push(&mut p.bond(other).affection, 0.004, -1.0, 1.0);
    }
    Some((warm, seconds))
}

/// What another villager has told the listener that the player said, and what
/// they want to hear from the player about it.
pub(super) fn wonders<'a>(
    society: &Society,
    npc: &'a Person,
    player: &CharacterId,
) -> Option<&'a Hearsay> {
    let rules = &society.rules.among;
    npc.memory
        .hearsay
        .iter()
        .filter(|h| h.by == *player && !h.asked && society.day - h.day <= rules.ask_days)
        .max_by(|x, y| x.felt.abs().total_cmp(&y.felt.abs()))
}

/// The attitude they ask about it with.
pub(super) fn attitude(npc: &Person, h: &Hearsay) -> Stance {
    let lie = h.from == npc.id;
    if (h.sweet || lie) && npc.traits.emotionality > 0.45 {
        Stance::Hurt
    } else if lie && h.felt < -0.5 {
        Stance::Angry
    } else if npc.has(Disposition::HotTempered) || h.sweet || lie {
        Stance::Confronting
    } else {
        Stance::Inquiring
    }
}

/// For the voice: what they ask the player about, and how.
pub(super) fn accusation(society: &Society, npc: &Person, h: &Hearsay) -> String {
    let words = &h.words;
    if h.from == npc.id {
        return format!(
            "The player told them \"{words}\". They ran to see, and it was a lie about somebody they \
             love. They confront the player with it now, quoting the words, and ask why."
        );
    }
    let from = society.name_of(&h.from);
    format!(
        "{from} has told them that the player said to {from}: \"{words}\". It has been on their mind: \
         they ask the player about it now, naming {from} and quoting the words."
    )
}

/// How they ask about it.
pub(super) fn asks(
    h: &Hearsay,
    npc: &Person,
    teller: &str,
    addr: &str,
    lang: Lang,
    seed: u64,
) -> String {
    let list: &[Pair] = if h.from == npc.id {
        &[
            (
                "You told me, \"{w}\" I ran until I could not breathe, and nothing had happened. Why, {a}?",
                "Kau bilang, \"{w}\" Aku lari sampai kehabisan napas, dan ternyata tidak terjadi apa-apa. Kenapa, {a}?",
            ),
            (
                "You looked me in the eye and said, \"{w}\" And it was a lie. How could you, {a}?",
                "Kau menatap mataku dan bilang, \"{w}\" Ternyata bohong. Kenapa kau tega, {a}?",
            ),
        ]
    } else if h.sweet {
        &[
            (
                "{t} tells me you said to them, \"{w}\". Is that true, {a}?",
                "{t} cerita padaku, kau bilang padanya, \"{w}\". Benar begitu, {a}?",
            ),
            (
                "So you say \"{w}\" to {t}. And to me?",
                "Jadi kau bilang \"{w}\" pada {t}. Lalu aku kau anggap apa?",
            ),
        ]
    } else {
        &[
            (
                "{t} tells me you said, \"{w}\". Why would you say that, {a}?",
                "{t} cerita, kau bilang padanya, \"{w}\". Kenapa kau bicara begitu, {a}?",
            ),
            (
                "Is it true you said \"{w}\" to {t}? They were crying.",
                "Benar kau bilang \"{w}\" pada {t}? Dia sampai sedih, tahu.",
            ),
        ]
    };
    let (en, id) = list[index(seed, &[0xA5], list.len())];
    lang.pick(en, id)
        .replace("{t}", teller)
        .replace("{w}", &h.words)
        .replace("{a}", addr)
}

/// For the voice: what they have been told the player said.
pub(super) fn told(society: &Society, npc: &Person, player: &CharacterId) -> Vec<String> {
    let mut all: Vec<&Hearsay> = npc
        .memory
        .hearsay
        .iter()
        .filter(|h| h.by == *player)
        .collect();
    all.sort_by(|x, y| y.felt.abs().total_cmp(&x.felt.abs()));
    all.into_iter()
        .take(2)
        .map(|h| {
            if h.from == npc.id {
                return format!(
                    "The player told them \"{}\" ({}). They went and saw: it was a lie, about \
                     somebody they love. It hurt them badly.",
                    h.words,
                    ago(Some(society.day - h.day), Lang::En)
                );
            }
            format!(
                "{} told them that the player said to {}: \"{}\" ({}).",
                society.name_of(&h.from),
                society.name_of(&h.from),
                h.words,
                ago(Some(society.day - h.day), Lang::En)
            )
        })
        .collect()
}
