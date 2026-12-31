//! Acting on the visible line and on the other person's delivery. These
//! offsets never become a feeling, a relationship or a simulation event.
use super::{
    Act, Cue, Entry, Session,
    figure::Direction,
    hash_str,
    style::{self, Persona},
};
use bevy::prelude::*;
use chronicles_motion::math::{reach, swell};

#[derive(Default)]
struct Word {
    stress: f32,
    question: f32,
    emphasis: f32,
}

/// Character offsets come from the speech playhead. Keep byte indices only
/// for borrowing the word to hash, including when it contains non-ASCII text.
fn word(text: &str, shown: f32) -> Word {
    let at = shown as usize;
    let mut start = 0;
    let mut first = 0;
    let mut chars = text.char_indices();
    for (i, (byte, c)) in chars.by_ref().take(at).enumerate() {
        if !c.is_alphanumeric() {
            start = i + 1;
            first = byte + c.len_utf8();
        }
    }
    let Some((_, current)) = chars.next() else {
        return Word::default();
    };
    if !current.is_alphanumeric() {
        return Word::default();
    }
    let mut count = at - start + 1;
    let mut end = text.len();
    let mut mark = None;
    for (byte, c) in chars {
        if !c.is_alphanumeric() {
            end = byte;
            mark = Some(c);
            break;
        }
        count += 1;
    }
    let last = matches!(mark, None | Some('.' | ',' | '!' | '?' | ';' | ':'));
    let draw = style::unit(hash_str(&text[first..end]), start as u64, 81);
    let chance = match (count >= 5, last) {
        (true, true) => 0.8,
        (true, false) | (false, true) => 0.42,
        (false, false) => 0.04,
    };
    let phase = (shown - start as f32) / count as f32;
    let peak = (phase * std::f32::consts::PI).sin();
    let stress = if draw <= chance {
        (0.6 + 0.4 * draw / chance) * peak
    } else {
        0.
    };
    Word {
        stress,
        question: if mark == Some('?') {
            reach(phase * 1.6)
        } else {
            0.
        },
        emphasis: if mark == Some('!') { peak } else { 0. },
    }
}

/// Let vowels retain the expression. Only the speech track owns lip closure.
pub(super) fn say(d: &mut Direction, who: Persona, entry: &Entry, shown: f32) {
    let w = word(&entry.text, shown);
    let e = &mut d.mood;
    let side = if who.seed & 1 == 0 { 1. } else { -1. };
    let k = 0.7 + 0.3 * who.quick;
    let rise = w.question * k;
    d.stress = w.stress.max(w.emphasis).max(0.5 * rise);
    e.arch += Vec2::new(0.43 + 0.24 * side, 0.43 - 0.24 * side) * rise;
    e.brow += 0.24 * rise;
    e.lids += 0.12 * rise;
    e.head.z += 0.28 * side * rise;
    e.head.x -= 0.18 * rise;
    e.knit += 0.24 * w.emphasis;
    e.flare += 0.33 * w.emphasis;
    if !d.voiced {
        // Recorded pitch and attacks already have their own facial accents.
        e.inner += (0.12 - 0.25 * e.knit) * d.stress;
        e.squint += 0.09 * d.stress;
        e.dimple += 0.2 * e.smile.max(0.) * d.stress;
    }
}

#[derive(Default)]
pub(super) struct Listener {
    turn: Option<(usize, usize, Cue, u64)>,
    age: f32,
}

impl Listener {
    /// Respond once per line or change in the speaker's expression.
    /// A held consonant or a pause within the line cannot restart the nod.
    pub fn hear(&mut self, source: usize, s: &Session, dt: f32) {
        let a = s.worn();
        let turn = (source, s.log.len(), a.cue, a.variant);
        if self.turn != Some(turn) {
            self.turn = Some(turn);
            self.age = 0.;
        } else {
            self.age += dt;
        }
    }

    pub fn react(&self, d: &mut Direction, who: Persona, other: Act, own: f32) {
        Self::react_at(self.age, d, who, other, own);
    }

