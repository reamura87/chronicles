//! What a person remembers: episodes with provenance, a permanent ledger
//! of the player's deeds, promises and things said.
use crate::deed::Deed;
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

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub episodes: Vec<Episode>,
    pub player: Ledger,
    pub promises: Vec<Promise>,
    /// Memorable things the player said, newest last: (day, words).
    pub sayings: Vec<(i64, String)>,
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
        if self.sayings.len() > 24 {
            let cut = self.sayings.len() - 24;
            self.sayings.drain(..cut);
        }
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
