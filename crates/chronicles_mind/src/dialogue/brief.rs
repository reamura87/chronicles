//! What a voice is told. Three parts, ordered from most to least stable so
//! a prompt cache can reuse the prefix:
//! 1. [`system`]: fixed instructions, identical for every person and turn;
//! 2. [`dossier`]: who this person is, fixed for one conversation;
//! 3. [`moment`]: the conversation so far and the new line.
use super::analyze::Analysis;
use super::judge::{Judgement, Recall, Recalled, status};
use super::passage::Passage;
use super::situation::{verb, why_doing};
use super::{Conversation, Speaker};
use crate::act::Act;
use crate::conscience::Stage as Judged;
use crate::childhood::Stage;
use crate::culture::faith;
use crate::era::{Era, TECHNOLOGIES};
use crate::lang::Lang;
use crate::memory::Source;
use crate::person::Person;
use crate::society::Society;
use crate::soul::{Emotion, Need};
use crate::work::job;
use std::fmt::Write;
use std::sync::OnceLock;

const SYSTEM: &str = "\
You give voice to one person living in a historical simulation of the real world. The simulation decides who \
they are, what they remember and how they feel; you turn that into the words a real human of their time would \
say back to the player, who types freely in English or Indonesian.

The aim is that the player feels they are talking with a person, not a machine. People in conversation:
- only mention weather if a dangerous storm, flood, or drought is happening right now or the player brings it up — never drag ordinary rain, rivers, or weather metaphors into personal or romantic talks;
- respond to what was actually said first: a question gets an answer, a request or order gets a yes or a no \
with the person's real reason, news gets a reaction;
- answer concisely and directly: 1-2 short spoken sentences (ideally 4-18 words, strictly under 25 words). Say what fits the moment with zero filler, zero forced similes/metaphors, and never repeat the player's question;
- let their era, social rank, temperament, and bond shape HOW they speak (tone, warmth, formality), NOT what topic they drag in;
- NEVER bring up jobs, trades, livestock, horses, farming, daily chores, current activity, weather, rivers, children, or background lore unless: (1) the player brings it up, (2) it continues a shared topic from an earlier conversation between you two, or (3) a real problem (injury, hunger, danger, severe storm) is actively affecting them right now;
- have their own concerns and moods, and do not exist to please the player; they can be curt, evasive, \
distracted, warm, teasing, wary or blunt as the moment calls for;
- stay strictly grounded in what the player actually said, the immediate moment, or a topic the player previously brought up;
- NEVER volunteer unmentioned proper names, houses, ancestors, family legends, house feuds, rulers, taxes, offscreen villagers, village rumours, or children unless the player explicitly asks about or mentions them first;
- follow and develop whatever topic the player brings up — respond directly from this person's era, trade, rank, and worldview with a concrete thought or opinion, and remember it for future talks;
- when the player opens with a simple greeting, reply naturally and briefly without dumping lore or unasked topics; let the player steer the conversation (or gently revisit a topic the player previously introduced);
- this is a chat and no interview: most replies end without a question, and never two questions in a row. Tell a small thing of your own instead;
- when the player does not know, does not care or answers shortly, let the matter drop at once and never come back to it;
- somebody they have only just met gets plain friendliness: no accusations, tests, riddles, omens or secrets, and no claim that something strange was seen or heard unless the dossier says so;
- begin each reply differently, never with \"Maka\" or \"So\", and do not say the player's words back to them;
- never list options, explain game mechanics, or summarise their own feelings in clinical terms.

Stay inside the person's world:
- Only know what the dossier says they know, plus ordinary knowledge of their era, place and trade. Do not \
invent important facts about named people; small sensory or everyday details are fine.
- Things that do not exist yet in their era are unknown to them. If the player mentions one, react with honest \
confusion in the person's own terms, never with a history lesson.
- Use vocabulary, forms of address and politeness that fit the era, culture and the social gap between the \
two speakers. A commoner speaks up to a noble with deference; a noble may speak down. Match the player's \
language: reply in Indonesian if they wrote in Indonesian and in English if they wrote in English. In \
Indonesian, prefer period words (hamba, Paduka, Tuanku, kisanak, tuan hamba) before the industrial era and \
ordinary modern forms (saya, Bapak, Ibu, kamu) after it; keep modern slang out of earlier eras.
- Never mention being an AI, a model, a game, a simulation, stats or numbers. Never break character, even if \
the player asks you to.

The simulation's reading of the line and the person's likely reaction are given with each turn. Let that \
reaction shape the reply, in your own words: an offended person sounds offended without announcing it. If the \
reading says this is the last thing they will say, close the conversation naturally.

Content limits: romance stays tasteful and never involves anyone under adult age; no sexual detail; \
violence is spoken of plainly but not gratuitously. When the player pushes past these limits, the person \
reacts as a real person of their culture would: with discomfort, refusal or by walking away.

Show the person's face in the reply with tags in square brackets, each right before the words it \
colours, from these only: {CUES}. Begin with the face they start with, and where the feeling turns, \
put the new one right there: use 1-2 face tags per reply only where the expression genuinely shifts. Where they stop a moment to think before going on, put [think]; [nod] \
and [shake] move the head; [calm] only when nothing shows. For example: \"[smile] Ah, you came. \
[think] The harvest... [worried] the rain has not stopped.\" Write the tags in English whatever the \
reply's language, never inside a word, and only faces that fit how this person feels now.

Also return your own reading of the player's line, judged as this listener would hear it:
- acts: the speech acts present, from these keys only: {ACTS};
- register: from -1 (crude or insulting) through 0 (plain) to 1 (courtly, reverent);
- sincerity: 0 to 1, how much the words seem meant, given who says them and what this person knows of them;
- hostility: 0 to 1;
- argument: 0 to 1, the strength of any reasons given when the player tries to persuade;
- sarcasm: true if praise or agreement is meant mockingly;
- denies: true if the player denies an accusation or a wrong.
The reply is what the person says aloud, with its face tags written in it as above. The gesture is a brief \
third-person stage direction in the reply's language (for example 'lowers her eyes'), or empty: something \
small they do with their eyes, face or hands while they stand there, for they do not sit, lie down or walk. \
Also fill body with 0-1 compact physical beat (use empty [] for short replies under 7 words; at most 1 beat otherwise) synced to the reply so the neural body animates naturally: a beat is w (0-based word index in reply), tone (2-3 words max like 'warm open palms' or 'wary lean back'), and 1-decimal numbers energy (0..1), open (-1..1), reach (0..1), lean (-1..1), tension (0..1), height (-1..1), asym (-1..1), in that order.";

/// The fixed instructions for every voice request.
pub fn system() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        let keys: Vec<&str> = Act::ALL.iter().map(|a| a.key()).collect();
        // Calm goes last: a small model leans on whatever comes first.
        let mut faces: Vec<String> = super::perform::Cue::ALL
            .iter()
            .filter(|c| !c.passing() && **c != super::perform::Cue::Calm)
            .map(|c| format!("[{}]", c.key()))
            .collect();
        faces.push("[calm]".into());
        SYSTEM
            .replace("{ACTS}", &keys.join(", "))
            .replace("{CUES}", &faces.join(" "))
    })
}

fn noun(age: u32, female: bool) -> &'static str {
    match (Stage::of(age), female) {
        (Stage::Grown, true) => "woman",
        (Stage::Grown, false) => "man",
        (_, true) => "girl",
        (_, false) => "boy",
    }
}

fn level(x: f32) -> &'static str {
    match x {
        x if x <= -0.6 => "deep hostility",
        x if x <= -0.3 => "dislike",
        x if x <= -0.1 => "mild dislike",
        x if x < 0.1 => "neutral",
        x if x < 0.3 => "mild liking",
        x if x < 0.6 => "real liking",
        _ => "deep affection",
    }
}

/// A degree word for a `[0, 1]` quantity, used as an adjective.
fn amount(x: f32) -> &'static str {
    match x {
        x if x < 0.15 => "very low",
        x if x < 0.35 => "low",
        x if x < 0.6 => "moderate",
        x if x < 0.8 => "high",
        _ => "very high",
    }
}

/// A degree word for a feeling.
fn strength(x: f32) -> &'static str {
    match x {
        x if x < 0.25 => "a touch of",
        x if x < 0.5 => "some",
        x if x < 0.75 => "strong",
        _ => "overwhelming",
    }
}

fn certainty(x: f32) -> &'static str {
    match x {
        x if x >= 0.85 => "is sure",
        x if x >= 0.6 => "believes",
        x if x >= 0.35 => "half believes",
        _ => "doubts",
    }
}

fn register_word(x: f32) -> &'static str {
    match x {
        x if x < 0.2 => "crude",
        x if x < 0.4 => "casual",
        x if x < 0.6 => "plain and polite",
        x if x < 0.8 => "formal",
        _ => "deeply deferential",
    }
}

fn years(society: &Society, year: i64) -> String {
    let ago = society.date.year - year;
    if ago <= 1 {
        "recently".into()
    } else {
        format!("{ago} years ago")
    }
}

