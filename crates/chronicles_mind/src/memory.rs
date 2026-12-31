//! What a person remembers: episodes with provenance, a permanent ledger
//! of the player's deeds, promises, and every word somebody said to them.
use crate::act::Act;
use crate::deed::Deed;
use crate::dialogue::{Stance, news::Tiding, touch::Touch};
use crate::lang;
use crate::rules::WordRules;
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How a memory reached this person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// It was done to me.
    Suffered,
    /// I saw it with my own eyes.
    Witnessed,
    /// Someone told me; their name is kept so trust can be reconsidered.
    Told(CharacterId),
    /// Common talk with no clear origin.
    Rumour,
}

impl Source {
    pub fn firsthand(&self) -> bool {
        matches!(self, Source::Suffered | Source::Witnessed)
    }
}

/// One remembered happening. `story` identifies the real-world event so the
/// same story heard twice strengthens belief instead of doubling it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub story: u64,
    pub day: i64,
    pub deed: Deed,
    pub actor: CharacterId,
    pub target: Option<CharacterId>,
    pub source: Source,
    /// Belief that it really happened as remembered, `[0, 1]`.
    pub certainty: f32,
    /// How vivid it is; fades unless the memory is permanent.
    pub salience: f32,
    /// How it felt to me, `[-1, 1]`.
    pub feeling: f32,
    pub permanent: bool,
    /// Optional words: a quote, the reason given, where it happened.
    #[serde(default)]
    pub note: String,
}

/// Running account of everything the player has done that this person knows.
/// Never forgotten; old details may fade but the account remains.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ledger {
    pub entries: BTreeMap<Deed, LedgerEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub count: u32,
    pub first_day: i64,
    pub last_day: i64,
    /// Count of entries known first-hand.
    pub seen: u32,
    /// How much it mattered to me in total; harms count negative.
    pub weight: f32,
}

impl Ledger {
    pub fn record(&mut self, episode: &Episode) {
        let entry = self.entries.entry(episode.deed).or_insert(LedgerEntry {
            count: 0,
            first_day: episode.day,
            last_day: episode.day,
            seen: 0,
            weight: 0.0,
        });
        entry.count += 1;
        entry.last_day = entry.last_day.max(episode.day);
        entry.first_day = entry.first_day.min(episode.day);
        if episode.source.firsthand() {
            entry.seen += 1;
        }
        entry.weight += episode.feeling * episode.certainty;
    }

    /// Net sentiment of everything known, `< 0` when harms dominate.
    pub fn balance(&self) -> f32 {
        self.entries.values().map(|e| e.weight).sum()
    }

    pub fn count(&self, deed: Deed) -> u32 {
        self.entries.get(&deed).map_or(0, |e| e.count)
    }
}

/// Something promised to this person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Promise {
    pub by: CharacterId,
    pub day: i64,
    pub words: String,
    /// Day by which it should be kept, if stated or implied.
    pub due: i64,
    pub settled: Option<bool>,
}

/// Something said to this person, or done with them, as they remember it.
/// Nothing said is ever forgotten; the same words said again are one memory
/// that counts how often.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Said {
    /// The day it was said last, and the first time if that was another.
    pub day: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<i64>,
    #[serde(default = "once", skip_serializing_if = "is_once")]
    pub times: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    pub act: Act,
    pub stance: Stance,
    /// How it felt, `[-1, 1]`.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub felt: f32,
    /// How much of that still works in them, `[0, 1]`.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub live: f32,
    /// What the two did with it, or what was wanted and `denied`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<Touch>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub denied: bool,
    /// Whom they have told about it since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<CharacterId>,
}

/// Something `by` said to somebody else, as `from` told it. When `from` is
/// the listener, it was said to them, and they know that it was a lie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hearsay {
    pub from: CharacterId,
    pub by: CharacterId,
    pub words: String,
    /// How it felt to the one it was said to, `[-1, 1]`.
    pub felt: f32,
    /// Words of love, which should have been said to the listener.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sweet: bool,
    pub day: i64,
    /// They have asked `by` about it, or have no need to.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
}

/// Stories about words that are kept; the oldest and faintest go first.
const HEARSAY: usize = 40;

fn once() -> u32 {
    1
}

fn is_once(x: &u32) -> bool {
    *x == 1
}

fn is_nothing(x: &f32) -> bool {
    *x == 0.0
}

