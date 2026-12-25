//! What a voice is told. Three parts, ordered from most to least stable so
//! a prompt cache can reuse the prefix:
//! 1. [`system`]: fixed instructions, identical for every person and turn;
//! 2. [`dossier`]: who this person is, fixed for one conversation;
//! 3. [`moment`]: the conversation so far and the new line.
use super::analyze::Analysis;
use super::judge::{Judgement, Recall, Recalled, cares_about, status};
use super::passage::Passage;
use super::situation::{verb, why_doing};
use super::{Conversation, Speaker};
use crate::act::Act;
use crate::conscience::Stage;
use crate::culture::{culture, faith};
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
- live in the weather: a storm, flood or drought is on everyone's mind and colours what they say;
- respond to what was actually said first: a question gets an answer, a request or order gets a yes or a no \
with the person's real reason, news gets a reaction;
- answer concisely and effectively: 1-2 short spoken sentences (ideally 8-26 words, strictly under 35 words). Every word must carry intent, feeling, or concrete detail — never ramble, never lecture, never repeat the player's question, and never pad with filler;
- always speak from this person's real background — their era's worldview and vocabulary, their trade/work, social rank, culture, faith, temperament, and lived memories (for example, a Paleolithic hunter speaks starkly of tracks, meat, fire and spirits; a farmer speaks of soil, rain and harvest; a noble is terse or commanding; a weary villager is blunt and practical);
- have their own concerns and moods, and do not exist to please the player; they can be curt, evasive, \
distracted, warm, teasing, wary or blunt as the moment calls for;
- speak from their own life: their work, kin, ancestors, faith and what they have heard;
- sometimes ask questions back, change the subject or decline to answer;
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
Also fill body with 1-3 word-anchored physical beats synced to the reply so the neural body animates naturally \
with this character's background, era, emotion and exact words: each object has w (0-based word index in reply), \
tone (short free-form body note like 'wide sweeping', 'wary lean back', 'warm open palms', 'sharp point'), \
and numbers energy (0..1), open (-1..1), reach (0..1), lean (-1..1), tension (0..1), height (-1..1), asym (-1..1).";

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
    let c = culture(npc.culture);
    let f = faith(npc.faith);
    let today = society.date;
    let mut s = String::with_capacity(4096);
    let female = npc.sex == crate::soul::Sex::Female;
    let _ = writeln!(s, "# Who you are voicing");
    let _ = writeln!(
        s,
        "{}, a {}-year-old {} of {} ({}), in the {} (year {}).",
        npc.name,
        npc.age(today),
        if female { "woman" } else { "man" },
        c.people.en,
        c.about.en,
        era.name().en,
        today.year
    );
    let title = npc.rank.title(era).en;
    let work = npc
        .job
        .as_deref()
        .and_then(job)
        .map_or("no regular work".to_owned(), |j| j.name.en.to_owned());
    let _ = writeln!(s, "Standing: {title}. Work: {work}.");
    if let Some(office) = society.realm.office_of(&npc.id) {
        let _ = writeln!(s, "Holds the office of {}.", office.title(era).en);
    }
    if let Some(h) = society.households.get(npc.household as usize) {
        let wealth = match h.wallet {
            w if w < 10 => "poor, struggling to get by",
            w if w < 60 => "getting by",
            w if w < 300 => "comfortable",
            _ => "wealthy",
        };
        let _ = writeln!(
            s,
            "Household {}: {wealth}; money is counted in {}.",
            h.name,
            era.money().en
        );
    }
    let voice_cadence = if era == Era::Paleolithic {
        "blunt, concrete, elemental speech; no money, kings, farming, or writing"
    } else if era <= Era::Medieval {
        "period-faithful address shaped by trade, custom, and rank"
    } else {
        "direct everyday speech shaped by work and standing"
    };
    let manner_tone = match (npc.traits.extraversion, npc.traits.agreeableness) {
        (e, _) if e < 0.35 => "terse and guarded",
        (_, a) if a < 0.35 => "blunt and unforgiving",
        (e, a) if e > 0.65 && a > 0.60 => "warm yet concise",
        _ => "plain and practical",
    };
    let _ = writeln!(
        s,
        "\n## Voice & background\nTrade: {work}. Standing: {title}. Speech style: {voice_cadence}; temperament is {manner_tone}."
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
(in Indonesian: {}; \"Tuanku\" and \"Paduka\" are for nobles, not for the divine).",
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
    if !npc.psyche.moments.is_empty() {
        let story: Vec<String> = npc
            .psyche
            .moments
            .iter()
            .take(3)
            .map(|m| format!("{} ({})", m.en, m.year))
            .collect();
        let _ = writeln!(s, "Moments that made them: {}.", story.join("; "));
    }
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
    let topics: Vec<String> = cares_about(society, npc)
        .iter()
        .map(|t| format!("{t:?}").to_lowercase())
        .collect();
    if !topics.is_empty() {
        let _ = writeln!(s, "Warms to talk of: {}.", topics.join(", "));
    }

    let _ = writeln!(s, "\n## Family and ancestors");
    if let Some(house) = society.houses.get(npc.house as usize) {
        let _ = writeln!(
            s,
            "Of {} (family honour {}).",
            house.title(Lang::En),
            amount(house.honour)
        );
        let told = |text: &str| house.legends.iter().any(|l| l.en == text);
        for a in house
            .ancestors
            .iter()
            .filter(|a| !a.remembered_for.is_empty() && !told(&a.remembered_for))
            .take(2)
        {
            let _ = writeln!(
                s,
                "- Ancestor {} ({}): {}",
                a.name,
                years(society, a.died),
                a.remembered_for
            );
        }
        for l in house.legends.iter().take(2) {
            let _ = writeln!(s, "- Family legend: {}", l.en);
        }
        for (other, strength) in house.feuds.iter().filter(|(_, x)| *x > 0.2) {
            if let Some(h) = society.houses.get(*other as usize) {
                let _ = writeln!(
                    s,
                    "- Old feud with the house of {} ({}).",
                    h.name,
                    amount(*strength)
                );
            }
        }
    }
    let mut kin: Vec<(&crate::bond::Bond, &Person)> = npc
        .bonds
        .iter()
        .filter(|(_, b)| b.kin.is_some())
        .filter_map(|(id, b)| society.get(id).map(|p| (b, p)))
        .collect();
    kin.sort_by(|a, b| b.0.closeness().total_cmp(&a.0.closeness()));
    for (b, p) in kin.iter().take(4) {
        let rel = b
            .kin
            .map_or("kin", |k| k.name(p.sex == crate::soul::Sex::Female).en);
        let state = if p.alive() {
            format!("{} years old", p.age(today))
        } else {
            "dead".into()
        };
        let _ = writeln!(s, "- {rel}: {} ({state}), {}", p.name, level(b.affection));
    }

    let _ = writeln!(s, "\n## People they know");
    let mut others: Vec<(&crate::bond::Bond, &Person)> = npc
        .bonds
        .iter()
        .filter(|(id, b)| b.kin.is_none() && **id != player.id)
        .filter_map(|(id, b)| society.get(id).map(|p| (b, p)))
        .collect();
    others.sort_by(|a, b| {
        (b.0.familiarity + b.0.affection.abs()).total_cmp(&(a.0.familiarity + a.0.affection.abs()))
    });
    for (b, p) in others.iter().take(3) {
        let role = p
            .job
            .as_deref()
            .and_then(job)
            .map_or(String::new(), |j| format!(" ({})", j.name.en));
        let state = if p.alive() { "" } else { ", now dead" };
        let _ = writeln!(
            s,
            "- {}{role}: {}{}{state}",
            p.name,
            level(b.regard()),
            if b.romance == crate::bond::Romance::Courting {
                ", courting"
            } else {
                ""
            }
        );
    }
    if let Some(ruler) = society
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
        let _ = writeln!(
            s,
            "The {} is {}. Taxes are {tax}; the mood of the people is {}.",
            crate::politics::OfficeKind::Ruler.title(era).en,
            ruler.name,
            if society.realm.unrest > 0.4 {
                "restless"
            } else {
                "calm"
            }
        );
    }
    let mut news: Vec<_> = npc
        .memory
        .episodes
        .iter()
        .filter(|e| e.actor != player.id && e.deed.spec().harm.max(e.deed.spec().benefit) >= 0.3)
        .collect();
    news.sort_by(|a, b| (b.salience * b.certainty).total_cmp(&(a.salience * a.certainty)));
    for e in news.iter().take(3) {
        let target = e
            .target
            .as_ref()
            .map(|t| society.name_of(t))
            .unwrap_or_default();
        let _ = writeln!(
            s,
            "- They {} that {} {} {}.",
            certainty(e.certainty),
            society.name_of(&e.actor),
            e.deed.spec().verb.en,
            target
        );
    }

    let _ = writeln!(s, "\n## The player");
    let p_title = player.rank.title(era).en;
    let p_work = player
        .job
        .as_deref()
        .and_then(job)
        .map_or("", |j| j.name.en);
    let bond = npc.bonds.get(&player.id).cloned().unwrap_or_default();
    let knows_name = bond.familiarity > 0.15 || !npc.memory.about(&player.id, 1).is_empty();
    let _ = writeln!(
        s,
        "The player: {}, a {}-year-old {} ({p_title}{}){}.",
        if knows_name {
            player.name.as_str()
        } else {
            "a stranger whose name they do not know"
        },
        player.age(today),
        if player.sex == crate::soul::Sex::Female {
            "woman"
        } else {
            "man"
        },
        if p_work.is_empty() {
            String::new()
        } else {
            format!(", {p_work}")
        },
        society
            .realm
            .office_of(&player.id)
            .map_or(String::new(), |o| format!(
                ", holding the office of {}",
                o.title(era).en
            ))
    );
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
            Stage::Shock => "still shaken by it".to_owned(),
            Stage::Questioning => "questioning whether it is true and why it happened".to_owned(),
            Stage::Brooding => "brooding over it".to_owned(),
            Stage::Weighing => "weighing what to do about it".to_owned(),
            Stage::Committed => format!(
                "has decided to {}",
                g.response.map_or("act", |r| r.describe(Lang::En))
            ),
            Stage::Resolved => "has put it behind them".to_owned(),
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
        .take(2)
        .map(|t| t.en.as_str())
        .collect();
    if !thoughts.is_empty() {
        let _ = writeln!(s, "Recent thoughts: {}", thoughts.join(" / "));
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

/// Where and how the listener is, and how they feel toward the player.
fn situation(
    society: &Society,
    conv: &Conversation,
    npc: &Person,
    player: &Person,
    patience: f32,
) -> String {
    let mut s = String::with_capacity(2048);
    let era = society.era;
    let _ = writeln!(
        s,
        "Day {}, {}-{:02}-{:02}. {} is {} at the {}{}.",
        society.day,
        society.date.year,
        society.date.month,
        society.date.day,
        npc.name,
        npc.doing.name().en.to_lowercase(),
        npc.place.name(era).en.to_lowercase(),
        match conv.audience {
            x if x > 0.6 => ", with many people around",
            x if x > 0.2 => ", with a few people nearby",
            _ => ", alone with the player",
        }
    );
    let _ = writeln!(
        s,
        "Why they are doing it: {}",
        why_doing(society, npc).say(Lang::En)
    );
    if society.nature.reported {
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
    let mood = npc.affect.dominant().map_or("calm".to_owned(), |(e, x)| {
        format!("{} {}", strength(x), e.name().en.to_lowercase())
    });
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
    if urgency > 0.3 {
        let _ = writeln!(s, "Pressing need: {}.", need.name().en.to_lowercase());
    }
    if npc.affect.get(Emotion::Grief) > 0.3 {
        let _ = writeln!(s, "They are grieving.");
    }
    if npc.needs.get(Need::Hunger) < 0.4 {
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
    let _ = writeln!(s, "The player looks {}.", seen(society, player));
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
        match patience {
            p if p > 6.0 => "plenty",
            p if p > 3.0 => "some",
            p if p > 1.0 => "wearing thin",
            _ => "gone",
        }
    );
    if let Some(f) = conv.favour.and_then(|id| crate::favour::get(society, id)) {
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

/// The volatile part: the scene, the relationship now, the talk so far and the new line.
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
    let mut s = situation(society, conv, npc, player, conv.patience - j.patience_cost);
    let start = conv.lines.len().saturating_sub(8);
    if conv.lines.is_empty() {
        let _ = writeln!(s, "\nThe player approaches and speaks first.");
    } else {
        let _ = writeln!(s, "\nConversation so far:");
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
    }
    if a.text.is_empty() {
        let _ = writeln!(
            s,
            "\nThe player says nothing, and {}.",
            match &a.touch {
                Some(wish) => wish.begins(Lang::En),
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
    if j.ends {
        let _ = writeln!(
            s,
            "This is the last thing they will say in this conversation."
        );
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
    let bg_work = npc
        .job
        .as_deref()
        .and_then(job)
        .map_or("villager", |j| j.name.en);
    let bg_title = npc.rank.title(era).en;
    let _ = writeln!(
        s,
        "Keep it crisp and natural: 1-2 short sentences (under 30 words), true to {}'s background ({bg_work}, {bg_title}, {}), with no filler.",
        npc.name,
        era.name().en
    );
    if era < Era::Industrial && a.lang == Lang::Id {
        let _ = writeln!(
            s,
            "Use Indonesian suited to the {}, not modern slang.",
            era.name().en
        );
    }
    s
}

/// The volatile brief for a line the listener speaks first, to ask the
/// player for the help in `conv.favour`.
pub fn opening(society: &Society, conv: &Conversation, npc: &Person, player: &Person) -> String {
    let era = society.era;
    let mut s = situation(society, conv, npc, player, conv.patience);
    let lang = conv.lang;
    let plea = conv
        .favour
        .and_then(|id| crate::favour::get(society, id))
        .map(|f| f.plea.clone());
    let accuses = conv.accuses(society);
    let _ = writeln!(
        s,
        "\nThey have come up to the player on their own{}. Nobody has spoken yet: {} speaks first.",
        if accuses.is_some() { "" } else { " to ask it" },
        npc.name
    );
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
    fn brief_enforces_concise_replies_and_includes_npc_background() {
        let sys = system();
        assert!(sys.contains("1-2 short spoken sentences"));
        assert!(sys.contains("strictly under 35 words"));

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
}