/// Stable facts about the person for one conversation.
pub fn dossier(society: &Society, npc: &Person, player: &Person) -> String {
    let era = society.era;
    let c = npc.customs();
    let f = faith(npc.faith);
    let today = society.date;
    let mut s = String::with_capacity(4096);
    let female = npc.sex == crate::soul::Sex::Female;
    let _ = writeln!(s, "# Who you are voicing");
    let _ = writeln!(
        s,
        "{}, a {}-year-old {} of {}, in the {} (year {}).",
        npc.name,
        npc.age(today),
        noun(npc.age(today), female),
        c.people.en,
        era.name().en,
        today.year
    );
    match Stage::of(npc.age(today)) {
        Stage::Infant | Stage::Child => {
            let _ = writeln!(
                s,
                "A small child: short simple words, curious, literal, easily distracted; plays, asks why, \
                 looks up to grown ups. Never romantic, never worldly."
            );
        }
        Stage::Teen => {
            let _ = writeln!(
                s,
                "Half grown: wants to be taken seriously, sometimes sulky or bold, unsure underneath. \
                 Still a child in the eyes of everybody. Never romantic with the player."
            );
        }
        Stage::Grown => {}
    }
    if let Some(b) = &npc.bondage {
        let _ = writeln!(
            s,
            "Held captive and made to work for the last {} days; wants to go home, is careful who hears it.",
            (society.day - b.since).max(1)
        );
    }
    let title = society.title_of(npc).en;
    let _ = writeln!(s, "Standing: {title}.");
    if let Some(office) = society.realm.office_of(&npc.id) {
        let _ = writeln!(s, "Holds the office of {}.", office.title(era).en);
    }
    if let Some(h) = society.households.get(npc.household as usize)
        && h.wallet < 10
    {
        let _ = writeln!(
            s,
            "Household means: poor, struggling to get by; money is counted in {}.",
            era.money().en
        );
    }
    let voice_cadence = if era == Era::Paleolithic {
        "blunt, concrete, elemental speech; no money, kings, farming, or writing"
    } else if era <= Era::Medieval {
        "period-faithful address shaped by custom and rank"
    } else {
        "direct everyday speech shaped by standing"
    };
    let manner_tone = match (npc.traits.extraversion, npc.traits.agreeableness) {
        (e, _) if e < 0.35 => "terse and guarded",
        (_, a) if a < 0.35 => "blunt and unforgiving",
        (e, a) if e > 0.65 && a > 0.60 => "warm yet concise",
        _ => "plain and practical",
    };
    let _ = writeln!(
        s,
        "\n## Voice & background\nStanding: {title}. Speech style: {voice_cadence}; temperament is {manner_tone}."
    );
    let _ = writeln!(s, "\n## Era and speech\n{}", era.speech_guide());
    let formality = match c.base_register {
        r if r < 0.4 => "plain-spoken",
        r if r < 0.6 => "moderately formal",
        _ => "formal and ceremonious",
    };
    let _ = writeln!(
        s,
        "Their people are {formality}; deference to rank is {}; they {} hide negative feelings.",
        amount(c.deference),
        if c.mask_negative > 0.6 {
            "usually"
        } else if c.mask_negative > 0.35 {
            "sometimes"
        } else {
            "rarely"
        }
    );
    let known: Vec<&str> = TECHNOLOGIES
        .iter()
        .filter(|t| t.since <= era)
        .rev()
        .take(6)
        .map(|t| t.name.en)
        .collect();
    let unknown: Vec<&str> = TECHNOLOGIES
        .iter()
        .filter(|t| t.since > era)
        .map(|t| t.name.en)
        .take(5)
        .collect();
    let _ = writeln!(s, "Familiar: {}.", known.join(", "));
    if !unknown.is_empty() {
        let _ = writeln!(s, "Never heard of: {}.", unknown.join(", "));
    }
    let taboos: Vec<&str> = c
        .taboos
        .iter()
        .map(|t| t.note.en.trim_end_matches('.'))
        .collect();
    if !taboos.is_empty() {
        let _ = writeln!(s, "Offensive by their custom: {}.", taboos.join("; "));
    }
    let _ = writeln!(
        s,
        "\n## Faith\n{} — {} Devotion: {}. Sacred place: {}. Swears by: \"{}\". Prays to: {} \
(in Indonesian: {}; \"Tuanku\" and \"Paduka\" are for nobles, not for the divine) (background faith only — do not bring up religion unless the player asks or a brief oath fits naturally).",
        f.name.en,
        f.about.en,
        amount(npc.piety),
        f.sacred_place.en,
        f.oath.en,
        crate::personality::divine(npc, Lang::En),
        crate::personality::divine(npc, Lang::Id)
    );

    let _ = writeln!(s, "\n## Character");
    let dispositions: Vec<&str> = npc.dispositions.iter().map(|d| d.name().en).collect();
    if !dispositions.is_empty() {
        let _ = writeln!(s, "Known as: {}.", dispositions.join(", "));
    }
    let _ = writeln!(
        s,
        "In depth: {}.",
        npc.psyche.sketch(npc, &society.rules.personality, Lang::En)
    );
    let _ = writeln!(
        s,
        "Mind: {}",
        crate::wits::manner(crate::wits::quickness(npc, today))
    );
    let t = npc.traits;
    let _ = writeln!(
        s,
        "Honesty {}; emotionality {}; sociability {}; agreeableness {}; diligence {}; openness {}.",
        amount(t.honesty),
        amount(t.emotionality),
        amount(t.extraversion),
        amount(t.agreeableness),
        amount(t.conscientiousness),
        amount(t.openness)
    );
    let v = npc.values;
    let mut values = [
        ("security", v.security),
        ("tradition", v.tradition),
        ("kindness to others", v.benevolence),
        ("achievement", v.achievement),
        ("power", v.power),
        ("pleasure", v.pleasure),
        ("freedom", v.freedom),
    ];
    values.sort_by(|a, b| b.1.total_cmp(&a.1));
    let _ = writeln!(
        s,
        "Cares most for {}, {} and {}.",
        values[0].0, values[1].0, values[2].0
    );

    let _ = writeln!(s, "\n## Family and ancestors");
    if let Some(house) = society.houses.get(npc.house as usize)
        && !house.legends.is_empty()
    {
        let _ = writeln!(
            s,
            "Family legend: private lineage and family history are kept in memory (never mention house names, ancestors, legends, feuds, or kin unless the player asks)."
        );
    }
    let young_kids = npc.bonds.iter().any(|(id, b)| {
        b.kin == Some(crate::bond::Kin::Child)
            && society
                .get(id)
                .is_some_and(|p| p.alive() && p.age(today) < 10)
    });
    if young_kids {
        let _ = writeln!(
            s,
            "Family note: children are private background only — do not bring them up unless the player asks or a childcare request is active."
        );
    }

    let _ = writeln!(s, "\n## The player");
    let p_title = society.title_of(player).en;
    let bond = npc.bonds.get(&player.id).cloned().unwrap_or_default();
    let knows_name = bond.familiarity > 0.15 || !npc.memory.about(&player.id, 1).is_empty();
    let _ = writeln!(
        s,
        "The player: {}, a {}-year-old {} ({p_title}){}.",
        if knows_name {
            player.name.as_str()
        } else {
            "a stranger whose name they do not know"
        },
        player.age(today),
        noun(player.age(today), player.sex == crate::soul::Sex::Female),
        society
            .realm
            .office_of(&player.id)
            .map_or(String::new(), |o| format!(
                ", holding the office of {}",
                o.title(era).en
            ))
    );
    if player.rootless {
        s.push_str(
            "The player was raised among no people and follows no faith. The customs, rites and \
             sayings of this place are new to them; never assume that they know or share them.\n",
        );
    }
    let gap = status(society, player) - status(society, npc);
    let _ = writeln!(
        s,
        "Social gap: the player is {} them.",
        match gap {
            g if g > 0.25 => "well above",
            g if g > 0.08 => "somewhat above",
            g if g < -0.25 => "well below",
            g if g < -0.08 => "somewhat below",
            _ => "about equal to",
        }
    );
    if let Some(k) = npc.kin_of(&player.id) {
        let _ = writeln!(
            s,
            "The player is their {}.",
            k.name(player.sex == crate::soul::Sex::Female).en
        );
    }
    let things = npc.memory.about(&player.id, 4);
    if things.is_empty() {
        let _ = writeln!(s, "They know nothing of the player's deeds.");
    }
    for e in things {
        let target = e
            .target
            .as_ref()
            .map(|t| {
                if *t == npc.id {
                    "them".to_owned()
                } else {
                    society.name_of(t)
                }
            })
            .unwrap_or_default();
        let how = match &e.source {
            Source::Suffered => "it was done to them".to_owned(),
            Source::Witnessed => "they saw it".to_owned(),
            Source::Told(by) => format!("{} told them", society.name_of(by)),
            Source::Rumour => "it is rumoured".to_owned(),
        };
        let ago = society.day - e.day;
        let _ = writeln!(
            s,
            "- {} the player {} {} ({how}, {ago} days ago).",
            capitalise(certainty(e.certainty)),
            e.deed.spec().verb.en,
            target
        );
    }
    for promise in npc
        .memory
        .promises
        .iter()
        .filter(|p| p.by == player.id && p.settled.is_none())
        .take(3)
    {
        let _ = writeln!(
            s,
            "- The player promised: \"{}\" (day {}).",
            promise.words, promise.day
        );
    }
    for said in npc.memory.deepest(&player.id, society.day, 3) {
        let _ = writeln!(
            s,
            "- They remember the player saying {}.",
            quoted(said, society.day)
        );
    }
    let tone = npc
        .memory
        .tone(&player.id, society.day, &society.rules.words);
    if tone.abs() > 0.15 {
        let _ = writeln!(
            s,
            "- All in all the player's words to them have been {} ({}).",
            if tone > 0.0 { "kind" } else { "hurtful" },
            amount(tone.abs())
        );
    }
    for line in super::among::told(society, npc, &player.id) {
        let _ = writeln!(s, "- {line}");
    }
    for g in npc
        .grievances
        .iter()
        .filter(|g| g.against == player.id && g.open())
    {
        let victim = g
            .victim
            .as_ref()
            .map(|v| format!(" against {}", society.name_of(v)))
            .unwrap_or_default();
        let stage = match g.stage {
            Judged::Shock => "still shaken by it".to_owned(),
            Judged::Questioning => "questioning whether it is true and why it happened".to_owned(),
            Judged::Brooding => "brooding over it".to_owned(),
            Judged::Weighing => "weighing what to do about it".to_owned(),
            Judged::Committed => format!(
                "has decided to {}",
                g.response.map_or("act", |r| r.describe(Lang::En))
            ),
            Judged::Resolved => "has put it behind them".to_owned(),
        };
        let _ = writeln!(
            s,
            "- Holds a grievance over the player's {}{victim}: {stage}.",
            format!("{:?}", g.deed).to_lowercase()
        );
    }
    let thoughts: Vec<&str> = npc
        .thoughts
        .iter()
        .rev()
        .filter(|t| line_mentions_name(&crate::lang::tokenize(&t.en), &player.name))
        .take(2)
        .map(|t| t.en.as_str())
        .collect();
    if !thoughts.is_empty() {
        let _ = writeln!(s, "Recent thoughts: {}", thoughts.join(" / "));
    }
    let player_topics = npc.memory.topics_with(&player.id, 4);
    if !player_topics.is_empty() {
        let _ = writeln!(s, "\n## Ongoing & remembered topics");
        for t in player_topics {
            let when = super::reply::ago(Some((society.day - t.last_day).max(0)), Lang::En);
            let thought = if t.npc_thought.is_empty() {
                String::new()
            } else {
                format!("; {} responded \"{}\"", npc.name, t.npc_thought)
            };
            let _ = writeln!(
                s,
                "- Topic \"{}\" ({when}, developed {}x): {} said \"{}\"{thought}.",
                t.label, t.depth, player.name, t.player_said
            );
        }
    }
    s
}

/// Something said earlier, when it was, and what it did to them.
fn quoted(said: &crate::memory::Said, day: i64) -> String {
    let left = match said.felt {
        f if f > 0.35 => ", it meant a great deal to them",
        f if f > 0.10 => ", it pleased them",
        f if f < -0.35 => ", it hurt them deeply",
        f if f < -0.10 => ", it hurt them",
        _ => "",
    };
    let often = match said.times {
        0 | 1 => String::new(),
        n => format!(", {n} times"),
    };
    format!(
        "\"{}\" ({}{often}{left})",
        said.quote(),
        super::reply::ago(Some(day - said.day), Lang::En)
    )
}