impl Said {
    /// The words, short enough to quote.
    pub fn quote(&self) -> String {
        let words = self.words.trim().trim_end_matches(['.', '!', ',', ' ']);
        match words.char_indices().nth(64) {
            Some((i, _)) => {
                let cut = words[..i].rfind(' ').unwrap_or(i);
                format!("{}...", &words[..cut])
            }
            None => words.to_owned(),
        }
    }
}

/// A persistent conversational topic introduced by the player or another
/// villager and developed over one or more turns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopicThread {
    /// Short human-readable label (2–4 content words, e.g. `"jembatan batu sungai"`).
    pub label: String,
    /// Stemmed lowercase content keywords for cross-turn recall.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    /// Who introduced or last discussed this topic with this person.
    pub with: CharacterId,
    /// Last simulation day this topic was discussed.
    pub last_day: i64,
    /// How many turns have developed this thread.
    #[serde(default = "once")]
    pub depth: u32,
    /// Short snippet of what the partner said about it.
    pub player_said: String,
    /// Short snippet of this person's own developed response/thought.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub npc_thought: String,
    /// Villagers this person has already shared this topic with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared_with: Vec<CharacterId>,
}

/// Conversational filler, greetings, pronouns, and question words skipped
/// when extracting a meaningful topic label from free-form text.
const TOPIC_STOPWORDS: &[&str] = &[
    // Indonesian
    "halo", "hai", "selamat", "pagi", "siang", "sore", "malam", "apa", "kabar", "terima",
    "kasih", "maaf", "permisi", "tolong", "coba", "kamu", "kau", "aku", "saya", "anda",
    "kita", "kami", "mereka", "ini", "itu", "sini", "situ", "yang", "dan", "atau", "dengan",
    "untuk", "dari", "pada", "kalau", "jika", "memang", "saja", "lagi", "juga", "sudah",
    "belum", "akan", "bisa", "harus", "mau", "ingin", "bagaimana", "kenapa", "mengapa",
    "siapa", "kapan", "dimana", "baik", "iya", "tidak", "bukan", "jangan", "ya", "oh", "eh",
    "hm", "hmm", "aja", "kok", "sih", "lah", "kan", "dong", "deh", "nih", "tuh", "nihh",
    "tadi", "barusan", "sekarang", "besok", "kemarin", "nanti", "dulu", "sedang", "sangat",
    "sekali", "banget", "punya", "ada", "bikin", "buat", "kata", "bilang", "tanya", "jawab",
    "cerita", "bicara", "ngobrol", "obrol", "sehat", "gimana", "kisanak", "orang", "asing",
    "tentang", "soal", "bahas", "mengenai", "terus", "lalu", "benarkah", "sungguh", "serius",
    "hebat", "bagus", "keren", "oke", "siap", "mantap", "wajar", "biasa", "lanjut", "cukup",
    "gitu", "begitu", "seperti", "macam", "hal", "perkara", "urusan", "maksud", "maksudmu",
    "yaudah", "baiklah", "sampai", "jumpa", "menurut", "menurutmu", "pendapat", "pendapatmu",
    "pikir", "pikirmu", "lady", "lord", "tuan", "tuanku", "puan", "nyonya", "nona", "yang",
    "mulia", "paduka", "hamba", "gusti", "kawan", "teman", "sobat", "tentu", "pasti", "mungkin",
    "merasa", "rasa", "rasanya", "hidup", "semua", "semuanya", "sendiri", "sedikit", "banyak",
    "tahu", "entah", "terserah", "mengerti", "paham", "maka", "jadi", "karena", "sebab", "tapi",
    "namun", "senang", "bertemu", "ketemu", "kenal", "nama", "namaku", "namamu",
    // English
    "hello", "hi", "hey", "good", "morning", "afternoon", "evening", "night", "thanks",
    "thank", "sorry", "please", "you", "your", "yours", "what", "how", "why", "who", "when",
    "where", "about", "think", "know", "tell", "just", "really", "very", "here", "there",
    "well", "fine", "okay", "yes", "yeah", "nope", "not", "don", "cant", "will", "would",
    "could", "should", "have", "has", "had", "been", "are", "was", "were", "with", "from",
    "that", "this", "these", "those", "them", "they", "their", "our", "ours", "some", "more",
    "much", "many", "very", "also", "then", "now", "today", "tomorrow", "yesterday", "doing",
    "talk", "talking", "say", "said", "want", "like", "need", "going", "come", "look",
    "sure", "great", "nice", "true", "right", "thing", "stuff", "matter", "bye", "goodbye",
    "farewell", "opinion", "thoughts", "sir", "madam", "milady", "milord", "master", "mister",
    "certainly", "maybe", "perhaps", "feel", "feeling", "all", "everything", "nothing", "name",
    "idea", "whatever", "because", "pleased", "meet",
];

