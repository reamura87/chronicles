//! Deterministic reading of a typed line: language, register, acts,
//! topics, people named, claims and anachronisms.
use super::lexicon::{
    self, ACT_CUES, ACTIVITY_CUES, CASUAL, DENIAL, DOING_QUESTIONS, ELEVATED, FIRST_PERSON,
    IMPERATIVES, LAH_PARTICLES, MARRIAGE, NEGATION, POLITE, QUESTION_WORDS, STRONG_ANSWERS,
    SUGGEST, TENDER, TOPIC_CUES, TRADE_WORDS, Topic, URGE, VULGAR, WHY, WOUNDS,
};
use super::news::{self, News, What};
use super::touch;
use crate::act::Act;
use crate::deed::Deed;
use crate::era::{Era, anachronisms};
use crate::lang::{Lang, detect, stem_id, tokenize};
use crate::person::Activity;
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// "Someone did something to someone", as the speaker tells it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    pub about: CharacterId,
    pub deed: Deed,
    pub victim: Option<CharacterId>,
    /// The speaker says they did it themself.
    pub by_speaker: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    pub text: String,
    pub lang: Lang,
    pub tokens: Vec<String>,
    /// From -1 (crude) through 0 (plain) to 1 (courtly).
    pub register: f32,
    pub rudeness: f32,
    /// Shouting and exclamation, `[0, 1]`.
    pub intensity: f32,
    pub acts: Vec<(Act, f32)>,
    pub topics: Vec<Topic>,
    pub mentions: Vec<CharacterId>,
    pub claims: Vec<Claim>,
    pub anachronisms: Vec<String>,
    pub question: bool,
    /// The speaker denies something.
    pub denies: bool,
    /// The line speaks of marriage.
    pub marriage: bool,
    /// How much the words hurt somebody to whom the speaker is dear, `[0, 1]`.
    #[serde(default)]
    pub wound: f32,
    /// How much the words warm somebody to whom the speaker is dear, `[0, 1]`.
    #[serde(default)]
    pub tender: f32,
    pub uses_name: bool,
    /// The line asks why.
    #[serde(default)]
    pub why: bool,
    /// The line asks what the listener is doing.
    #[serde(default)]
    pub asks_doing: bool,
    /// The line contains a negation.
    #[serde(default)]
    pub negated: bool,
    /// An everyday activity the line names.
    #[serde(default)]
    pub activity: Option<Activity>,
    /// A trade the line names, as a job key.
    #[serde(default)]
    pub trade: Option<String>,
    /// The speaker wants to touch the listener, or be touched.
    #[serde(default)]
    pub touch: Option<touch::Wish>,
    /// They reach out without a word: what that looks like.
    #[serde(default)]
    pub gesture: String,
    /// The speaker bows to them.
    #[serde(default)]
    pub bows: bool,
    /// The line asks whether they remember what was said.
    #[serde(default)]
    pub remembers: bool,
    /// Terrible news it brings.
    #[serde(default)]
    pub news: Option<News>,
    /// Psychological manipulation tactic detected in this line, if any.
    #[serde(default)]
    pub tactic: Option<super::manipulate::Tactic>,
    /// They know nothing of it, or do not want to talk about it.
    #[serde(default)]
    pub shrugs: bool,
    /// Human-readable cues, shown to the voice and in debugging.
    pub cues: Vec<String>,
}

/// Words that ask after a memory and name nothing of it.
pub(super) const ASKS_MEMORY: &[&str] = &[
    "ingat",
    "ingatkah",
    "teringat",
    "lupa",
    "remember",
    "forgot",
    "forget",
    "bilang",
    "kubilang",
    "kata",
    "kataku",
    "kukata",
    "ucap",
    "kuucap",
    "ucapan",
    "perkataan",
    "kalimat",
    "omong",
    "omongan",
    "say",
    "said",
    "says",
    "told",
    "tell",
    "words",
    "what",
    "everything",
    "pernah",
    "kemarin",
    "dulu",
    "tadi",
    "semua",
    "segala",
    "apa",
    "masih",
    "yesterday",
    "still",
];

impl Analysis {
    pub fn has(&self, act: Act) -> bool {
        self.acts.iter().any(|(a, _)| *a == act)
    }