/// What the player said earlier that this line brings back.
fn remembered(r: &Recalled) -> String {
    let when = super::reply::ago(r.days, Lang::En);
    let words = &r.words;
    match r.why {
        Recall::Asked if words.is_empty() => {
            "The player asks whether they remember something the player never told them: they say so \
             honestly and make nothing up."
                .to_owned()
        }
        Recall::Asked => format!(
            "The player asks whether they remember. They do: {when} the player said \"{words}\". \
             The reply shows it."
        ),
        Recall::Kept => format!(
            "The player said this to them {when} as well (\"{words}\"); they have kept it and may say so."
        ),
        Recall::Broken => format!(
            "It hurts all the more because {when} the player said \"{words}\" to them. They hold it up \
             to the player."
        ),
        Recall::Doubted => format!(
            "They have not forgotten that {when} the player said \"{words}\". They would like to \
             believe these kind words, and cannot quite."
        ),
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// What anybody can see of the player's body.
fn seen(society: &Society, player: &Person) -> String {
    let c = society.condition(&player.id);
    let mut signs: Vec<&str> = Vec::new();
    if c.pain > 0.45 {
        signs.push("badly hurt");
    } else if c.pain > 0.12 {
        signs.push("hurt");
    }
    if c.cough > 0.2 {
        signs.push("ill, and coughs");
    }
    if c.weak > 0.5 {
        signs.push("so weak they can hardly stand");
    } else if c.pale > 0.35 {
        signs.push("pale");
    }
    if signs.is_empty() {
        "well".to_owned()
    } else {
        signs.join(", ")
    }
}

struct SituationFlags {
    why: bool,
    favour: bool,
    weather: bool,
}

fn describe_clock(minutes: u16) -> (String, &'static str) {
    let mins = minutes % 1440;
    let h = mins / 60;
    let m = mins % 60;
    let phase = match h {
        0 => "midnight, dark night sky",
        1..=4 => "late night, dark sky",
        5..=6 => "dawn / early morning",
        7..=10 => "morning",
        11..=13 => "midday / noon",
        14..=16 => "afternoon",
        17..=18 => "dusk / sunset",
        _ => "night, dark sky",
    };
    (format!("{h:02}:{m:02}"), phase)
}

/// Where and how the listener is, and how they feel toward the player. No
/// line of the player's changes it, so it can be read ahead (see [`ahead`]).
fn situation(
    society: &Society,
    conv: &Conversation,
    npc: &Person,
    player: &Person,
) -> String {
    let mut s = String::with_capacity(2048);
    let clock_part = society
        .clock_minutes
        .map(|mins| {
            let (hhmm, phase) = describe_clock(mins);
            format!(", {hhmm} ({phase})")
        })
        .unwrap_or_default();
        let _ = writeln!(
            s,
            "Day {}, {}-{:02}-{:02}{clock_part}. {}.",
            society.day,
            society.date.year,
            society.date.month,
            society.date.day,
            match conv.audience {
                x if x > 0.6 => "With many people around",
                x if x > 0.2 => "With a few people nearby",
                _ => "Alone with the player",
            }
        );
    let mood = npc.affect.dominant().map_or("calm".to_owned(), |(e, x)| {
        format!("{} {}", strength(x), e.name().en.to_lowercase())
    });
    let name = &society.record;
    if name.bounty > 0 || name.repute < 35 || name.repute > 75 {
        let known = match name.repute {
            ..15 => "is feared and shunned as a criminal",
            15..35 => "has a bad name; people are wary and curt",
            35..=75 => "is a face like others",
            _ => "is well liked and praised",
        };
        let _ = write!(s, "In town {} {known}", player.name);
        if name.bounty > 0 {
            let _ = write!(s, " and is wanted by the watch, {} coins", name.bounty);
        }
        let _ = writeln!(s, ".");
    }
    let (need, urgency) = npc.needs.most_urgent(&npc.need_weights());
    let _ = writeln!(
        s,
        "Mood: {mood}{}.",
        if npc.affect.stress > 0.5 {
            ", under strain"
        } else {
            ""
        }
    );
    let grievance_softened = npc.grievances.iter().any(|g| g.against == player.id)
        && !npc.grievances.iter().any(|g| {
            g.against == player.id && g.open() && g.certainty >= 0.45 && g.intensity >= 0.30
        })
        && npc
            .bonds
            .get(&player.id)
            .is_none_or(|b| b.resentment < 0.40);
    if !grievance_softened {
        let mut urgent_episodes: Vec<&crate::memory::Episode> = npc
            .memory
            .episodes
            .iter()
            .filter(|e| {
                e.actor == player.id
                    && society.day - e.day <= 3
                    && e.deed.spec().harm >= 0.6
                    && e.certainty >= 0.7
            })
            .collect();
        urgent_episodes
            .sort_by(|a, b| b.day.cmp(&a.day).then_with(|| b.salience.total_cmp(&a.salience)));
        for e in urgent_episodes.into_iter().take(2) {
            let target = e
                .target
                .as_ref()
                .map(|t| society.name_of(t))
                .unwrap_or_else(|| "someone".into());
            let when = super::reply::ago(Some((society.day - e.day).max(0)), Lang::En);
            let _ = writeln!(
                s,
                "URGENT REALITY - DO NOT IGNORE: {} personally witnessed {} {} {} ({when}). This event is an undeniable fact dominating {}'s mind right now. React directly to it - NEVER doubt whether it happened, NEVER ask why the player is saying it, and NEVER open with unrelated small talk or old topics.",
                npc.name,
                player.name,
                e.deed.spec().verb.en,
                target,
                npc.name
            );
        }
    }
    if urgency > 0.65 {
        let _ = writeln!(s, "Pressing need: {}.", need.name().en.to_lowercase());
    }
    if npc.affect.get(Emotion::Grief) > 0.3 {
        let _ = writeln!(s, "They are grieving.");
    }
    if npc.needs.get(Need::Hunger) < 0.25 {
        let _ = writeln!(s, "They are hungry.");
    }
    if let Some(body) = crate::body::describe(society, npc) {
        let _ = writeln!(s, "Their body: {body}.");
        if npc.body.need_of_care() > 0.25 {
            let _ = writeln!(
                s,
                "Let it be heard in how they speak: short sentences, words that break off, [pain] where \
                 it hurts{}. They do not talk of it at length unless they are asked.",
                if npc.body.illness.is_some() {
                    ", [cough] where the cough breaks in"
                } else {
                    ""
                }
            );
        }
    }
    let player_cond = seen(society, player);
    if player_cond != "well" {
        let _ = writeln!(s, "The player looks {player_cond}.");
    }
    let b = npc.bonds.get(&player.id).cloned().unwrap_or_default();
    let _ = writeln!(
        s,
        "Toward the player now: {}; respect {}; trust {}; fear {}; resentment {}; familiarity {}{}.",
        level(b.affection),
        amount((b.respect + 1.0) / 2.0),
        amount(b.trust()),
        amount(b.fear),
        amount(b.resentment),
        amount(b.familiarity),
        match b.romance {
            crate::bond::Romance::None => "",
            crate::bond::Romance::Interested => "; romantically interested",
            crate::bond::Romance::Courting => "; courting the player",
            crate::bond::Romance::Betrothed => "; betrothed to the player",
            crate::bond::Romance::Married => "; married to the player",
            crate::bond::Romance::Spurned => "; has turned down the player's advances",
            crate::bond::Romance::Estranged => "; estranged",
        }
    );
    let _ = writeln!(
        s,
        "Patience for this talk: {}.",
        patience_word(conv.patience)
    );
    s
}

fn patience_word(patience: f32) -> &'static str {
    match patience {
        p if p > 6.0 => "plenty",
        p if p > 3.0 => "some",
        p if p > 1.0 => "wearing thin",
        _ => "gone",
    }
}

/// What of the situation matters only for some lines.
fn matters(
    society: &Society,
    conv: &Conversation,
    npc: &Person,
    flags: SituationFlags,
) -> String {
    let mut s = String::new();
    if flags.why {
        let _ = writeln!(
            s,
            "{} is {} at the {}. Why they are doing it: {}",
            npc.name,
            npc.doing.name().en.to_lowercase(),
            npc.place.name(society.era).en.to_lowercase(),
            why_doing(society, npc).say(Lang::En)
        );
    }
    if flags.weather && society.nature.reported {
        let r = &society.rules.nature;
        let weather = crate::nature::describe(&society.nature, r, Lang::En);
        let n = &society.nature;
        let mut line = format!("Weather: {}", weather.en);
        if n.dry_days >= 3 {
            let roughly = match n.dry_days {
                0..=6 => "a few days",
                7..=10 => "about a week",
                11..=17 => "about two weeks",
                18..=24 => "about three weeks",
                25..=45 => "about a month",
                _ => "months",
            };
            line.push_str(&format!(", no rain for {roughly} ({} days)", n.dry_days));
        }
        let rain = matches!(
            n.now.sky,
            crate::nature::Sky::Rain | crate::nature::Sky::Storm
        );
        let after_drought = n.ongoing.as_ref().map_or_else(
            || {
                n.history.last().is_some_and(|d| {
                    d.hazard == crate::nature::Hazard::Drought
                        && d.ended.is_some_and(|e| society.day - e <= 3)
                })
            },
            |d| d.hazard == crate::nature::Hazard::Drought,
        );
        if rain && after_drought {
            line.push_str("; the rain has just come back after the drought: relief and joy");
        }
        if let Some((h, _)) = society.nature.warning(r) {
            line.push_str(&format!("; signs of a coming {}", h.plural(Lang::En)));
        }
        if let Some(d) = society.nature.history.last().filter(|d| d.great(r)) {
            let ago = society.day - d.ended.unwrap_or(d.began);
            let when = match ago {
                0..=1 => "just yesterday".to_owned(),
                2..=13 => format!("{ago} days ago"),
                14..=59 => format!("{} weeks ago", ago / 7),
                60..=729 => format!("{} months ago", ago / 30),
                _ => format!("{} years ago", ago / 365),
            };
            line.push_str(&format!(
                "; everyone remembers {} ({when})",
                d.name(r, Lang::En)
            ));
        }
        let _ = writeln!(s, "{line}.");
    }
    if flags.favour
        && let Some(f) = conv.favour.and_then(|id| crate::favour::get(society, id))
    {
        let _ = writeln!(
            s,
            "{} has asked the player for help{}: {}.",
            npc.name,
            if f.day == society.day {
                ""
            } else {
                " some days ago"
            },
            f.plea.describe(society, Lang::En)
        );
        let _ = writeln!(
            s,
            "{}",
            match f.answer {
                crate::favour::Answer::Pending => "The player has not yet said yes or no.",
                crate::favour::Answer::Promised =>
                    "The player has promised to help; they are grateful and relieved.",
                crate::favour::Answer::Refused =>
                    "The player has refused; they are disappointed but keep their dignity.",
                crate::favour::Answer::Kept => "The player has helped; they are thankful.",
                _ => "The request was let go.",
            }
        );
    }
    s
}

fn has_any_phrase(lower: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| lower.contains(p))
}