const MAX_TOPICS: usize = 16;
const MAX_RECENT_THEMES: usize = 8;

fn clip_chars(text: &str, max: usize) -> String {
    let trimmed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match trimmed.char_indices().nth(max) {
        Some((i, _)) => {
            let cut = trimmed[..i].rfind(' ').filter(|&p| p > max / 2).unwrap_or(i);
            format!("{}...", &trimmed[..cut])
        }
        None => trimmed,
    }
}

/// Indonesian words for what is done, and for what is one's own.
fn deed(word: &str) -> bool {
    let long = word.chars().count() >= 7;
    long && ["meng", "meny", "mem", "men", "ber", "ter", "di"]
        .iter()
        .any(|p| word.starts_with(p))
        || word.len() > 5 && word.ends_with("ku")
}

/// Extract a concise `(label, stemmed_keywords)` topic from a spoken line.
pub fn extract_topic(text: &str, tokens: &[String]) -> Option<(String, Vec<String>)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut words: Vec<String> = Vec::new();
    let mut stems: Vec<String> = Vec::new();
    // Words that stood side by side make sense side by side.
    let mut run: Vec<String> = Vec::new();
    for raw in tokens {
        let low = raw.to_lowercase();
        if low.len() < 3
            || lang::is_function_word(&low)
            || TOPIC_STOPWORDS.contains(&low.as_str())
        {
            run.clear();
            continue;
        }
        let stem = lang::stem_id(&low).to_owned();
        if stem.len() < 3 || TOPIC_STOPWORDS.contains(&stem.as_str()) {
            run.clear();
            continue;
        }
        if !stems.contains(&stem) {
            // What somebody does or has is no name for it.
            if deed(&low) {
                run.clear();
            } else {
                run.push(low);
                if run.len() > words.len() && run.len() <= 3 {
                    words.clone_from(&run);
                }
            }
            stems.push(stem);
        }
        if stems.len() >= 6 {
            break;
        }
    }
    let valid = stems.len() >= 2
        || (stems.len() == 1 && stems[0].len() >= 4 && trimmed.chars().count() >= 6);
    if !valid {
        return None;
    }
    let label = clip_chars(&words.join(" "), 48);
    if label.is_empty() {
        return None;
    }
    Some((label, stems))
}

/// Whether text mentions children, feeding kids, or childcare in EN/ID.
pub fn mentions_children(text: &str) -> bool {
    let low = text.to_lowercase();
    [
        "anak",
        "child",
        "children",
        "little one",
        "menyuapi",
        "mengasuh",
        "menjaga anak",
    ]
    .iter()
    .any(|k| low.contains(k))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub episodes: Vec<Episode>,
    pub player: Ledger,
    pub promises: Vec<Promise>,
    /// Older saves kept only the memorable lines of the player here; they
    /// are moved into `said` when a conversation begins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sayings: Vec<(i64, String)>,
    /// Everything anybody has said to them, by who said it, oldest first.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub said: BTreeMap<CharacterId, Vec<Said>>,
    /// What others have told them that somebody said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hearsay: Vec<Hearsay>,
    /// Terrible news they have not seen for themselves yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tidings: Vec<Tiding>,
    /// Persistent developed conversation topics (oldest first, newest last).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<TopicThread>,
    /// Recent conversation theme tags used to rotate variety across talks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_themes: Vec<String>,
}

/// Whether two lines are the same words, whatever their capitals and stops.
pub(crate) fn same_words(a: &str, b: &str) -> bool {
    if a.len().abs_diff(b.len()) > 6 {
        return false;
    }
    let letters = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    a == b || letters(a) == letters(b)
}

pub enum Learned {
    New,
    Reinforced,
    Ignored,
}

impl Memory {
    pub fn knows(&self, story: u64) -> bool {
        self.episodes.iter().any(|e| e.story == story)
    }

    /// Store an episode, merging repeats of the same story. Returns how the
    /// memory changed so callers can react only to genuinely new knowledge.
    pub fn learn(&mut self, episode: Episode, player: Option<&CharacterId>) -> Learned {
        if let Some(known) = self.episodes.iter_mut().find(|e| e.story == episode.story) {
            let before = known.certainty;
            known.certainty = 1.0 - (1.0 - known.certainty) * (1.0 - episode.certainty * 0.5);
            known.salience = known.salience.max(episode.salience);
            if episode.source.firsthand() && !known.source.firsthand() {
                known.source = episode.source;
            }
            return if known.certainty - before > 0.01 {
                Learned::Reinforced
            } else {
                Learned::Ignored
            };
        }
        if player == Some(&episode.actor) {
            self.player.record(&episode);
        }
        self.episodes.push(episode);
        Learned::New
    }

