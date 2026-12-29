//! Quickness of mind: how fast a person follows what is said and how well
//! they answer. Nothing new is saved. It is worked out from an inborn share
//! (keyed by the person's looks and id, so it is the same after every load),
//! their curiosity and inventiveness, the learning their work asks for, and
//! their age.
//!
//! A conversation uses it three ways: how long the person takes before
//! answering ([`pause`]), how fast they speak ([`pace`]), and how they are
//! described to the voice ([`manner`]).
use crate::person::Person;
use crate::personality::Facet;
use crate::rand::{hash_str, roll};
use crate::soul::Emotion;
use crate::work::{Trade, job};
use chronicles_time::GameDate;

/// Below this a person is slow-witted.
pub const SLOW: f32 = 0.35;
/// Above this a person is sharp.
pub const SHARP: f32 = 0.65;
/// The longest an ordinary or sharp person takes before answering, in seconds.
pub const ORDINARY_PAUSE: f32 = 0.9;
/// The longest a slow person takes before answering, in seconds.
pub const SLOW_PAUSE: f32 = 1.6;

/// Nobody answers sooner: in talk, people leave about a fifth of a second.
pub const LEAST_PAUSE: f32 = 0.2;

const BORN: u64 = 0x5717;
const LINE: u64 = 0x5718;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wit {
    Slow,
    Ordinary,
    Sharp,
}

impl Wit {
    pub fn of(quickness: f32) -> Wit {
        match quickness {
            q if q < SLOW => Wit::Slow,
            q if q > SHARP => Wit::Sharp,
            _ => Wit::Ordinary,
        }
    }
}

fn key(p: &Person) -> u64 {
    p.looks ^ hash_str(&p.id.0)
}

fn facet_or(p: &Person, facet: Facet, broad: f32) -> f32 {
    if p.psyche.formed {
        p.psyche.facet(facet)
    } else {
        broad
    }
}

/// How quick a person's mind is, from 0 (very slow) to 1 (very sharp). Most
/// people are near the middle; about one in eight is slow and one in eight
/// is sharp.
pub fn quickness(p: &Person, today: GameDate) -> f32 {
    // Three draws averaged: a bell around the middle.
    let born = (0..3).map(|k| roll(key(p), &[BORN, k])).sum::<f32>() / 3.0;
    let curious = 0.6 * facet_or(p, Facet::Inquisitiveness, p.traits.openness)
        + 0.4 * facet_or(p, Facet::Creativity, p.traits.openness);
    let trade = p.job.as_deref().and_then(job).map(|j| j.trade);
    let trained = match trade {
        Some(Trade::Learning) => 0.07,
        Some(Trade::Rule | Trade::Faith | Trade::Commerce) => 0.04,
        _ => 0.0,
    } + 0.04 * (p.skill - 0.5);
    let age = p.age(today) as f32;
    let years = if age < 14.0 {
        -0.25 * (14.0 - age) / 14.0
    } else if age > 62.0 {
        -0.12 * ((age - 62.0) / 25.0).min(1.0)
    } else {
        0.0
    };
    (0.7 * born + 0.3 * curious + trained + years).clamp(0.0, 1.0)
}

/// Seconds a person takes before answering a line. Ordinary and sharp people
/// answer within [`ORDINARY_PAUSE`]; the slow take longer, but never more
/// than [`SLOW_PAUSE`]. The careful pause a little longer, anger answers
/// quickly, fear and shame hesitate. `line` varies it a little from line to
/// line.
pub fn pause(p: &Person, today: GameDate, line: u64) -> f32 {
    let quick = quickness(p, today);
    let mut t = 0.3 + 1.15 * (1.0 - quick).powi(2);
    t += 0.15 * (facet_or(p, Facet::Prudence, p.traits.conscientiousness) - 0.5);
    match p.affect.dominant() {
        Some((Emotion::Anger, v)) => t -= 0.15 * v,
        Some((Emotion::Fear | Emotion::Shame, v)) => t += 0.25 * v,
        _ => {}
    }
    t *= 0.82 + 0.36 * roll(key(p), &[LINE, line]);
    let longest = if Wit::of(quick) == Wit::Slow {
        SLOW_PAUSE
    } else {
        ORDINARY_PAUSE
    };
    t.clamp(LEAST_PAUSE, longest)
}