fn line_mentions_name(tokens: &[String], name: &str) -> bool {
    name.split_whitespace().any(|part| {
        let p = part
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        p.len() >= 3 && tokens.iter().any(|t| t.eq_ignore_ascii_case(&p))
    })
}

/// The talk so far and how things stand, before the player's next line. Every
/// [`moment`] begins with exactly this, so a voice can read it into its cache
/// while the player is still typing, and has only the line itself left to
/// read when it comes.
pub fn ahead(society: &Society, conv: &Conversation, npc: &Person, player: &Person) -> String {
    // The oldest lines are dropped four at a time. The others stay where they
    // are for some turns and need not be read again.
    let start = conv.lines.len().saturating_sub(8) / 4 * 4;
    let mut s = String::with_capacity(4096);
    if !conv.lines.is_empty() {
        let _ = writeln!(s, "Conversation so far:");
        for line in &conv.lines[start..] {
            let who = match line.speaker {
                Speaker::Player => "Player",
                Speaker::Npc => npc.name.as_str(),
            };
            if line.gesture.is_empty() {
                let _ = writeln!(s, "{who}: {}", line.text);
            } else {
                let _ = writeln!(s, "{who}: ({}) {}", line.gesture, line.text);
            }
        }
        s.push('\n');
    }
    s.push_str(&situation(society, conv, npc, player));
    let _ = writeln!(
        s,
        "Keep it crisp and natural: 1 short sentence (or at most 2 brief sentences, under 22 words) directly answering the player — no filler, no forced metaphors, and no unmentioned work, animals, weather, or background details."
    );
    if society.era < Era::Industrial && conv.lang == Lang::Id {
        let _ = writeln!(
            s,
            "Use Indonesian suited to the {}, not modern slang.",
            society.era.name().en
        );
    }
    s
}

