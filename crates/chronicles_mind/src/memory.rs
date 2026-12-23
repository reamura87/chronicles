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
}