    /// The activity the line is about: a named one, or work when a trade is named.
    pub fn target(&self) -> Option<Activity> {
        self.activity
            .or_else(|| self.trade.as_ref().map(|_| Activity::Work))
    }

    pub fn primary(&self) -> Option<Act> {
        self.acts.first().map(|(a, _)| *a)
    }
}

/// People the speaker might name: (lower-case name, id).
pub type Names<'a> = &'a [(String, CharacterId)];

/// Strip paired quotation spans (`"..."`, `“...”`, and non-contraction `'...'`)
/// and drop clauses containing meta-denial markers so quoted or disavowed
/// phrases do not trigger manipulation detection.
fn strip_quoted_and_meta_denial(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut unquoted = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\u{201C}' {
            let close = if c == '"' { '"' } else { '\u{201D}' };
            if let Some(rel) = chars[i + 1..].iter().position(|&ch| ch == close) {
                unquoted.push(' ');
                i += 1 + rel + 1;
                continue;
            }
        } else if c == '\'' || c == '\u{2018}' {
            let prev_alnum = i > 0 && chars[i - 1].is_alphanumeric();
            let close = if c == '\'' { '\'' } else { '\u{2019}' };
            if !prev_alnum && let Some(rel) = chars[i + 1..].iter().position(|&ch| ch == close) {
                let close_idx = i + 1 + rel;
                let next_alnum =
                    close_idx + 1 < chars.len() && chars[close_idx + 1].is_alphanumeric();
                if !next_alnum {
                    unquoted.push(' ');
                    i = close_idx + 1;
                    continue;
                }
            }
        }
        unquoted.push(c);
        i += 1;
    }

    const DENIALS: &[&str] = &[
        "tidak berkata",
        "tidak bilang",
        "tidak mengatakan",
        "tidak pernah bilang",
        "tak pernah bilang",
        "bukan bilang",
        "didn't say",
        "did not say",
        "never said",
        "not saying",
    ];
    let mut kept = String::with_capacity(unquoted.len());
    for clause in unquoted.split(['.', ';', '!', '?']) {
        let low = clause.to_lowercase();
        if DENIALS.iter().any(|d| low.contains(d)) {
            kept.push(' ');
        } else {
            kept.push_str(clause);
            kept.push(' ');
        }
    }
    kept
}