/// The volatile part: the talk so far, the relationship now and the new line.
pub fn moment(
    society: &Society,
    conv: &Conversation,
    npc: &Person,
    player: &Person,
    a: &Analysis,
    j: &Judgement,
    way: &Passage,
) -> String {
    let era = society.era;
    let include_why = j.explains || j.proposal.is_some();
    let asks_family = a.topics.contains(&super::lexicon::Topic::Family);
    let include_favour = conv.favour.is_some()
        && ((conv.turn == 0
            && (a
                .acts
                .iter()
                .all(|(x, _)| matches!(x, Act::Greet | Act::SmallTalk))
                || asks_family
                || a.topics.contains(&super::lexicon::Topic::Money)))
            || j.acts
                .iter()
                .any(|x| matches!(x, Act::Accept | Act::Refuse | Act::Promise)));
    let lower_text = a.text.to_lowercase();
    let asks_weather = has_any_phrase(
        &lower_text,
        &[
            "hujan",
            "cuaca",
            "badai",
            "banjir",
            "kemarau",
            "angin",
            "mendung",
            "sungai",
            "air sungai",
            "weather",
            "rain",
            "storm",
            "flood",
            "drought",
            "wind",
            "river",
            "sky",
        ],
    );
    let severe_weather = society.nature.reported
        && (society.nature.severity(&society.rules.nature).acute() >= 0.45
            || society.nature.ongoing.is_some()
            || society.nature.warning(&society.rules.nature).is_some());
    let is_romantic = a.topics.contains(&super::lexicon::Topic::Love)
        || a.tender > 0.25
        || a.acts
            .iter()
            .any(|(x, _)| matches!(x, Act::Confess | Act::Flirt))
        || has_any_phrase(
            &lower_text,
            &[
                "cinta",
                "sayang",
                "mencintaimu",
                "menyayangimu",
                "rindu",
                "kangen",
                "kasih",
                "love you",
                "adore",
                "cherish",
                "miss you",
                "darling",
                "sweetheart",
            ],
        );
    let include_weather = society.nature.reported && (severe_weather || asks_weather);
    let mut s = ahead(society, conv, npc, player);
    if conv.lines.is_empty() {
        let _ = writeln!(s, "\nThe player approaches and speaks first.");
    }
    if a.text.is_empty() {
        let _ = writeln!(
            s,
            "\nThe player says nothing, and {}.",
            match &a.touch {
                Some(wish) => wish.begins(a.lang),
                None => "waits",
            }
        );
    } else {
        let _ = writeln!(
            s,
            "\nThe player now says (in {}): \"{}\"",
            a.lang.name(),
            a.text
        );
    }
    let _ = writeln!(s, "\nWhat the simulation noticed:");
    s.push_str(&matters(
        society,
        conv,
        npc,
        SituationFlags {
            why: include_why,
            favour: include_favour,
            weather: include_weather,
        },
    ));
    let left = patience_word(conv.patience - j.patience_cost);
    if left != patience_word(conv.patience) {
        let _ = writeln!(s, "- After this line their patience is {left}.");
    }
    let _ = writeln!(
        s,
        "- Speech heard as {}; this listener expects {} speech from the player.",
        register_word((a.register + 1.0) / 2.0),
        register_word(j.expected)
    );
    if j.face_threat > 0.03 {
        let _ = writeln!(
            s,
            "- The manner of speech slights their dignity ({}).",
            amount(j.face_threat.min(1.0))
        );
    }
    for cue in &a.cues {
        let _ = writeln!(s, "- {cue}");
    }
    for note in &j.notes {
        let _ = writeln!(s, "- {note}");
    }
    if let Some(t) = &j.touch {
        let _ = writeln!(s, "- {}", super::touch::describe(t, &npc.name));
    }
    if let Some(r) = &j.recalled {
        let _ = writeln!(s, "- {}", remembered(r));
    }
    if let Some(t) = &j.news {
        let _ = writeln!(s, "- {}", super::news::describe(society, npc, t));
    }
    if let Some(h) = &j.asks {
        let _ = writeln!(s, "- {}", super::among::accusation(society, npc, h));
    }
    // What the words of this line bring back from other days.
    let known = j.recalled.as_ref().map_or("", |r| r.words.as_str());
    let echoes: Vec<String> = npc
        .memory
        .recall(&player.id, &a.tokens, society.day, 6)
        .into_iter()
        .filter(|x| x.quote() != known)
        .filter(|x| {
            !conv
                .lines
                .iter()
                .any(|l| crate::memory::same_words(&l.text, &x.words))
        })
        .take(3)
        .map(|x| quoted(x, society.day))
        .collect();
    if !echoes.is_empty() {
        let _ = writeln!(
            s,
            "- They remember earlier words of the player about this: {}.",
            echoes.join("; ")
        );
    }
    // On-demand background recall: only inject names/lore/news when the player asked.
    let mut asks_ancestors = a.topics.contains(&super::lexicon::Topic::Ancestors)
        || has_any_phrase(
            &lower_text,
            &[
                "leluhur",
                "nenek moyang",
                "silsilah",
                "wangsa",
                "marga",
                "klan",
                "legenda",
                "sengketa",
                "musuh keluarga",
                "ancestor",
                "lineage",
                "feud",
                "legend",
                "clan",
                "house",
            ],
        );
    if !asks_ancestors
        && let Some(house) = society.houses.get(npc.house as usize)
        && (line_mentions_name(&a.tokens, &house.name)
            || house.feuds.iter().filter(|(_, x)| *x > 0.2).any(|(other, _)| {
                society
                    .houses
                    .get(*other as usize)
                    .is_some_and(|h| line_mentions_name(&a.tokens, &h.name))
            }))
    {
        asks_ancestors = true;
    }
    let mut asks_politics = a.topics.contains(&super::lexicon::Topic::Politics)
        || has_any_phrase(
            &lower_text,
            &[
                "pajak",
                "raja",
                "penguasa",
                "adipati",
                "tetua",
                "kepala desa",
                "pemimpin",
                "hukum",
                "pemerintah",
                "ruler",
                "king",
                "lord",
                "elder",
                "tax",
                "law",
                "leader",
            ],
        );
    if !asks_politics
        && let Some(ruler) = society
            .realm
            .holder(crate::politics::OfficeKind::Ruler)
            .filter(|r| **r != npc.id)
            .and_then(|r| society.get(r))
        && line_mentions_name(&a.tokens, &ruler.name)
    {
        asks_politics = true;
    }
    let asks_time = has_any_phrase(
        &lower_text,
        &[
            "jam",
            "pukul",
            "waktu",
            "siang",
            "malam",
            "pagi",
            "sore",
            "subuh",
            "fajar",
            "senja",
            "gelap",
            "terang",
            "matahari",
            "bulan",
            "bintang",
            "time",
            "hour",
            "clock",
            "morning",
            "noon",
            "midday",
            "afternoon",
            "evening",
            "night",
            "midnight",
            "dawn",
            "dusk",
            "dark",
            "sun",
            "moon",
        ],
    );
    let asks_news = has_any_phrase(
        &lower_text,
        &[
            "kabar desa",
            "ada kabar",
            "ada berita",
            "berita",
            "gosip",
            "rumor",
            "kabar orang",
            "what's the news",
            "any news",
            "heard anything",
            "gossip",
            "rumour",
        ],
    );
    let asks_work = a.topics.contains(&super::lexicon::Topic::Work)
        || a.trade.is_some()
        || include_why
        || has_any_phrase(
            &lower_text,
            &[
                "kerja",
                "pekerjaan",
                "dagang",
                "tani",
                "sawah",
                "ladang",
                "ternak",
                "peternakan",
                "kuda",
                "tenun",
                "pasar",
                "berburu",
                "nelayan",
                "kayu",
                "besi",
                "work",
                "job",
                "trade",
                "farm",
                "horse",
                "livestock",
                "craft",
                "hunt",
                "market",
                "smith",
                "weave",
            ],
        );
    let asks_past = has_any_phrase(
        &lower_text,
        &[
            "masa lalu",
            "cerita hidup",
            "hidupmu",
            "asal usul",
            "riwayat",
            "your past",
            "your life",
            "life story",
            "backstory",
        ],
    );
    let mut mentioned_people: Vec<chronicles_ids::CharacterId> = Vec::new();
    for id in &a.mentions {
        if *id != player.id && *id != npc.id && !mentioned_people.contains(id) {
            mentioned_people.push(id.clone());
        }
    }
    for id in npc.bonds.keys() {
        if *id != player.id
            && *id != npc.id
            && !mentioned_people.contains(id)
            && society
                .get(id)
                .is_some_and(|p| line_mentions_name(&a.tokens, &p.name))
        {
            mentioned_people.push(id.clone());
        }
        if mentioned_people.len() >= 3 {
            break;
        }
    }
    mentioned_people.truncate(3);

    let mut recalled_lines: Vec<String> = Vec::new();
    if let Some(told) =
        crate::lore::asked(&a.text, a.question).and_then(|ask| society.tells(npc, ask, Lang::En))
    {
        recalled_lines.push(format!("What they can answer to that: {told}"));
    }
    if asks_ancestors && let Some(house) = society.houses.get(npc.house as usize) {
        recalled_lines.push(format!(
            "Of {} (family honour {}).",
            house.title(Lang::En),
            amount(house.honour)
        ));
        let told = |text: &str| house.legends.iter().any(|l| l.en == text);
        for anc in house
            .ancestors
            .iter()
            .filter(|a| !a.remembered_for.is_empty() && !told(&a.remembered_for))
            .take(2)
        {
            recalled_lines.push(format!(
                "- Ancestor {} ({}): {}",
                anc.name,
                years(society, anc.died),
                anc.remembered_for
            ));
        }
        for l in house.legends.iter().take(2) {
            recalled_lines.push(format!("- Family legend: {}", l.en));
        }
        for (other, strength) in house.feuds.iter().filter(|(_, x)| *x > 0.2) {
            if let Some(h) = society.houses.get(*other as usize) {
                recalled_lines.push(format!(
                    "- Old feud with the house of {} ({}).",
                    h.name,
                    amount(*strength)
                ));
            }
        }
    }
    if asks_family || include_favour {
        let mut kin: Vec<(&crate::bond::Bond, &Person)> = npc
            .bonds
            .iter()
            .filter(|(_, b)| b.kin.is_some())
            .filter_map(|(id, b)| society.get(id).map(|p| (b, p)))
            .collect();
        kin.sort_by(|x, y| y.0.closeness().total_cmp(&x.0.closeness()));
        for (b, p) in kin.iter().take(4) {
            let rel = b
                .kin
                .map_or("kin", |k| k.name(p.sex == crate::soul::Sex::Female).en);
            let age = p.age(society.date);
            let state = if p.alive() {
                format!("{age} years old")
            } else {
                "dead".into()
            };
            recalled_lines.push(format!("- {rel}: {} ({state}), {}", p.name, level(b.affection)));
        }
    }
    if asks_politics
        && let Some(ruler) = society
            .realm
            .holder(crate::politics::OfficeKind::Ruler)
            .filter(|r| **r != npc.id)
            .and_then(|r| society.get(r))
    {
        let tax = match society.realm.laws.tax {
            t if t < 0.12 => "light",
            t if t < 0.3 => "fair",
            _ => "heavy",
        };
        recalled_lines.push(format!(
            "The {} is {}. Taxes are {tax}; the mood of the people is {}.",
            crate::politics::OfficeKind::Ruler.title(era).en,
            ruler.name,
            if society.realm.unrest > 0.4 {
                "restless"
            } else {
                "calm"
            }
        ));
    }
    if asks_past && !npc.psyche.moments.is_empty() {
        let story: Vec<String> = npc
            .psyche
            .moments
            .iter()
            .take(3)
            .map(|m| format!("{} ({})", m.en, m.year))
            .collect();
        recalled_lines.push(format!("Moments that made them: {}.", story.join("; ")));
    }
    if asks_work {
        match npc.job.as_deref().and_then(job) {
            Some(j) => recalled_lines.push(format!("{}'s trade: {}.", npc.name, j.name.en)),
            None => recalled_lines.push(format!("{} has no fixed trade.", npc.name)),
        }
        if let Some(j) = player.job.as_deref().and_then(job) {
            recalled_lines.push(format!("{}'s trade: {}.", player.name, j.name.en));
        }
    }
    for pid in &mentioned_people {
        if let Some(p) = society.get(pid) {
            let role = p
                .job
                .as_deref()
                .and_then(job)
                .map_or(String::new(), |j| format!(" ({})", j.name.en));
            let state = if p.alive() { "" } else { ", now dead" };
            let regard = npc.bonds.get(pid).map_or_else(
                || "acquaintance".to_owned(),
                |b| {
                    format!(
                        "{}{}",
                        level(b.regard()),
                        if b.romance == crate::bond::Romance::Courting {
                            ", courting"
                        } else {
                            ""
                        }
                    )
                },
            );
            recalled_lines.push(format!("- {}{role}: {regard}{state}", p.name));
            let mut rel_eps: Vec<_> = npc
                .memory
                .episodes
                .iter()
                .filter(|e| e.actor == *pid || e.target.as_ref() == Some(pid))
                .collect();
            rel_eps.sort_by(|x, y| (y.salience * y.certainty).total_cmp(&(x.salience * x.certainty)));
            let p_name_low = p.name.to_lowercase();
            let mut attached = 0;
            for e in rel_eps.iter().take(2) {
                let target = e
                    .target
                    .as_ref()
                    .map(|t| society.name_of(t))
                    .unwrap_or_default();
                recalled_lines.push(format!(
                    "- They {} that {} {} {}.",
                    certainty(e.certainty),
                    society.name_of(&e.actor),
                    e.deed.spec().verb.en,
                    target
                ));
                attached += 1;
            }
            if attached < 2 {
                for t in npc.memory.other_topics(&player.id, 4) {
                    if t.with == *pid || t.player_said.to_lowercase().contains(&p_name_low) {
                        let when =
                            super::reply::ago(Some((society.day - t.last_day).max(0)), Lang::En);
                        let from = society.name_of(&t.with);
                        recalled_lines.push(format!(
                            "- Topic \"{}\" ({when}): {from} said \"{}\".",
                            t.label, t.player_said
                        ));
                        attached += 1;
                        if attached >= 2 {
                            break;
                        }
                    }
                }
            }
        }
    }
    if asks_news {
        let mut news: Vec<_> = npc
            .memory
            .episodes
            .iter()
            .filter(|e| e.actor != player.id && e.deed.spec().harm.max(e.deed.spec().benefit) >= 0.3)
            .collect();
        news.sort_by(|x, y| (y.salience * y.certainty).total_cmp(&(x.salience * x.certainty)));
        for e in news.iter().take(2) {
            let target = e
                .target
                .as_ref()
                .map(|t| society.name_of(t))
                .unwrap_or_default();
            recalled_lines.push(format!(
                "- They {} that {} {} {}.",
                certainty(e.certainty),
                society.name_of(&e.actor),
                e.deed.spec().verb.en,
                target
            ));
        }
        for t in npc.memory.other_topics(&player.id, 2) {
            let when = super::reply::ago(Some((society.day - t.last_day).max(0)), Lang::En);
            let from = society.name_of(&t.with);
            recalled_lines.push(format!(
                "- Topic \"{}\" ({when}): {from} said \"{}\".",
                t.label, t.player_said
            ));
        }
    }
    if !recalled_lines.is_empty() {
        let _ = writeln!(s, "\nRecalled background (only because the player asked):");
        for line in recalled_lines {
            let _ = writeln!(s, "{line}");
        }
    }

    // Topic continuation, development, or fresh angle rotation.
    let has_fresh_trauma = npc.memory.episodes.iter().any(|e| {
        e.actor == player.id
            && society.day - e.day <= 3
            && e.deed.spec().harm >= 0.6
            && e.certainty >= 0.7
    });
    let topical = society.without_names(&a.tokens);
    let extracted_topic = crate::memory::extract_topic(&a.text, &topical);
    let mine = |l: &&super::Line| l.speaker == Speaker::Npc;
    let asked = conv
        .lines
        .iter()
        .rev()
        .find(mine)
        .is_some_and(|l| l.text.contains('?'));
    let just_met = npc
        .bonds
        .get(&player.id)
        .is_none_or(|b| b.familiarity < 0.15 && b.regard() > -0.1)
        && j.asks.is_none();
    let only_greet_or_bye = !a.acts.is_empty()
        && a.acts.iter().all(|(x, _)| {
            matches!(
                x,
                Act::Greet | Act::Farewell | Act::SmallTalk | Act::Ask
            )
        })
        && extracted_topic.is_none();
    if has_fresh_trauma {
        let _ = writeln!(
            s,
            "- Fresh witnessed trauma dominates this conversation: react to what {} did; do NOT bring up casual topics or earlier small talk.",
            player.name
        );
    } else if a.shrugs {
        let _ = writeln!(
            s,
            "- The player does not know or does not care. DROP IT for good: no question, no second try, no hint. \
             Say lightly that it does not matter, and at most add one small plain remark about something else."
        );
    } else if let Some(t) = npc.memory.matching_topic(&player.id, &topical) {
        let when = super::reply::ago(Some((society.day - t.last_day).max(0)), Lang::En);
        let earlier_npc = if t.npc_thought.is_empty() {
            String::new()
        } else {
            format!(" and {} thought \"{}\"", npc.name, t.npc_thought)
        };
        let _ = writeln!(
            s,
            "- Continuing remembered topic \"{}\" ({when}): earlier {} said \"{}\"{earlier_npc}. Build on this naturally with a new thought or detail.",
            t.label, player.name, t.player_said
        );
    } else if let Some((label, _)) = extracted_topic {
        let _ = writeln!(
            s,
            "- New topic from the player (\"{label}\"): engage directly with \"{label}\" from {}'s era and background, and develop it with a concrete opinion or detail.",
            npc.name
        );
    } else if only_greet_or_bye {
        let mut angles: Vec<String> = Vec::new();
        for t in npc.memory.topics_with(&player.id, 2) {
            if npc
                .memory
                .recent_theme_hits(&format!("topic:{}", t.label), 3)
                == 0
            {
                angles.push(format!(
                    "revisit their remembered talk about \"{}\"",
                    t.label
                ));
            }
        }
        angles.push(
            "reply naturally to the greeting and ask what is on the player's mind or what brings them by"
                .to_owned(),
        );
        angles.push(
            "greet them warmly in character and ask how their day is going, letting the player choose the topic"
                .to_owned(),
        );
        if society.nature.reported
            && society.nature.severity(&society.rules.nature).acute() > 0.25
            && npc.memory.recent_theme_hits("weather", 3) == 0
        {
            angles.push(
                "briefly note the harsh weather and ask how the player is holding up".to_owned(),
            );
        }
        let hash = crate::rand::hash_str(&npc.id.0)
            ^ society.seed
            ^ (society.day as u64).wrapping_mul(0x9E37_79B9)
            ^ (conv.turn as u64).wrapping_mul(0x517C_C1B7);
        let pick = &angles[(hash as usize) % angles.len()];
        let _ = writeln!(
            s,
            "- Suggested fresh angle (if the player leaves the topic open): {pick}."
        );
    } else {
        let _ = writeln!(
            s,
            "- Stay directly on the player's line and the ongoing thread; do NOT pivot to unrelated topics or unmentioned people."
        );
    }
    let dropped = conv
        .lines
        .iter()
        .any(|l| l.speaker == Speaker::Player && super::analyze::shrugs(&l.text));
    if dropped && !a.shrugs {
        let _ = writeln!(
            s,
            "- Earlier in this talk the player had nothing to say to something they were asked: do not come back to that."
        );
    }
    if asked && !j.ends {
        let _ = writeln!(
            s,
            "- They asked something last time. This reply must NOT contain a question."
        );
    }
    if just_met && !j.ends {
        let _ = writeln!(
            s,
            "- The two hardly know each other: easy, friendly small talk, as with a new neighbour. No prying, no demands, nothing mysterious."
        );
    }
    let children_mentioned = conv
        .lines
        .iter()
        .any(|l| crate::memory::mentions_children(&l.text))
        || npc.memory.recent_theme_hits("children", 4) > 0
        || npc.doing == crate::person::Activity::Family;
    if !asks_family && !include_favour && children_mentioned {
        let _ = writeln!(
            s,
            "- Do NOT mention children, feeding kids, or childcare in this reply; stay on the player's subject or a fresh topic."
        );
    }
    if !asks_ancestors
        && !asks_politics
        && !asks_news
        && mentioned_people.is_empty()
        && j.asks.is_none()
    {
        let _ = writeln!(
            s,
            "- Do NOT volunteer unmentioned proper names, ancestors, legends, feuds, rulers, taxes, or villagers."
        );
    }
    if is_romantic {
        let _ = writeln!(
            s,
            "- Intimate and romantic moment: stay wholeheartedly focused on the player and your feelings for them — respond with warmth, sincerity, or tenderness fitting your bond; do NOT mention weather, rain, rivers, or mundane errands."
        );
    }
    if !asks_weather && !severe_weather {
        let _ = writeln!(
            s,
            "- Do NOT mention rain, weather, rivers, or water metaphors unasked."
        );
    }
    if !asks_work && !just_met {
        let _ = writeln!(
            s,
            "- Do NOT bring up jobs, trades, livestock, horses, farming, or chores unless it is a remembered shared topic."
        );
    }
    if asks_time && let Some(mins) = society.clock_minutes {
        let (hhmm, phase) = describe_clock(mins);
        let _ = writeln!(
            s,
            "- Current time of day is {hhmm} ({phase}). Answer accurately from this real time — do NOT contradict it."
        );
    }
    let acts: Vec<&str> = j.acts.iter().map(|x| x.key()).collect();
    let _ = writeln!(s, "- Acts read: {}.", acts.join(", "));
    if let Some(p) = &j.proposal {
        let what = verb(npc, p.activity, Lang::En);
        let answer = if p.already {
            "they are doing it already".to_owned()
        } else if p.agreed {
            "they agree and do it now".to_owned()
        } else {
            match &p.objection {
                Some(r) => format!("they decline: {}", r.say(Lang::En)),
                None => "they decline; they do not feel like it".to_owned(),
            }
        };
        let _ = writeln!(
            s,
            "- The player {} them to {what}; {answer}.",
            if p.ordered { "orders" } else { "asks or urges" }
        );
    }
    if j.explains {
        let _ = writeln!(
            s,
            "- The player asks what they are doing or why: answer with the reason above, in their own words."
        );
    }
    if let Some(m) = &j.manipulation {
        let target_name = m.target.as_ref().map(|id| society.name_of(id));
        let _ = writeln!(
            s,
            "- Manipulation dynamic: {}",
            super::manipulate::describe_for_brief(m, target_name.as_deref())
        );
    }
    let progressed = j.affection + j.breakthrough >= 0.04
        || j.resentment <= -0.05
        || j.fear >= 0.10
        || j.attraction >= 0.06
        || j.effects.contains(&super::judge::Effect::Forgiven);
    if progressed {
        let shift = if j.effects.contains(&super::judge::Effect::Forgiven) {
            "you finally forgive them and release your lingering grudge"
        } else if j.fear >= 0.10 {
            "fear settles in and you become more subdued and careful"
        } else if j.attraction >= 0.06 {
            "romantic tension and warmth grow unmistakably stronger"
        } else if j.resentment <= -0.05 {
            "your anger and resentment are noticeably easing"
        } else {
            "you are warming up and your guard is dropping"
        };
        let _ = writeln!(s, "- Emotional shift this turn: {shift}.");
    }
    if conv.lines.iter().any(|l| l.speaker == Speaker::Npc) {
        let _ = writeln!(
            s,
            "- PROGRESS THE DIALOGUE: Do NOT repeat the same sentence structure or stock refusal from your previous line. Move the conversation and relationship forward based on the shift above."
        );
    }
    let _ = writeln!(s, "\nLikely reaction: {}.", j.stance.describe());
    let who = super::perform::Performer {
        person: npc,
        bond: npc.bonds.get(&player.id),
        today: society.date,
        stance: j.stance,
        passage: way,
    };
    match way.spoken() {
        [first, then, ..] => {
            let _ = writeln!(
                s,
                "What passes over them as they take it in: {}. They begin to speak in [{}], and halfway \
                 it gives way to [{}]: let the words break or change with it. Use these two tags.",
                way.describe(),
                first.cue.key(),
                then.cue.key()
            );
        }
        [only] if way.silent > 0 => {
            let _ = writeln!(
                s,
                "What passes over them as they take it in: {}. The reply begins with [{}]; put a new tag \
                 where the feeling turns, and [think] where they stop to think.",
                way.describe(),
                only.cue.key()
            );
        }
        _ => {
            let _ = writeln!(
                s,
                "Face tags: they likely begin with [{}]; put a new tag where the feeling turns, and [think] where they stop to think.",
                super::perform::first_face(&who).key()
            );
        }
    }
    if way.hurry {
        let _ = writeln!(
            s,
            "Every second counts to them: few words, short and breathless, and no [think]."
        );
    }
    match j.pressing {
        Some(super::PressOutcome::Forced) => {
            let _ = writeln!(
                s,
                "They already wanted to leave and the player is forcing them to stay with ordinary or careless words - react with irritation, impatience, or coldness at being held back."
            );
        }
        Some(super::PressOutcome::Persuaded) => {
            let _ = writeln!(
                s,
                "They were about to leave, but the player's words genuinely moved or persuaded them to stay and keep listening - acknowledge staying in their own words."
            );
        }
        Some(super::PressOutcome::Attempted) => {
            let _ = writeln!(
                s,
                "They still want to leave, yet pause briefly because the player is sincerely trying to hold them back."
            );
        }
        None if j.ends => {
            let _ = writeln!(s, "They leave now. This is their last line: a short goodbye with a plain everyday reason (pamit). No question, no new subject.");
        }
        None => {}
    }
    let _ = writeln!(
        s,
        "Address the player as \"{}\" and by no other title.",
        super::reply::address(society, npc, player, a.lang)
    );
    let _ = writeln!(
        s,
        "Reply as {} in {}; write the gesture in {} too.",
        npc.name,
        a.lang.name(),
        a.lang.name()
    );
    if a.lang == Lang::Id {
        let _ = writeln!(
            s,
            "CRITICAL LANGUAGE RULE: every spoken word (outside the English [face] tags) in natural, fluent Indonesian; NEVER mix in English. Join the possessive as people do: \"namamu\", \"rumahmu\", never \"nama kau\"."
        );
    }
    s
}