/// Letters a second as the person speaks: the quick and lively faster, the
/// slow and quiet slower.
pub fn pace(p: &Person, today: GameDate) -> f32 {
    let lively = facet_or(p, Facet::Liveliness, p.traits.extraversion);
    (30.0 + 16.0 * quickness(p, today) + 10.0 * (lively - 0.5)).clamp(26.0, 50.0)
}

/// How the person thinks and answers, for the voice's dossier.
pub fn manner(quickness: f32) -> &'static str {
    match Wit::of(quickness) {
        Wit::Slow => {
            "Slow-witted: needs a moment to follow, misses hints, wordplay and irony, and answers \
in short, plain sentences, sometimes only the part they understood."
        }
        Wit::Ordinary => "Ordinary wits: follows plain talk well and answers sensibly.",
        Wit::Sharp => {
            "Sharp-witted: grasps at once what is meant and what is left unsaid, and answers exactly \
what was asked with a concrete, well-reasoned point."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Society;
    use crate::culture::CultureKey;
    use crate::era::Era;
    use crate::lang::Lang;

    #[test]
    fn a_person_takes_a_little_more_or_less_time_over_each_line() {
        let s = Society::generate(11, Era::Medieval, CultureKey::RiverCurrent, 60, Lang::Id);
        for p in s.people.iter().filter(|p| p.alive()) {
            let lines = [
                "Selamat pagi, Sena. Bagaimana kabarmu hari ini?",
                "Kalau hujan deras begini, apa yang kamu khawatirkan?",
                "Halo",
            ];
            let pauses: Vec<f32> = lines
                .iter()
                .enumerate()
                .map(|(i, l)| pause(p, s.date, crate::rand::hash_str(l) ^ (2 * i as u64 + 2)))
                .collect();
            let spread = pauses.iter().cloned().fold(0.0, f32::max)
                - pauses.iter().cloned().fold(f32::MAX, f32::min);
            eprintln!("{pauses:?}");
            assert!(spread > 0.005 || pauses[0] >= ORDINARY_PAUSE, "{pauses:?}");
        }
    }

    #[test]
    fn most_people_are_ordinary_and_the_slow_take_longer_but_not_too_long() {
        let s = Society::generate(11, Era::Medieval, CultureKey::RiverCurrent, 400, Lang::Id);
        let adults: Vec<&Person> = s
            .people
            .iter()
            .filter(|p| p.alive() && p.age(s.date) >= 18)
            .collect();
        assert!(adults.len() > 100);
        let count = |w: Wit| {
            adults
                .iter()
                .filter(|p| Wit::of(quickness(p, s.date)) == w)
                .count() as f32
                / adults.len() as f32
        };
        let (slow, sharp) = (count(Wit::Slow), count(Wit::Sharp));
        assert!((0.04..0.25).contains(&slow), "slow share {slow}");
        assert!((0.04..0.25).contains(&sharp), "sharp share {sharp}");
        let mean = |w: Wit| {
            let pauses: Vec<f32> = adults
                .iter()
                .filter(|p| Wit::of(quickness(p, s.date)) == w)
                .flat_map(|p| (0..8).map(|line| pause(p, s.date, line)))
                .collect();
            for t in &pauses {
                let longest = if w == Wit::Slow {
                    SLOW_PAUSE
                } else {
                    ORDINARY_PAUSE
                };
                assert!((LEAST_PAUSE..=longest).contains(t), "{w:?} paused {t}");
            }
            pauses.iter().sum::<f32>() / pauses.len() as f32
        };
        let (slow, ordinary, sharp) = (mean(Wit::Slow), mean(Wit::Ordinary), mean(Wit::Sharp));
        assert!(
            slow > ordinary + 0.2 && ordinary > sharp,
            "{slow} {ordinary} {sharp}"
        );
        for p in &adults {
            let pace = pace(p, s.date);
            assert!((26.0..=50.0).contains(&pace));
            assert_eq!(quickness(p, s.date), quickness(p, s.date));
        }
    }

    #[test]
    fn each_kind_of_mind_is_described_to_the_voice() {
        assert!(manner(0.1).starts_with("Slow"));
        assert!(manner(0.5).starts_with("Ordinary"));
        assert!(manner(0.9).starts_with("Sharp"));
    }
}