    /// Fade memories and fold the faintest away when over budget. Permanent
    /// memories and anything involving the player fade far more slowly.
    pub fn fade(&mut self, player: Option<&CharacterId>, budget: usize) {
        for e in &mut self.episodes {
            if e.permanent {
                continue;
            }
            let involves_player =
                player.is_some_and(|p| &e.actor == p || e.target.as_ref() == Some(p));
            e.salience *= if involves_player { 0.998 } else { 0.985 };
        }
        if self.episodes.len() > budget {
            self.episodes.sort_by(|a, b| {
                (b.permanent, b.salience * b.certainty)
                    .partial_cmp(&(a.permanent, a.salience * a.certainty))
                    .unwrap()
            });
            self.episodes.truncate(budget);
            self.episodes.sort_by_key(|e| (e.day, e.story));
        }
    }

    /// Everything `by` has said to them, oldest first.
    pub fn said_by(&self, by: &CharacterId) -> &[Said] {
        self.said.get(by).map_or(&[], Vec::as_slice)
    }

    /// Take over what an older save kept of the words of `by`.
    pub fn adopt_sayings(&mut self, by: &CharacterId) {
        for (day, words) in std::mem::take(&mut self.sayings) {
            self.hear(
                by,
                Said {
                    day,
                    first: None,
                    times: 1,
                    words,
                    act: Act::Tell,
                    stance: Stance::Engaged,
                    felt: 0.0,
                    live: 0.0,
                    touch: None,
                    denied: false,
                    told: Vec::new(),
                },
            );
        }
    }

    /// Remember what `by` said or did just now. Returns how often they have
    /// said just that, this time included.
    pub fn hear(&mut self, by: &CharacterId, said: Said) -> u32 {
        if !self.said.contains_key(by) {
            self.said.insert(by.clone(), Vec::new());
        }
        let list = self.said.get_mut(by).expect("inserted above");
        let same = |old: &Said| {
            old.touch == said.touch
                && old.denied == said.denied
                && if said.words.is_empty() || said.touch.is_some() {
                    old.day == said.day && same_words(&old.words, &said.words)
                } else {
                    same_words(&old.words, &said.words)
                }
        };
        // The newest stand last: what is said again was mostly said lately.
        if let Some(at) = list.iter().rposition(same) {
            let mut old = list.remove(at);
            // Said once more it is news again.
            if old.day != said.day {
                old.told.clear();
            }
            old.first = Some(old.first.unwrap_or(old.day)).filter(|d| *d != said.day);
            old.day = said.day;
            old.times += 1;
            old.felt = 0.4 * old.felt + 0.6 * said.felt;
            old.live = old.live.max(said.live);
            old.stance = said.stance;
            old.act = said.act;
            let times = old.times;
            list.push(old);
            times
        } else {
            list.push(said);
            1
        }
    }

    /// Keep no more than `budget` lines of `by`: the faintest go first.
    pub fn keep_lines(&mut self, by: &CharacterId, budget: usize) {
        let Some(list) = self.said.get_mut(by) else {
            return;
        };
        while list.len() > budget {
            // The newest is never the one to go.
            let faintest = list[..list.len() - 1]
                .iter()
                .enumerate()
                .min_by(|(_, x), (_, y)| {
                    let depth = |s: &Said| s.felt.abs() + s.live;
                    depth(x).total_cmp(&depth(y))
                })
                .map(|(i, _)| i);
            match faintest {
                Some(i) => list.remove(i),
                None => break,
            };
        }
    }