    pub fn react_at(age: f32, d: &mut Direction, who: Persona, other: Act, own: f32) {
        use Cue::*;
        let t = age - (0.10 + 0.18 * (1. - who.quick));
        if !(0. ..1.6).contains(&t) {
            return;
        }
        let side = if who.seed & 2 == 0 { 1. } else { -1. };
        let k = other.strength.clamp(0., 1.) * (1. - 0.72 * own.clamp(0., 1.));
        let eyes = swell(t, 0., 0.16, 0.48, 0.66) * k;
        let face = swell(t, 0.09, 0.26, 0.65, 0.77) * k;
        let nod = swell(t, 0.14, 0.29, 0.46, 0.45) * k;
        let e = &mut d.mood;
        match other.cue {
            Smile | Laugh | Grateful | Relieved | Love | Proud => {
                e.squint += 0.20 * eyes;
                e.smile += 0.40 * face;
                e.dimple += 0.36 * face;
                e.head.x += 0.30 * nod;
                e.head.z += side * 0.14 * face;
            }
            Sad | Cry | Pain | Worried | Afraid | Ashamed | Pleading => {
                e.inner += 0.42 * eyes;
                e.arch -= Vec2::splat(0.27 * eyes);
                e.knit += 0.30 * eyes;
                e.chin += 0.34 * face;
                e.smile -= 0.23 * face;
                e.head.z += side * 0.26 * face;
                e.head.x += 0.19 * nod;
            }
            Angry | Annoyed | Disgust | Jealous | Surprised => {
                e.lids += 0.34 * eyes;
                e.knit += 0.36 * face;
                e.press += 0.28 * face;
                e.head.x -= 0.26 * nod;
                e.head.y += side * 0.16 * face;
            }
            _ => {
                e.arch += Vec2::new(0.17 + 0.22 * side, 0.17 - 0.22 * side) * eyes;
                e.head.x += 0.16 * nod;
            }
        }
    }
}

pub(super) fn exert(d: &mut Direction, winded: f32) {
    if d.down.is_some() || d.fixed.is_some() || d.buried || d.cough.is_some() {
        return;
    }
    let effort = d
        .act
        .map_or(0., |a| a.act.effort(a.age) * a.strength.clamp(0., 1.));
    let e = &mut d.mood;
    e.flare = e.flare.max(0.52 * winded + 0.52 * effort);
    e.knit = e.knit.max(0.76 * effort);
    e.squint = e.squint.max(0.44 * effort);
    e.brow -= 0.19 * effort;
    if !d.voiced && !d.articulating && d.speech == 0. {
        e.press = e.press.max(0.68 * effort);
        e.chin = e.chin.max(0.38 * effort);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::face::Expression;

    fn actor() -> Persona {
        Persona {
            seed: 731,
            quick: 0.6,
            seeds: default(),
        }
    }

    #[test]
    fn word_beats_follow_characters_and_leave_closures_alone() {
        let line = Entry::said("Éli, benarkah? Pergi!".to_owned());
        let mut d = Direction::default();
        say(&mut d, actor(), &line, 11.);
        assert!(d.mood.arch.x != d.mood.arch.y && d.mood.brow > 0.);
        assert_eq!(d.mood.open, 0.);
        assert_eq!(word(&line.text, 13.).stress, 0.);
        assert!(word(&line.text, 17.5).emphasis > 0.99);
        assert_eq!(word(&line.text, 100.).stress, 0.);
    }

    #[test]
    fn listening_is_delayed_individual_and_never_moves_the_jaw() {
        let play = |age, cue, own| {
            let mut d = Direction::default();
            Listener { age, turn: None }.react(&mut d, actor(), Act::plain(cue, 1., 0), own);
            d.mood
        };
        assert_eq!(play(0., Cue::Smile, 0.), Expression::default());
        assert_eq!(play(2., Cue::Smile, 0.), Expression::default());
        let early = play(0.25, Cue::Sad, 0.);
        assert!(early.inner > 0. && early.head == Vec3::ZERO);
        let smile = play(0.65, Cue::Smile, 0.);
        assert!(smile.smile > play(0.65, Cue::Smile, 1.).smile);
        assert!(smile.head.x > 0. && smile.dimple > 0.);
        assert!(play(0.65, Cue::Angry, 0.).head.x < 0.);
        assert_eq!(smile.open, 0.);
    }
}