pub fn analyze(
    text: &str,
    era: Era,
    fallback: Lang,
    listener_name: &str,
    names: Names,
) -> Analysis {
    let tokens = tokenize(text);
    let lang = detect(&tokens, fallback);
    let stems: Vec<String> = tokens.iter().map(|t| stem_id(t).to_owned()).collect();
    let padded = format!(" {} ", tokens.join(" "));
    let padded_stems = format!(" {} ", stems.join(" "));
    let probe = |phrase: &str| lexicon::has(&padded, phrase) || lexicon::has(&padded_stems, phrase);
    let count = |list: &[&str]| list.iter().filter(|p| probe(p)).count();
    let mut cues = Vec::new();

    let elevated = lexicon::found(&padded, ELEVATED);
    let polite = count(POLITE);
    let casual = lexicon::found(&padded, CASUAL);
    let vulgar = lexicon::found(&padded, VULGAR);
    if !elevated.is_empty() {
        cues.push(format!("honorifics: {}", elevated.join(", ")));
    }
    if !casual.is_empty() {
        cues.push(format!("casual words: {}", casual.join(", ")));
    }
    if !vulgar.is_empty() {
        cues.push(format!("coarse words: {}", vulgar.join(", ")));
    }

    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    let caps =
        letters.iter().filter(|c| c.is_uppercase()).count() as f32 / letters.len().max(1) as f32;
    let shouting = letters.len() > 6 && caps > 0.7;
    let bangs = text.matches('!').count();
    let intensity = ((if shouting { 0.6 } else { 0.0 })
        + bangs.min(4) as f32 * 0.12
        + vulgar.len() as f32 * 0.15)
        .min(1.0);
    if shouting {
        cues.push("shouting".into());
    }

    let first = tokens.first().map(String::as_str).unwrap_or("");
    let activity = ACTIVITY_CUES
        .iter()
        .find(|(_, cues)| cues.iter().any(|c| probe(c)))
        .map(|(a, _)| *a);
    let trade = TRADE_WORDS
        .iter()
        .find(|t| t.cues.iter().any(|c| probe(c)))
        .map(|t| t.job.to_owned());
    let why = count(WHY) > 0;
    let asks_doing = count(DOING_QUESTIONS) > 0;
    let negated = count(NEGATION) > 0;
    // "Kok" asks why, but at the end of a line it only assures.
    let assures = tokens.last().is_some_and(|t| t == "kok");
    let question = text.contains('?')
        || QUESTION_WORDS.contains(&first)
        || tokens[..tokens.len() - usize::from(assures)]
            .iter()
            .any(|t| matches!(t.as_str(), "apakah" | "kah" | "kok" | "ngapain"));
    // An order: a bare verb first ("menenun!", "go"), a verb with "-lah"
    // ("pergilah"), or an activity pressed "now!".
    let names_work = activity.is_some() || trade.is_some();
    let verb_first = ACTIVITY_CUES
        .iter()
        .flat_map(|(_, cues)| cues.iter())
        .chain(TRADE_WORDS.iter().flat_map(|t| t.cues.iter()))
        .any(|c| *c == first);
    let lah_verb =
        first.chars().count() > 6 && first.ends_with("lah") && !LAH_PARTICLES.contains(&first);
    let pressed = names_work && bangs > 0 && count(URGE) > 0;
    let imperative =
        !question && (IMPERATIVES.contains(&first) || verb_first || lah_verb || pressed);
    let bare_command = imperative && polite == 0;
    let mut sum = elevated.len() as f32 * 0.55 + polite as f32 * 0.18
        - casual.len() as f32 * 0.22
        - vulgar.len() as f32 * 0.6;
    if bare_command {
        sum -= 0.15;
        cues.push("bare order".into());
    }
    if shouting {
        sum -= 0.2;
    }
    if tokens.len() <= 2 && elevated.is_empty() && polite == 0 {
        sum -= 0.05;
    }
    let register = sum.tanh();
    let rudeness = (vulgar.len() as f32 * 0.4 + intensity * 0.3).min(1.0);

    let mut acts: Vec<(Act, f32)> = Vec::new();
    for (act, phrases) in ACT_CUES {
        let hits = count(phrases);
        if hits == 0 {
            continue;
        }
        // "Yes" and "no" answer something only when they lead the line or are
        // unmistakable; "tidak" inside a question is not a refusal.
        if matches!(act, Act::Accept | Act::Refuse) {
            let answers = phrases.iter().any(|p| {
                probe(p)
                    && (padded.starts_with(&format!(" {} ", p.replace('-', " ")))
                        || p.contains(' ')
                        || STRONG_ANSWERS.contains(p))
            });
            if question || !answers {
                continue;
            }
        }
        let confidence = 1.0 - (-0.9 * hits as f32).exp();
        acts.push((*act, confidence));
    }
    if question && !acts.iter().any(|(a, _)| *a == Act::Request) {
        acts.push((Act::Ask, 0.7));
    }
    // Friendly openings that merely start with a verb are not orders.
    let friendly = acts.iter().any(|(a, _)| {
        matches!(
            a,
            Act::Invite | Act::Compliment | Act::Thank | Act::Greet | Act::Farewell | Act::Request
        )
    });
    if imperative && !friendly {
        let kind = if bare_command {
            Act::Command
        } else {
            Act::Request
        };
        if !acts.iter().any(|(a, _)| *a == kind) {
            acts.push((kind, 0.65));
        }
    }
    if names_work
        && !question
        && count(SUGGEST) > 0
        && !acts.iter().any(|(a, _)| *a == Act::Persuade)
    {
        acts.push((Act::Persuade, 0.6));
    }
    if names_work {
        cues.push(format!(
            "about {}",
            trade.as_deref().map_or_else(
                || format!("{:?}", activity.unwrap_or(Activity::Work)).to_lowercase(),
                |t| format!("the {t}'s work")
            )
        ));
    }
    if why {
        cues.push("asks why".into());
    }
    if !vulgar.is_empty() && !acts.iter().any(|(a, _)| *a == Act::Insult) {
        acts.push((Act::Insult, 0.5 + vulgar.len() as f32 * 0.1));
    }

    // Words that wound. "I do not hate you" is no wound, but the "not" of
    // "I do not love you" is part of it.
    let meant = |phrase: &str| {
        let phrase = format!(" {} ", phrase.replace('-', " "));
        padded.match_indices(&phrase).any(|(at, _)| {
            let mut before = padded[..at].rsplit(' ').filter(|w| !w.is_empty());
            let mut word = before.next().unwrap_or("");
            if ["pernah", "akan", "mau", "ever", "really", "want", "to"].contains(&word) {
                word = before.next().unwrap_or("");
            }
            !(NEGATION.contains(&word) || word == "jangan")
        })
    };
    // Terrible news is no threat, and "I just want to die" no curse.
    let news = news::heard(text, names);
    if news.is_some() {
        acts.retain(|(a, _)| !matches!(a, Act::Threaten | Act::Challenge | Act::Joke | Act::Flirt));
    }
    let despair = news.as_ref().is_some_and(|n| n.what == What::Despair);
    let wound = WOUNDS
        .iter()
        .find(|(_, phrases)| !despair && phrases.iter().any(|p| meant(p)))
        .map_or(0.0, |(k, _)| *k);
    if wound > 0.0 {
        cues.push("words that hurt".into());
    }
    let tender = TENDER
        .iter()
        .find(|(_, phrases)| wound == 0.0 && news.is_none() && phrases.iter().any(|p| meant(p)))
        .map_or(0.0, |(k, _)| *k);
    if tender > 0.0 {
        cues.push("words from the heart".into());
    }

    let denies = count(DENIAL) > 0;
    let marriage = count(MARRIAGE) > 0;
    let mut topics: Vec<Topic> = TOPIC_CUES
        .iter()
        .filter(|(_, cues)| cues.iter().any(|c| probe(c)))
        .map(|(t, _)| *t)
        .collect();
    topics.dedup();

    let listener = listener_name.to_lowercase();
    let uses_name = !listener.is_empty()
        && tokens
            .iter()
            .any(|t| *t == listener || stem_id(t) == listener);
    // People named, in the order they appear in the line.
    let mut named: Vec<(usize, CharacterId)> = Vec::new();
    for (name, id) in names {
        if name.is_empty() || *name == listener {
            continue;
        }
        let first_name = name.split_whitespace().next().unwrap_or(name);
        if let Some(at) = tokens
            .iter()
            .position(|t| t == first_name || stem_id(t) == first_name)
        {
            if !named.iter().any(|(_, x)| x == id) {
                named.push((at, id.clone()));
            }
        }
    }
    named.sort_by_key(|(at, _)| *at);
    let mentions: Vec<CharacterId> = named.into_iter().map(|(_, id)| id).collect();
    let touch = touch::heard(&tokens, !mentions.is_empty());
    let remembers = question
        && tokens.iter().any(|t| {
            matches!(
                t.as_str(),
                "ingat" | "ingatkah" | "teringat" | "lupa" | "remember" | "forgot" | "forget"
            )
        });

    // Claims: a named person plus a deed word. "I" plus a deed word is an admission.
    let deeds: Vec<Deed> = tokens
        .iter()
        .filter_map(|t| Deed::from_word(t).or_else(|| Deed::from_word(stem_id(t))))
        .collect();
    let mut claims = Vec::new();
    if let Some(&deed) = deeds.first() {
        let by_speaker = tokens
            .iter()
            .take(4)
            .any(|t| FIRST_PERSON.contains(&t.as_str()))
            && (acts.iter().any(|(a, _)| *a == Act::Admit)
                || first == "i"
                || first == "aku"
                || first == "saya");
        if by_speaker {
            claims.push(Claim {
                about: CharacterId::from(""),
                deed,
                victim: mentions.first().cloned(),
                by_speaker: true,
            });
            acts.push((Act::Admit, 0.6));
        } else if let Some(about) = mentions.first() {
            claims.push(Claim {
                about: about.clone(),
                deed,
                victim: mentions.get(1).cloned(),
                by_speaker: false,
            });
            if !acts.iter().any(|(a, _)| *a == Act::Gossip) {
                acts.push((Act::Gossip, 0.6));
            }
        }
    }

    if news.as_ref().is_some_and(|n| n.own_doing) {
        // Whether it is true shows when they go and see.
        claims.clear();
        acts.retain(|(a, _)| *a != Act::Admit);
    }

    let anachronism_ids: Vec<String> = anachronisms(&tokens, era)
        .iter()
        .map(|t| t.id.to_owned())
        .collect();
    if !anachronism_ids.is_empty() {
        cues.push(format!(
            "words unknown in this era: {}",
            anachronism_ids.join(", ")
        ));
    }

    let tactic = if news.is_none() {
        let manip_tokens = tokenize(&strip_quoted_and_meta_denial(text));
        let manip_padded = format!(" {} ", manip_tokens.join(" "));
        super::manipulate::detect(&manip_padded, &mentions)
    } else {
        None
    };
    if let Some(t) = tactic {
        cues.push(t.cue().to_owned());
        if t == super::manipulate::Tactic::Gaslight {
            acts.retain(|(a, _)| *a != Act::Compliment);
        }
        if t == super::manipulate::Tactic::Intimidate {
            acts.retain(|(a, _)| *a != Act::SmallTalk);
        }
    }

    acts.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    acts.dedup_by_key(|a| a.0);
    if acts.is_empty() {
        acts.push((
            if tokens.len() > 3 {
                Act::Tell
            } else {
                Act::SmallTalk
            },
            0.3,
        ));
    }
    Analysis {
        bows: false,
        text: text.to_owned(),
        lang,
        tokens,
        register,
        rudeness,
        intensity,
        acts,
        topics,
        mentions,
        claims,
        anachronisms: anachronism_ids,
        question,
        denies,
        marriage,
        wound,
        tender,
        uses_name,
        why,
        asks_doing,
        negated,
        activity,
        trade,
        touch,
        gesture: String::new(),
        remembers,
        news,
        tactic,
        shrugs: !question && shrugs(text),
        cues,
    }
}