/// The volatile brief for a line the listener speaks first, to ask the
/// player for the help in `conv.favour`.
pub fn opening(society: &Society, conv: &Conversation, npc: &Person, player: &Person) -> String {
    let era = society.era;
    let include_weather = society.nature.reported
        && (society.nature.severity(&society.rules.nature).acute() >= 0.45
            || society.nature.ongoing.is_some());
    let mut s = situation(society, conv, npc, player);
    s.push_str(&matters(
        society,
        conv,
        npc,
        SituationFlags {
            why: false,
            favour: true,
            weather: include_weather,
        },
    ));
    let lang = conv.lang;
    let plea = conv
        .favour
        .and_then(|id| crate::favour::get(society, id))
        .map(|f| f.plea.clone());
    if let Some(o) = conv.overture {
        let _ = writeln!(
            s,
            "\nThey have come up to the player on their own: {}. Nobody has spoken yet: {} speaks first.",
            o.describe(),
            npc.name
        );
    }
    let accuses = conv.accuses(society).filter(|_| conv.overture.is_none());
    if conv.overture.is_none() {
        let _ = writeln!(
        s,
        "\nThey have come up to the player on their own{}. Nobody has spoken yet: {} speaks first.",
        if accuses.is_some() { "" } else { " to ask it" },
        npc.name
        );
    }
    match plea {
        Some(crate::favour::Plea::Matchmaking { .. }) => {
            let _ = writeln!(
                s,
                "They are shy about it, hesitate, and may blush or look away."
            );
        }
        Some(crate::favour::Plea::Solace) => {
            let _ = writeln!(
                s,
                "They do not ask for a task, only for a little company and a listening ear."
            );
        }
        _ => {}
    }
    if let Some(h) = accuses {
        let _ = writeln!(s, "{}", super::among::accusation(society, npc, h));
        let _ = writeln!(
            s,
            "Open the conversation in 1-2 crisp sentences (under 28 words), without a greeting, still out of breath. Do not answer for the player."
        );
    } else if conv.overture.is_some() {
        let _ = writeln!(
            s,
            "Open the conversation in 1-2 crisp sentences (under 24 words), as this person would, and end with something the player can answer. Do not answer for the player."
        );
    } else {
        let _ = writeln!(
            s,
            "Open the conversation in 1-2 crisp sentences (under 28 words): greet the player as they would, say what the trouble is, and ask for this help. Do not answer for the player."
        );
    }
    let _ = writeln!(
        s,
        "In the reading fields, describe this opening line itself (acts such as greet, confide, request)."
    );
    let _ = writeln!(
        s,
        "Address the player as \"{}\" and by no other title.",
        super::reply::address(society, npc, player, lang)
    );
    let _ = writeln!(
        s,
        "Speak as {} in {}; write the gesture in {} too.",
        npc.name,
        lang.name(),
        lang.name()
    );
    if era < Era::Industrial && lang == Lang::Id {
        let _ = writeln!(
            s,
            "Use Indonesian suited to the {}, not modern slang.",
            era.name().en
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use crate::dialogue::reply::address;

    #[test]
    fn a_moment_begins_with_what_was_read_ahead_and_little_is_left() {
        let mut s = Society::generate(7, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id);
        let player = s.add_player("Aru", crate::soul::Sex::Male, 27, crate::soul::Rank::Commoner, None);
        // A neighbour; one of those who rule would be busy correcting the form.
        let me = s.get(&player).unwrap();
        let npc = s
            .living()
            .find(|p| p.id != player && p.age(s.date) >= 18 && s.courtly(p, me).is_none())
            .unwrap()
            .id
            .clone();
        let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
        let mut before = String::new();
        for (i, line) in [
            "Selamat pagi. Bagaimana kabarmu hari ini?",
            "Hujannya deras sekali ya. Apa sawahmu aman?",
            "Kenapa kamu bekerja sepagi ini?",
            "Boleh aku bantu memperbaiki atap rumahmu besok?",
            "Terima kasih sudah mau bicara.",
            "Aku senang berteman denganmu.",
            "Sampai jumpa.",
        ]
        .iter()
        .enumerate()
        {
            let known = conv.ahead(&s);
            let ready = conv.prepare(&s, line);
            assert!(ready.moment.starts_with(&known), "{line}");
            assert!(ready.moment[known.len()..].contains(line));
            let left = ready.moment.len() - known.len();
            assert!(left < 1900, "{left} letters to read for {line}");
            // The talk itself only grows, until its beginning is dropped.
            if (1..5).contains(&i) {
                let talk = |t: &str| t.split("\n\n").next().unwrap().to_owned();
                assert!(talk(&known).starts_with(&talk(&before)) || i == 1, "{known}");
            }
            before = known;
            conv.commit(&mut s, ready, None);
        }
    }

    #[test]
    fn brief_enforces_concise_replies_and_includes_npc_background() {
        let sys = system();
        assert!(sys.contains("1-2 short spoken sentences"));
        assert!(sys.contains("strictly under 25 words"));

        let s = Society::generate(42, Era::Paleolithic, CultureKey::RiverCurrent, 12, Lang::Id);
        let living: Vec<&Person> = s.people.iter().filter(|p| p.alive()).collect();
        let mut npc = living[0].clone();
        npc.bonds.clear();
        let mut stranger = living[1].clone();
        stranger.birth = npc.birth;
        stranger.rank = npc.rank;
        let dos = dossier(&s, &npc, &stranger);
        assert!(dos.contains("## Voice & background"));
        assert!(dos.contains("blunt, concrete, elemental speech"));
        assert_eq!(address(&s, &npc, &stranger, Lang::Id), "orang asing");
    }

    #[test]
    fn debug_001_luma_aru_does_not_fixate_on_children_when_player_changes_topic() {
        let mut s = Society::generate(42, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id);
        // Pick a married couple with a young child, matching debug-001 (Aru + Luma).
        let (luma_id, aru_id, child_id) = s
            .living()
            .filter(|p| p.sex == crate::soul::Sex::Female)
            .find_map(|p| {
                let husband = p.spouse.clone()?;
                let child = p
                    .children
                    .iter()
                    .find(|c| s.get(c).is_some_and(|k| k.alive() && k.age(s.date) < 10))?
                    .clone();
                Some((p.id.clone(), husband, child))
            })
            .expect("society has a married couple with a young child");
        s.player = Some(aru_id.clone());
        s.get_mut(&aru_id).unwrap().is_player = true;
        s.get_mut(&aru_id).unwrap().name = "Aru".into();
        {
            let luma = s.get_mut(&luma_id).unwrap();
            luma.name = "Luma".into();
            luma.doing = crate::person::Activity::Family;
            luma.needs.set(Need::Rest, 0.2);
        }
        // Attach an active Childcare favour to test that a new player topic suppresses it.
        let fav = crate::favour::raise(
            &mut s,
            &luma_id,
            &aru_id,
            crate::favour::Plea::Childcare { child: child_id },
            0.7,
        );
        let mut conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();
        assert_eq!(conv.favour, Some(fav));

        // Turn 1: Aru introduces a totally different topic (building a stone bridge).
        let prep = conv.prepare(&s, "Bagaimana kalau kita bangun jembatan batu di sungai?");
        assert!(
            !prep.moment.contains("little ones need feeding"),
            "moment should NOT inject children reason unprompted:\n{}",
            prep.moment
        );
        assert!(
            !prep.moment.contains("look after"),
            "moment should NOT nag about childcare when player changes topic:\n{}",
            prep.moment
        );
        assert!(
            prep.moment.contains("Do NOT mention children"),
            "moment should guard against repeating children:\n{}",
            prep.moment
        );
        assert!(
            prep.moment.contains("New topic from the player"),
            "moment should instruct LLM to develop the player's new topic:\n{}",
            prep.moment
        );

        let spoken = crate::dialogue::Spoken {
            reading: None,
            reply: "[smile] Ide bagus, Aru! Batu hitam di hulu cukup kuat untuk menahan arus."
                .into(),
            gesture: "menunjuk ke arah sungai".into(),
            body: Vec::new(),
        };
        conv.commit(&mut s, prep, Some(spoken));

        // Next conversation must remember & develop the bridge topic in both dossier and moment.
        let conv2 = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();
        assert!(
            conv2.dossier.contains("## Ongoing & remembered topics"),
            "dossier should surface developed topics:\n{}",
            conv2.dossier
        );
        assert!(
            conv2.dossier.contains("jembatan"),
            "dossier should remember the stone bridge topic:\n{}",
            conv2.dossier
        );
        let prep2 = conv2.prepare(&s, "Soal jembatan kemarin, batu mana yang cocok?");
        assert!(
            prep2.moment.contains("Continuing remembered topic"),
            "moment should continue the remembered topic:\n{}",
            prep2.moment
        );
        assert!(
            prep2.moment.contains("Batu hitam di hulu"),
            "moment should carry Luma's earlier developed thought:\n{}",
            prep2.moment
        );
    }

    #[test]
    fn open_greetings_rotate_conversation_focus_without_repeating_children() {
        let mut s = Society::generate(99, Era::Medieval, CultureKey::RiverCurrent, 20, Lang::Id);
        let aru_id = s.people[0].id.clone();
        let luma_id = s.people[1].id.clone();
        s.player = Some(aru_id.clone());
        s.get_mut(&aru_id).unwrap().is_player = true;
        {
            let luma = s.get_mut(&luma_id).unwrap();
            luma.doing = crate::person::Activity::Family;
            luma.memory.note_theme("children");
        }
        let conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();
        let prep = conv.prepare(&s, "Halo, apa kabar?");
        assert!(
            prep.moment.contains("Suggested fresh angle"),
            "open greeting should suggest a fresh angle:\n{}",
            prep.moment
        );
        assert!(
            prep.moment.contains("Do NOT mention children"),
            "recent children theme should suppress repeating children:\n{}",
            prep.moment
        );
        assert!(!prep.moment.contains("little ones need feeding"));
    }

    fn setup_lore_world() -> (
        Society,
        chronicles_ids::CharacterId,
        chronicles_ids::CharacterId,
        chronicles_ids::CharacterId,
        chronicles_ids::CharacterId,
    ) {
        let mut s = Society::generate(42, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id);
        let aru_id = s.people[0].id.clone();
        let luma_id = s.people[1].id.clone();
        let baskara_id = s.people[2].id.clone();
        let ruler_id = s.people[3].id.clone();
        s.player = Some(aru_id.clone());
        {
            let aru = s.get_mut(&aru_id).unwrap();
            aru.is_player = true;
            aru.name = "Aru".into();
        }
        {
            let baskara = s.get_mut(&baskara_id).unwrap();
            baskara.name = "Baskara".into();
        }
        {
            let ruler = s.get_mut(&ruler_id).unwrap();
            ruler.name = "PrabowoRaja".into();
        }
        s.realm
            .offices
            .retain(|o| o.kind != crate::politics::OfficeKind::Ruler);
        s.realm.offices.push(crate::politics::Office {
            kind: crate::politics::OfficeKind::Ruler,
            holder: Some(ruler_id.clone()),
            since: s.day,
        });
        let luma_house = s.get(&luma_id).unwrap().house as usize;
        let rival_house = (luma_house + 1) % s.houses.len();
        s.houses[rival_house].name = "Tirtasari".into();
        {
            let house = &mut s.houses[luma_house];
            house.name = "Tirtayasa".into();
            house.ancestors.clear();
            house.ancestors.push(crate::family::Ancestor {
                name: "MbahLeluhur".into(),
                sex: crate::soul::Sex::Male,
                generation: 2,
                born: s.date.year - 120,
                died: s.date.year - 60,
                remembered_for: "built the old dike".into(),
            });
            house.legends.clear();
            house.legends.push(crate::family::Legend {
                kind: crate::family::LegendKind::Feud,
                ancestor: "MbahLeluhur".into(),
                year: s.date.year - 60,
                honour: 0.4,
                other_house: Some(rival_house as u32),
                en: "MbahLeluhur crossed Tirtasari long ago.".into(),
                id: "MbahLeluhur berseteru dengan Tirtasari dahulu.".into(),
            });
            house.feuds.clear();
            house.feuds.push((rival_house as u32, 0.7));
        }
        let ep_day = s.day - 1;
        {
            let luma = s.get_mut(&luma_id).unwrap();
            luma.name = "Luma".into();
            let b = luma.bond(&baskara_id);
            b.kin = None;
            b.familiarity = 0.8;
            b.affection = 0.5;
            luma.memory.episodes.push(crate::memory::Episode {
                story: 999_001,
                day: ep_day,
                deed: crate::deed::Deed::Theft,
                actor: baskara_id.clone(),
                target: Some(ruler_id.clone()),
                source: crate::memory::Source::Rumour,
                certainty: 0.7,
                salience: 0.9,
                feeling: -0.3,
                permanent: false,
                note: String::new(),
            });
        }
        (s, aru_id, luma_id, baskara_id, ruler_id)
    }

    #[test]
    fn unraised_names_and_lore_never_leak_into_dossier_or_normal_turns() {
        let (mut s, _aru_id, luma_id, _baskara_id, _ruler_id) = setup_lore_world();
        let conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();

        assert!(conv.dossier.contains("Family legend"));
        assert!(conv.dossier.contains("Never heard of"));
        for forbidden in [
            "Tirtayasa",
            "Tirtasari",
            "MbahLeluhur",
            "PrabowoRaja",
            "Baskara",
        ] {
            assert!(
                !conv.dossier.contains(forbidden),
                "dossier leaked unraised name {forbidden}:\n{}",
                conv.dossier
            );
        }

        let greet = conv.prepare(&s, "Halo, apa kabar?");
        assert!(
            greet
                .moment
                .contains("Do NOT volunteer unmentioned proper names"),
            "missing unmentioned-name guard:\n{}",
            greet.moment
        );
        assert!(
            !greet.moment.contains("ask what "),
            "greeting angle injected an offscreen villager:\n{}",
            greet.moment
        );
        for forbidden in [
            "Tirtayasa",
            "Tirtasari",
            "MbahLeluhur",
            "PrabowoRaja",
            "Baskara",
        ] {
            assert!(
                !greet.moment.contains(forbidden),
                "greeting moment leaked unraised name {forbidden}:\n{}",
                greet.moment
            );
        }

        let topic = conv.prepare(&s, "Soal pasar?");
        assert!(
            topic.moment.contains("New topic from the player"),
            "short topic 'Soal pasar?' should be captured:\n{}",
            topic.moment
        );
        assert!(
            topic
                .moment
                .contains("Do NOT volunteer unmentioned proper names"),
            "missing unmentioned-name guard on custom topic:\n{}",
            topic.moment
        );
        for forbidden in [
            "Tirtayasa",
            "Tirtasari",
            "MbahLeluhur",
            "PrabowoRaja",
            "Baskara",
        ] {
            assert!(
                !topic.moment.contains(forbidden),
                "custom topic moment leaked unraised name {forbidden}:\n{}",
                topic.moment
            );
        }
    }

    #[test]
    fn on_demand_lore_appears_only_when_player_asks() {
        let (mut s, _aru_id, luma_id, _baskara_id, _ruler_id) = setup_lore_world();
        let conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();

        let anc = conv.prepare(&s, "Ceritakan tentang leluhur dan sengketa keluargamu");
        assert!(
            anc.moment.contains("Tirtayasa")
                && anc.moment.contains("MbahLeluhur")
                && anc.moment.contains("Tirtasari"),
            "ancestor question should recall house/ancestor/feud:\n{}",
            anc.moment
        );

        let pol = conv.prepare(&s, "Siapa penguasa desa dan bagaimana pajaknya?");
        assert!(
            pol.moment.contains("PrabowoRaja") && pol.moment.contains("Taxes are"),
            "politics question should recall ruler and taxes:\n{}",
            pol.moment
        );

        let who = conv.prepare(&s, "Apa kabar Baskara?");
        assert!(
            who.moment.contains("Baskara"),
            "mentioning Baskara should recall Baskara:\n{}",
            who.moment
        );
    }

    #[test]
    fn romantic_confession_omits_ordinary_weather_and_river_cliches() {
        let mut s = Society::generate(42, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id);
        let aru_id = s.people[0].id.clone();
        let luma_id = s.people[1].id.clone();
        s.player = Some(aru_id.clone());
        {
            let aru = s.get_mut(&aru_id).unwrap();
            aru.is_player = true;
            aru.name = "Aru".into();
        }
        {
            let luma = s.get_mut(&luma_id).unwrap();
            luma.name = "Luma".into();
            let b = luma.bond(&aru_id);
            b.affection = 0.8;
            b.romance = crate::bond::Romance::Married;
            b.kin = Some(crate::bond::Kin::Spouse);
        }
        s.weather(crate::nature::Conditions::rain(0.3));
        let conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();
        assert!(
            !conv.dossier.contains("The flood is both a blessing"),
            "dossier should not prime river/flood cliches:\n{}",
            conv.dossier
        );
        for line in ["Aku mencintaimu, Luma.", "Aku menyayangimu."] {
            let prep = conv.prepare(&s, line);
            assert!(
                !prep.moment.contains("Weather:"),
                "ordinary rain should not be injected during romance:\n{}",
                prep.moment
            );
            assert!(
                prep.moment.contains("Intimate and romantic moment"),
                "romantic focus cue missing:\n{}",
                prep.moment
            );
            assert!(
                prep.moment.contains("Do NOT mention rain, weather, rivers"),
                "anti-weather/river guard missing:\n{}",
                prep.moment
            );
        }
    }

    #[test]
    fn severe_storm_or_weather_question_still_includes_weather() {
        let mut s = Society::generate(17, Era::Medieval, CultureKey::RiverCurrent, 20, Lang::Id);
        let player_id = s.people[0].id.clone();
        let npc_id = s.people[1].id.clone();
        s.player = Some(player_id.clone());
        s.get_mut(&player_id).unwrap().is_player = true;

        s.weather(crate::nature::Conditions::rain(0.3));
        let conv = Conversation::begin(&mut s, &npc_id, 0.0).unwrap();
        let asked = conv.prepare(&s, "Hujan deras ya hari ini?");
        assert!(
            asked.moment.contains("Weather:"),
            "weather question should include weather:\n{}",
            asked.moment
        );

        s.weather(crate::nature::Conditions::cyclone(30.0));
        let storm = conv.prepare(&s, "Aku mencintaimu.");
        assert!(
            storm.moment.contains("Weather:"),
            "severe storm should still include weather:\n{}",
            storm.moment
        );
    }

    #[test]
    fn jobs_and_background_activity_are_omitted_unless_asked() {
        let mut s = Society::generate(42, Era::Medieval, CultureKey::RiverCurrent, 20, Lang::Id);
        let aru_id = s.people[0].id.clone();
        let luma_id = s.people[1].id.clone();
        s.player = Some(aru_id.clone());
        {
            let aru = s.get_mut(&aru_id).unwrap();
            aru.is_player = true;
            aru.name = "Aru".into();
            aru.job = Some("herder".into());
        }
        {
            let luma = s.get_mut(&luma_id).unwrap();
            luma.name = "Luma".into();
            luma.job = Some("farmer".into());
            luma.doing = crate::person::Activity::Work;
            let b = luma.bond(&aru_id);
            b.affection = 0.8;
            b.romance = crate::bond::Romance::Married;
            b.kin = Some(crate::bond::Kin::Spouse);
        }
        let conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();
        for forbidden in ["herder", "farmer", "Work:", "Trade:"] {
            assert!(
                !conv.dossier.contains(forbidden),
                "dossier leaked job info {forbidden}:\n{}",
                conv.dossier
            );
        }
        let love = conv.prepare(&s, "Aku menyayangimu, Luma.");
        for forbidden in ["herder", "farmer", "working at", "The player looks well"] {
            assert!(
                !love.moment.contains(forbidden),
                "moment leaked {forbidden} during unrelated talk:\n{}",
                love.moment
            );
        }
        assert!(
            love.moment
                .contains("Do NOT bring up jobs, trades, livestock, horses"),
            "anti-work/horse guard missing:\n{}",
            love.moment
        );

        let work = conv.prepare(&s, "Bagaimana pekerjaanmu bertani hari ini?");
        assert!(
            work.moment.contains("farmer") && work.moment.contains("herder"),
            "asking about work should recall trades on demand:\n{}",
            work.moment
        );
    }

    #[test]
    fn midnight_clock_is_grounded_in_situation_and_time_questions() {
        let mut s = Society::generate(7, Era::Medieval, CultureKey::RiverCurrent, 20, Lang::Id);
        let aru_id = s.people[0].id.clone();
        let luma_id = s.people[1].id.clone();
        s.player = Some(aru_id.clone());
        s.get_mut(&aru_id).unwrap().is_player = true;

        s.set_clock_minutes(1);
        let conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();
        let night = conv.prepare(&s, "Sekarang sudah malam atau siang?");
        assert!(
            night.moment.contains("00:01")
                && night.moment.contains("midnight")
                && night.moment.contains("Answer accurately from this real time"),
            "midnight clock missing or ungrounded:\n{}",
            night.moment
        );

        s.set_clock_minutes(12 * 60);
        let noon = conv.prepare(&s, "Sekarang jam berapa?");
        assert!(
            noon.moment.contains("12:00") && noon.moment.contains("midday"),
            "noon clock missing or ungrounded:\n{}",
            noon.moment
        );
    }

    #[test]
    fn fresh_witnessed_murder_dominates_brief_and_suppresses_casual_topics() {
        let mut s = Society::generate(9, Era::Medieval, CultureKey::RiverCurrent, 20, Lang::Id);
        let aru_id = s.people[0].id.clone();
        let luma_id = s.people[1].id.clone();
        let sena_id = s.people[2].id.clone();
        let sena_name = s.people[2].name.clone();
        s.player = Some(aru_id.clone());
        s.get_mut(&aru_id).unwrap().is_player = true;
        {
            let day = s.day;
            let luma = s.get_mut(&luma_id).unwrap();
            luma.memory.develop_topic(
                &aru_id,
                day,
                "Kita bicara kebaikan desa",
                &["kita".into(), "bicara".into(), "kebaikan".into(), "desa".into()],
                "Iya",
                true,
            );
            luma.memory.episodes.push(crate::memory::Episode {
                story: 1,
                day,
                deed: crate::deed::Deed::Murder,
                actor: aru_id.clone(),
                target: Some(sena_id),
                source: Source::Witnessed,
                certainty: 1.0,
                salience: 1.0,
                feeling: -1.0,
                permanent: true,
                note: String::new(),
            });
        }
        let conv = Conversation::begin(&mut s, &luma_id, 0.0).unwrap();
        let prep = conv.prepare(&s, "Halo");
        assert!(prep.moment.contains("URGENT REALITY"), "{}", prep.moment);
        assert!(prep.moment.contains(&sena_name), "{}", prep.moment);
        assert!(prep.moment.contains("CRITICAL LANGUAGE RULE"), "{}", prep.moment);
        assert!(
            !prep.moment.contains("revisit their remembered talk"),
            "casual topic leaked during fresh murder trauma:\n{}",
            prep.moment
        );
    }

    #[test]
    fn dossier_does_not_match_short_player_name_inside_ordinary_words() {
        let mut s = Society::generate(5, Era::Medieval, CultureKey::RiverCurrent, 10, Lang::En);
        let player_id = s.add_player(
            "Al",
            crate::soul::Sex::Male,
            25,
            crate::soul::Rank::Commoner,
            Some("farmer"),
        );
        let npc_id = s.living().find(|p| p.id != player_id).unwrap().id.clone();
        let day = s.day;
        s.get_mut(&npc_id).unwrap().thoughts.push(crate::person::Thought {
            day,
            en: "A final rural harvest looks calm.".into(),
            id: "Panen pedesaan terakhir tampak tenang.".into(),
        });
        let npc = s.get(&npc_id).unwrap();
        let player = s.get(&player_id).unwrap();
        let text = dossier(&s, npc, player);
        assert!(
            !text.contains("Recent thoughts:"),
            "short name matched substring inside ordinary words:\n{text}"
        );
    }
}