    /// Somebody told them what somebody else said.
    pub fn hears_of(&mut self, h: Hearsay) {
        let known = self
            .hearsay
            .iter_mut()
            .find(|k| k.by == h.by && k.from == h.from && same_words(&k.words, &h.words));
        if let Some(k) = known {
            *k = h;
            return;
        }
        if self.hearsay.len() >= HEARSAY {
            let faintest = self
                .hearsay
                .iter()
                .enumerate()
                .min_by(|(_, x), (_, y)| {
                    (x.day, x.felt.abs())
                        .partial_cmp(&(y.day, y.felt.abs()))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(i, _)| i);
            if let Some(i) = faintest {
                self.hearsay.remove(i);
            }
        }
        self.hearsay.push(h);
    }

    /// They have asked about it now.
    pub fn asked(&mut self, h: &Hearsay) {
        for k in self
            .hearsay
            .iter_mut()
            .filter(|k| k.by == h.by && same_words(&k.words, &h.words))
        {
            k.asked = true;
        }
    }

    /// How often the two have done this today.
    pub fn touched(&self, by: &CharacterId, touch: Touch, day: i64) -> u32 {
        self.today(by, day)
            .filter(|s| s.touch == Some(touch) && !s.denied)
            .count() as u32
    }

    /// How often `by` was told no today when they wanted to touch them.
    pub fn pressed(&self, by: &CharacterId, day: i64) -> u32 {
        self.today(by, day).filter(|s| s.denied).count() as u32
    }

    /// What `by` said and did today, the newest first, each as often as it
    /// was today.
    fn today(&self, by: &CharacterId, day: i64) -> impl Iterator<Item = &Said> {
        self.said_by(by)
            .iter()
            .rev()
            .take_while(move |s| s.day == day)
            .flat_map(|s| std::iter::repeat_n(s, s.times.min(9) as usize))
    }

    /// How the words of `by` have felt all in all, `[-1, 1]`. What went deep
    /// counts for years, what did not for weeks.
    pub fn tone(&self, by: &CharacterId, day: i64, rules: &WordRules) -> f32 {
        let sum: f32 = self
            .said_by(by)
            .iter()
            .filter(|s| s.felt != 0.0)
            .map(|s| {
                let deep = s.felt.abs().min(1.0);
                let lasts = rules.tone_days + (rules.tone_deep_days - rules.tone_days) * deep;
                let age = (day - s.day).max(0) as f32;
                s.felt * (s.times.min(4) as f32).sqrt() * (-age / lasts).exp()
            })
            .sum();
        (sum * rules.tone_gain).tanh()
    }

    /// Earlier words of `by` that these bring back, the nearest first.
    pub fn recall<'a>(
        &'a self,
        by: &CharacterId,
        tokens: &[String],
        day: i64,
        limit: usize,
    ) -> Vec<&'a Said> {
        let keys: Vec<(&str, f32)> = tokens
            .iter()
            .filter(|t| !lang::is_function_word(t))
            .map(|t| lang::stem_id(t))
            .filter(|t| t.len() >= 3)
            .map(|t| (t, (t.len() as f32 / 5.0).min(1.6)))
            .collect();
        let mut found: Vec<(f32, &Said)> = self
            .said_by(by)
            .iter()
            .filter(|s| !s.words.is_empty())
            .filter_map(|s| {
                let words = s.words.to_lowercase();
                let shared: f32 = keys
                    .iter()
                    .filter(|(k, _)| words.contains(k))
                    .map(|(_, w)| w)
                    .sum();
                let age = (day - s.day).max(0) as f32;
                (shared > 0.0).then(|| (shared + 0.8 * s.felt.abs() - 0.002 * age.min(200.0), s))
            })
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.day.cmp(&a.1.day)));
        found.truncate(limit);
        found.into_iter().map(|(_, s)| s).collect()
    }

    /// The words of `by` that went deepest and still do, the deepest first.
    pub fn deepest(&self, by: &CharacterId, day: i64, limit: usize) -> Vec<&Said> {
        let mut found: Vec<(f32, &Said)> = self
            .said_by(by)
            .iter()
            .filter(|s| !s.words.is_empty())
            .map(|s| {
                let age = (day - s.day).max(0) as f32;
                let deep = s.felt.abs() + 0.3 * s.live;
                (
                    deep * (-age / (30.0 + 400.0 * deep)).exp() + 0.1 / (1.0 + age),
                    s,
                )
            })
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.day.cmp(&a.1.day)));
        found.truncate(limit);
        found.into_iter().map(|(_, s)| s).collect()
    }

    /// The most vivid memories about someone, newest first among equals.
    pub fn about<'a>(&'a self, who: &'a CharacterId, limit: usize) -> Vec<&'a Episode> {
        let mut found: Vec<&Episode> = self
            .episodes
            .iter()
            .filter(|e| &e.actor == who || e.target.as_ref() == Some(who))
            .collect();
        found.sort_by(|a, b| {
            (b.salience * b.certainty)
                .total_cmp(&(a.salience * a.certainty))
                .then(b.day.cmp(&a.day))
        });
        found.truncate(limit);
        found
    }

    /// Record a conversation theme tag (keeps the last `MAX_RECENT_THEMES`).
    pub fn note_theme(&mut self, theme: &str) {
        let tag = theme.trim().to_lowercase();
        if tag.is_empty() {
            return;
        }
        self.recent_themes.push(tag);
        if self.recent_themes.len() > MAX_RECENT_THEMES {
            let excess = self.recent_themes.len() - MAX_RECENT_THEMES;
            self.recent_themes.drain(..excess);
        }
    }

    /// Count how many times `theme` appeared in the last `window` theme entries.
    pub fn recent_theme_hits(&self, theme: &str, window: usize) -> usize {
        let tag = theme.trim().to_lowercase();
        self.recent_themes
            .iter()
            .rev()
            .take(window)
            .filter(|t| t.as_str() == tag)
            .count()
    }

    fn stems_of(tokens: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        for t in tokens {
            let low = t.to_lowercase();
            if low.len() < 3
                || lang::is_function_word(&low)
                || TOPIC_STOPWORDS.contains(&low.as_str())
            {
                continue;
            }
            let stem = lang::stem_id(&low).to_owned();
            if stem.len() >= 3 && !TOPIC_STOPWORDS.contains(&stem.as_str()) && !out.contains(&stem) {
                out.push(stem);
            }
        }
        out
    }

    fn keyword_match(thread: &TopicThread, stems: &[String]) -> (usize, usize) {
        let mut shared = 0_usize;
        let mut strong = 0_usize;
        for s in stems {
            if thread.keywords.iter().any(|k| k == s) {
                shared += 1;
                if s.len() >= 4 {
                    strong += 1;
                }
            }
        }
        (shared, strong)
    }

    /// Find a remembered topic thread matching `tokens`, preferring threads
    /// developed with `with`, then newest and deepest.
    pub fn matching_topic(&self, with: &CharacterId, tokens: &[String]) -> Option<&TopicThread> {
        let stems = Self::stems_of(tokens);
        if stems.is_empty() || self.topics.is_empty() {
            return None;
        }
        self.topics
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let (shared, strong) = Self::keyword_match(t, &stems);
                if shared >= 2 || strong >= 1 {
                    let same_person = usize::from(t.with == *with);
                    Some(((same_person, shared, t.depth, t.last_day, i), t))
                } else {
                    None
                }
            })
            .max_by_key(|(score, _)| *score)
            .map(|(_, t)| t)
    }

    /// Record or develop a topic thread using both the partner's input and
    /// this person's own response so neutral/creative discussions persist.
    pub fn develop_topic(
        &mut self,
        with: &CharacterId,
        day: i64,
        player_text: &str,
        tokens: &[String],
        npc_reply: &str,
        is_player: bool,
    ) -> Option<(String, u32)> {
        let stems = Self::stems_of(tokens);
        let extracted = extract_topic(player_text, tokens);
        let existing = if stems.is_empty() {
            None
        } else {
            self.topics.iter().rposition(|t| {
                let (shared, strong) = Self::keyword_match(t, &stems);
                t.with == *with && (shared >= 2 || strong >= 1)
            })
        };

        if let Some(idx) = existing {
            let mut thread = self.topics.remove(idx);
            thread.depth = thread.depth.saturating_add(1);
            thread.last_day = day;
            if !player_text.trim().is_empty() {
                thread.player_said = clip_chars(player_text, 96);
            }
            if !npc_reply.trim().is_empty() {
                thread.npc_thought = clip_chars(npc_reply, 110);
            }
            for s in stems {
                if thread.keywords.len() >= 6 {
                    break;
                }
                if !thread.keywords.contains(&s) {
                    thread.keywords.push(s);
                }
            }
            thread.shared_with.clear();
            let result = (thread.label.clone(), thread.depth);
            self.topics.push(thread);
            return Some(result);
        }

        let (label, keywords) = extracted?;
        let thread = TopicThread {
            label: label.clone(),
            keywords,
            with: with.clone(),
            last_day: day,
            depth: 1,
            player_said: clip_chars(player_text, 96),
            npc_thought: clip_chars(npc_reply, 110),
            shared_with: Vec::new(),
        };
        if self.topics.len() >= MAX_TOPICS {
            // Evict oldest, lowest-depth non-`with` thread first (or oldest overall).
            let victim = self
                .topics
                .iter()
                .enumerate()
                .min_by_key(|(i, t)| {
                    let keep_player = usize::from(is_player && t.with == *with);
                    (keep_player, t.depth, t.last_day, *i)
                })
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.topics.remove(victim);
        }
        self.topics.push(thread);
        Some((label, 1))
    }

    /// Return up to `limit` most recent/deepest topic threads with `with`.
    pub fn topics_with(&self, with: &CharacterId, limit: usize) -> Vec<&TopicThread> {
        let mut found: Vec<(usize, &TopicThread)> = self
            .topics
            .iter()
            .enumerate()
            .filter(|(_, t)| t.with == *with)
            .collect();
        found.sort_by_key(|(i, t)| std::cmp::Reverse((t.last_day, t.depth, *i)));
        found.truncate(limit);
        found.into_iter().map(|(_, t)| t).collect()
    }

    /// Return up to `limit` most recent topic threads originating from someone else.
    pub fn other_topics(&self, exclude: &CharacterId, limit: usize) -> Vec<&TopicThread> {
        let mut found: Vec<(usize, &TopicThread)> = self
            .topics
            .iter()
            .enumerate()
            .filter(|(_, t)| t.with != *exclude)
            .collect();
        found.sort_by_key(|(i, t)| std::cmp::Reverse((t.last_day, t.depth, *i)));
        found.truncate(limit);
        found.into_iter().map(|(_, t)| t).collect()
    }

    /// Mark a topic originally discussed with `with` as already shared with `listener`.
    pub fn mark_topic_shared(&mut self, with: &CharacterId, label: &str, listener: &CharacterId) {
        if let Some(t) = self
            .topics
            .iter_mut()
            .find(|t| t.with == *with && t.label == label)
            && !t.shared_with.contains(listener)
        {
            t.shared_with.push(listener.clone());
        }
    }

    /// Adopt a topic thread heard from another villager into memory so it can
    /// resurface in future conversations with the player or others.
    pub fn adopt_shared_topic(
        &mut self,
        from: &CharacterId,
        player: Option<&CharacterId>,
        day: i64,
        thread: &TopicThread,
    ) {
        if let Some(existing) = self.topics.iter_mut().find(|t| {
            t.label == thread.label || Self::keyword_match(t, &thread.keywords).0 >= 2
        }) {
            existing.last_day = existing.last_day.max(day);
            existing.depth = existing.depth.max(thread.depth);
            if existing.npc_thought.is_empty() {
                existing.npc_thought = thread.npc_thought.clone();
            }
            return;
        }
        let mut adopted = thread.clone();
        adopted.with = from.clone();
        adopted.last_day = day;
        adopted.shared_with = vec![from.clone()];
        if self.topics.len() >= MAX_TOPICS {
            let victim = self
                .topics
                .iter()
                .enumerate()
                .min_by_key(|(i, t)| {
                    let keep_player = usize::from(player.is_some_and(|p| t.with == *p));
                    (keep_player, t.depth, t.last_day, *i)
                })
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.topics.remove(victim);
        }
        self.topics.push(adopted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(story: u64, actor: &str, salience: f32, source: Source) -> Episode {
        Episode {
            story,
            day: story as i64,
            deed: Deed::Theft,
            actor: actor.into(),
            target: None,
            source,
            certainty: 0.5,
            salience,
            feeling: -0.5,
            permanent: false,
            note: String::new(),
        }
    }

    #[test]
    fn same_story_strengthens_instead_of_duplicating() {
        let mut m = Memory::default();
        let player: CharacterId = "player".into();
        assert!(matches!(
            m.learn(ep(1, "player", 0.5, Source::Rumour), Some(&player)),
            Learned::New
        ));
        assert!(matches!(
            m.learn(ep(1, "player", 0.9, Source::Witnessed), Some(&player)),
            Learned::Reinforced
        ));
        assert_eq!(m.episodes.len(), 1);
        assert!(m.episodes[0].certainty > 0.5);
        assert_eq!(m.episodes[0].source, Source::Witnessed);
        assert_eq!(m.player.count(Deed::Theft), 1);
    }

    #[test]
    fn faint_memories_fold_away_but_the_ledger_stays() {
        let mut m = Memory::default();
        let player: CharacterId = "player".into();
        for k in 0..50 {
            let actor = if k == 0 { "player" } else { "other" };
            m.learn(
                ep(k, actor, 0.1 + k as f32 / 100.0, Source::Witnessed),
                Some(&player),
            );
        }
        m.fade(Some(&player), 10);
        assert_eq!(m.episodes.len(), 10);
        assert_eq!(m.player.count(Deed::Theft), 1);
    }

    #[test]
    fn topic_threads_extract_evolve_and_survive_serde_roundtrip() {
        let mut m = Memory::default();
        let aru: CharacterId = "aru".into();
        let sena: CharacterId = "sena".into();

        // Plain greeting yields no topic thread.
        let greet_tokens = lang::tokenize("Halo selamat pagi apa kabar?");
        assert!(extract_topic("Halo selamat pagi apa kabar?", &greet_tokens).is_none());

        // Neutral interesting topic creates a thread even with low emotional weight.
        let line1 = "Bagaimana kalau kita bangun jembatan batu di sungai?";
        let t1 = lang::tokenize(line1);
        let dev1 = m.develop_topic(
            &aru,
            3,
            line1,
            &t1,
            "Ide bagus, batu di hulu cukup kuat untuk menahan arus.",
            true,
        );
        assert_eq!(dev1.as_ref().map(|(_, d)| *d), Some(1));
        assert!(m.topics[0].label.contains("jembatan"));

        // Follow-up develops the same thread and increments depth.
        let line2 = "Jembatan itu bisa dipakai saat banjir datang.";
        let t2 = lang::tokenize(line2);
        let dev2 = m.develop_topic(
            &aru,
            4,
            line2,
            &t2,
            "Kalau begitu tiangnya harus kita tancapkan lebih dalam.",
            true,
        );
        assert_eq!(dev2.as_ref().map(|(_, d)| *d), Some(2));
        assert_eq!(m.topics.len(), 1);
        assert_eq!(m.topics[0].depth, 2);

        // Sharing & round-trip serde check.
        m.note_theme("children");
        m.mark_topic_shared(&aru, &m.topics[0].label.clone(), &sena);
        assert_eq!(m.recent_theme_hits("children", 4), 1);
        assert!(m.matching_topic(&aru, &lang::tokenize("soal jembatan tadi")).is_some());

        let json = serde_json::to_string(&m).expect("serialize memory");
        let back: Memory = serde_json::from_str(&json).expect("deserialize memory");
        assert_eq!(back, m);

        // Backward compat: older JSON without topics/recent_themes still parses.
        let old = r#"{"episodes":[],"player":{"entries":{}},"promises":[]}"#;
        let old_m: Memory = serde_json::from_str(old).expect("old memory parses");
        assert!(old_m.topics.is_empty() && old_m.recent_themes.is_empty());
    }

    #[test]
    fn shared_topic_disambiguates_partner_and_protects_player_thread_on_eviction() {
        let mut m = Memory::default();
        let aru: CharacterId = "aru".into();
        let sena: CharacterId = "sena".into();
        let luma: CharacterId = "luma".into();

        // Two distinct threads sharing the exact same label.
        m.topics.push(TopicThread {
            label: "jembatan batu".into(),
            keywords: vec!["jembatan".into(), "batu".into()],
            with: sena.clone(),
            player_said: "soal jembatan".into(),
            npc_thought: String::new(),
            last_day: 1,
            depth: 1,
            shared_with: Vec::new(),
        });
        m.topics.push(TopicThread {
            label: "jembatan batu".into(),
            keywords: vec!["jembatan".into(), "batu".into()],
            with: aru.clone(),
            player_said: "bangun jembatan".into(),
            npc_thought: String::new(),
            last_day: 1,
            depth: 1,
            shared_with: Vec::new(),
        });
        m.mark_topic_shared(&aru, "jembatan batu", &luma);
        assert!(m.topics[0].shared_with.is_empty());
        assert_eq!(m.topics[1].shared_with, vec![luma.clone()]);

        // Fill up to MAX_TOPICS where the player thread has lowest depth/day.
        for i in 2..MAX_TOPICS {
            m.topics.push(TopicThread {
                label: format!("topik {i}"),
                keywords: vec![format!("kw{i}")],
                with: sena.clone(),
                player_said: String::new(),
                npc_thought: String::new(),
                last_day: 10 + i as i64,
                depth: 3,
                shared_with: Vec::new(),
            });
        }
        let incoming = TopicThread {
            label: "topik baru".into(),
            keywords: vec!["baru".into()],
            with: luma.clone(),
            player_said: String::new(),
            npc_thought: String::new(),
            last_day: 20,
            depth: 2,
            shared_with: Vec::new(),
        };
        m.adopt_shared_topic(&luma, Some(&aru), 20, &incoming);
        assert!(
            m.topics.iter().any(|t| t.with == aru),
            "player thread must not be evicted before NPC-only threads"
        );
        assert!(
            m.topics.iter().any(|t| t.label == "topik baru"),
            "incoming thread should be adopted"
        );
        assert!(
            !m.topics
                .iter()
                .any(|t| t.with == sena && t.label == "jembatan batu"),
            "lowest-depth NPC thread should have been evicted"
        );
    }
}