/// Whether somebody has nothing to say to what they were asked, or would
/// rather not go on about it.
pub fn shrugs(text: &str) -> bool {
    const SAID: &[&str] = &[
        "tidak tahu",
        "tidak tau",
        "tak tahu",
        "tak tau",
        "gak tahu",
        "gak tau",
        "ga tau",
        "nggak tahu",
        "nggak tau",
        "ngga tau",
        "enggak tahu",
        "kurang tahu",
        "mana kutahu",
        "mana aku tahu",
        "entah",
        "terserah",
        "tidak peduli",
        "tak peduli",
        "tidak tertarik",
        "bukan urusan",
        "tidak mau bahas",
        "jangan bahas",
        "tidak ingin membahas",
        "ganti topik",
        "tidak mengerti",
        "tidak paham",
        "gak ngerti",
        "gak paham",
        "sudah kubilang",
        "sudah saya bilang",
        "don't know",
        "dont know",
        "do not know",
        "no idea",
        "dunno",
        "whatever",
        "don't care",
        "do not care",
        "not interested",
        "none of my business",
        "drop it",
        "i already told you",
    ];
    const ALONE: &[&str] = &["hm", "hmm", "hmmm", "oh", "ok", "oke", "okay", "eh"];
    let low = text.trim().to_lowercase().replace('\u{2019}', "'");
    if low.ends_with('?') {
        return false;
    }
    let words = low.split_whitespace().count();
    let bare = low.trim_matches(|c: char| !c.is_alphanumeric());
    words <= 14 && SAID.iter().any(|s| low.contains(s)) || ALONE.contains(&bare)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Analysis {
        let names = vec![
            ("sekar".to_owned(), CharacterId::from("npc_2")),
            ("bayu".to_owned(), CharacterId::from("npc_3")),
        ];
        analyze(text, Era::Medieval, Lang::En, "Laras", &names)
    }

    #[test]
    fn register_separates_courtly_from_street_speech() {
        let courtly = read("Ampun beribu ampun, Paduka. Hamba mohon izin menghadap.");
        let street = read("woi lu, sini bentar, gue mau ngomong");
        let crude = read("diam kau, dasar bodoh!");
        assert_eq!(courtly.lang, Lang::Id);
        assert!(courtly.register > 0.6, "{}", courtly.register);
        assert!(street.register < -0.4, "{}", street.register);
        assert!(crude.register < street.register);
        assert!(crude.has(Act::Insult));
        let en = read("My lord, if it please you, may I speak?");
        assert!(en.register > 0.6 && en.question);
        let rude_en = read("hey dude gimme that");
        assert!(rude_en.register < -0.3);
    }

    #[test]
    fn acts_topics_claims_and_anachronisms() {
        let a = read("Did you hear? Bayu stole from Sekar at the market.");
        assert!(a.has(Act::Gossip));
        assert_eq!(a.claims[0].about, CharacterId::from("npc_3"));
        assert_eq!(a.claims[0].deed, Deed::Theft);
        let b = read("Aku turut berduka atas ayahmu. Yang tabah ya.");
        assert!(b.has(Act::Comfort));
        assert!(b.topics.contains(&Topic::Family));
        let c = read("I'll call you on my phone tonight");
        assert_eq!(c.anachronisms, vec!["phone"]);
        let d = read("Laras, your weaving is beautiful");
        assert!(d.uses_name && d.has(Act::Compliment));
        let e = read("It was me. I stole the grain.");
        assert!(e.claims[0].by_speaker && e.has(Act::Admit));
        assert!(read("Itu fitnah! Bukan aku yang melakukannya.").denies);
        assert!(read("Maukah kamu menikah denganku?").marriage);
    }

    #[test]
    fn words_that_wound_are_heard_and_their_denial_is_not() {
        assert_eq!(read("Aku benci kamu.").wound, 1.0);
        assert_eq!(read("aku tidak pernah mencintaimu").wound, 1.0);
        assert_eq!(read("Sebenarnya aku tidak peduli padamu").wound, 0.75);
        assert_eq!(read("I hate you!").wound, 1.0);
        assert_eq!(read("kamu cengeng").wound, 0.5);
        for kind in [
            "Aku tidak benci kamu.",
            "I don't hate you",
            "Aku sayang kamu",
            "Panen tahun ini gagal",
            "Jangan pernah tinggalkan aku",
            "Kamu tidak lemah",
        ] {
            assert_eq!(read(kind).wound, 0.0, "{kind}");
        }
    }

    #[test]
    fn words_from_the_heart_are_heard() {
        assert_eq!(read("Aku bersyukur punya istri sepertimu.").tender, 1.0);
        assert_eq!(read("Terima kasih untuk semuanya").tender, 1.0);
        assert_eq!(read("Thank you for everything, Laras").tender, 1.0);
        assert_eq!(read("aku bangga padamu").tender, 0.7);
        for other in [
            "Terima kasih.",
            "Aku tidak bangga padamu",
            "I do not trust you",
            "Berapa harga ikan ini?",
        ] {
            assert_eq!(read(other).tender, 0.0, "{other}");
        }
    }

    #[test]
    fn orders_suggestions_and_questions_about_work() {
        let why = read("kenapa kamu mengurus rumah");
        assert!(why.question && why.why && why.has(Act::Ask));
        assert_eq!(why.activity, Some(Activity::Family));

        let urge = read("kamu bisa menenun sekarang, ayo menenun lagi");
        assert_eq!(urge.trade.as_deref(), Some("weaver"));
        assert!(urge.has(Act::Invite) && urge.has(Act::Persuade));
        assert!(!urge.has(Act::Command));

        let asked = read("apakah kamu tidak menenun?");
        assert!(asked.question && asked.negated && asked.has(Act::Ask));
        assert!(!asked.has(Act::Refuse), "{:?}", asked.acts);

        let order = read("menenun kamu sekarang!");
        assert!(order.has(Act::Command), "{:?}", order.acts);
        assert!(read("Pergilah ke sawah!").has(Act::Command));
        assert!(read("Tolong ambilkan air").has(Act::Request));
        assert!(!read("Kerja bagus, Laras!").has(Act::Command));

        assert!(read("Tidak, aku tidak mau.").has(Act::Refuse));
        assert!(read("Ya, baiklah").has(Act::Accept));
        assert!(read("lagi apa?").asks_doing);
    }

    #[test]
    fn quoted_and_meta_denied_manipulation_phrases_are_ignored() {
        assert_eq!(
            read(r#"Aku tidak berkata "kamu salah lihat"; aku hanya bertanya."#).tactic,
            None
        );
        assert_eq!(
            read("Aku tidak pernah bilang 'kamu salah lihat' padamu.").tactic,
            None
        );
        assert_eq!(
            read("I didn't say you're imagining it; I was asking.").tactic,
            None
        );
        assert_eq!(
            read("Kamu salah lihat! Itu tidak pernah terjadi.").tactic,
            Some(super::super::manipulate::Tactic::Gaslight)
        );
        assert_eq!(
            read("You're imagining it").tactic,
            Some(super::super::manipulate::Tactic::Gaslight)
        );
    }
}
