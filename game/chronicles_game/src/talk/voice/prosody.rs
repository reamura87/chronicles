//! Indonesian pronunciation and phrasing. Work on the original character
//! indices so caption offsets and performance marks survive pronunciation.
use super::Cue;

pub(super) fn vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'ə' | 'ɛ' | 'ɪ' | 'ʊ' | 'ɔ')
}

fn is_word(word: &[char], choices: &[&str]) -> bool {
    choices
        .iter()
        .any(|s| s.len() == word.len() && word.iter().copied().eq(s.chars()))
}

fn e_sound(word: &[char], i: usize) -> char {
    // E is ambiguous in ordinary Indonesian spelling. Account for the
    // reduced first syllable in common words with two different e sounds.
    if is_word(word, &["kereta", "sepeda", "mereka", "tempel", "segel"]) {
        return if i == 1 { 'ə' } else { 'e' };
    }
    if is_word(word, &["ke", "se", "de"]) {
        return 'ə';
    }
    if is_word(word, &["ember"]) {
        return if i < 2 { 'ɛ' } else { 'ə' };
    }
    if is_word(
        word,
        &[
            "teh", "besok", "nenek", "bebek", "elok", "pesta", "enak", "lewat", "jelek", "es",
            "becek", "pendek", "benteng",
        ],
    ) {
        return 'ɛ';
    }
    if i + 1 == word.len()
        || is_word(
            word,
            &[
                "resep", "meja", "desa", "memang", "merah", "beda", "bebas", "boleh", "kakek",
                "aneh", "hebat", "ekor", "keju", "bengkel", "sate", "esok", "sena", "sore",
            ],
        )
    {
        return 'e';
    }
    if i + 2 == word.len() && !vowel(word[i + 1]) && word[..i].iter().copied().any(vowel) {
        'ɛ'
    } else {
        'ə'
    }
}

pub(super) fn sound(chars: &[char], at: usize) -> char {
    let Some(&c) = chars.get(at) else { return ' ' };
    let next = chars.get(at + 1).copied().unwrap_or(' ');
    if c == 'k' && !next.is_alphabetic() {
        return 'ʔ';
    }
    if c == 'q' {
        return 'k';
    }
    if !vowel(c) {
        return c;
    }
    let start = chars[..at]
        .iter()
        .rev()
        .take(24)
        .take_while(|c| c.is_alphabetic())
        .count();
    let end = chars[at..]
        .iter()
        .take(24)
        .take_while(|c| c.is_alphabetic())
        .count();
    let word = &chars[at - start..at + end];
    if c == 'e' {
        return e_sound(word, start);
    }
    // Offglides at the end of a syllable, but hiatus in air, baik, laut,
    // and verbal -i forms such as mulai and sukai.
    if start > 0 && end == 1 {
        match (word[start - 1], c) {
            ('a', 'i')
                if is_word(
                    word,
                    &[
                        "sampai", "sungai", "pantai", "pandai", "ramai", "damai", "bagai",
                        "sebagai", "pakai", "lantai", "santai", "kedai", "nilai", "petai",
                        "rantai", "cerai",
                    ],
                ) =>
            {
                return 'y';
            }
            ('a', 'u') if !is_word(word, &["bau", "mau"]) => return 'w',
            ('o', 'i') => return 'y',
            _ => {}
        }
    }
    // Lax high vowels in final closed syllables.
    if (end == 2 && !vowel(next)) || (end == 3 && word.ends_with(&['n', 'g'])) {
        return match c {
            'i' => 'ɪ',
            'u' => 'ʊ',
            'o' => 'ɔ',
            _ => c,
        };
    }
    c
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Delivery {
    pub pitch: f32,
    pub range: f32,
    pub effort: f32,
    pub air: f32,
    pub tempo: f32,
    pub pause: f32,
    pub tension: f32,
    pub tremor: f32,
    /// Lips drawn wide in a smile, or hanging when below zero.
    pub smile: f32,
    /// Blocks by which the last vowel of a phrase is drawn out.
    pub linger: f32,
}

impl Delivery {
    pub fn new((cue, strength): (Cue, f32)) -> Self {
        use Cue::*;
        // Pitch, register range, pressure, aspiration, duration, pause,
        // glottal tension, tremor. Blend from neutral for subtle moods.
        let (pitch, range, effort, air, tempo, pause, tension, tremor) = match cue {
            Smile | Smirk | Love | Grateful | Proud => {
                (0.13, 0.35, 0.06, 0.20, -0.05, -0.05, 0.02, 0.)
            }
            Laugh | Surprised => (0.24, 0.55, 0.16, 0.45, -0.10, 0.07, 0.15, 0.31),
            Worried | Afraid | Pleading | Cry => {
                (0.15, 0.30, -0.05, 0.95, -0.065, 0.24, 0.06, 0.78)
            }
            Angry | Annoyed | Disgust | Determined | Jealous => {
                (0.07, 0.40, 0.30, -0.22, -0.12, -0.28, 0.85, 0.14)
            }
            Tired | Sad | Ashamed | Shy => (-0.09, -0.12, -0.20, 0.95, 0.18, 0.38, -0.41, 0.24),
            Curious | Doubt | Confused => (0.08, 0.42, 0.01, 0.12, 0.02, 0.12, 0., 0.),
            Cold | Think => (-0.08, -0.43, -0.10, 0.08, 0.08, 0.23, -0.12, 0.),
            Relieved => (-0.035, 0.10, -0.07, 0.70, 0.10, 0.30, -0.28, 0.),
            // Through the teeth, with little breath behind it.
            Pain => (0.06, -0.08, -0.06, 0.62, 0.10, 0.34, 0.32, 0.47),
            _ => (0., 0., 0., 0., 0., 0., 0., 0.),
        };
        // A smile is heard: it shortens the mouth. Tender and sad people
        // draw out the ends of their phrases, angry ones bite them off.
        let (smile, linger) = match cue {
            Smile | Laugh => (1., 1.8),
            Love | Grateful | Relieved => (0.7, 2.6),
            Smirk | Proud => (0.6, 1.2),
            Pleading | Cry => (-0.4, 3.),
            Sad | Ashamed | Tired => (-0.8, 2.6),
            Shy => (0.3, 2.2),
            Curious | Surprised => (0.3, 1.4),
            Angry | Annoyed | Disgust => (-0.3, -0.6),
            _ => (0., 0.6),
        };
        let s = strength.clamp(0., 1.);
        Self {
            smile: smile * s,
            linger: linger * s,
            pitch: pitch * s,
            range: 1. + range * s,
            effort: 1. + effort * s,
            air: 1. + air * s,
            tempo: 1. + tempo * s,
            pause: 1. + pause * s,
            tension: tension * s,
            tremor: tremor * s,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Contour {
    pub accent: f32,
    pub base: f32,
    pub end: f32,
    /// How much longer than usual the sound lasts.
    pub stretch: f32,
}

fn boundary(c: char) -> bool {
    matches!(c, '.' | ',' | '?' | '!' | ':' | ';')
}

/// Words that lean on the next one. They are said quickly and hardly stressed.
fn leans(word: &[char]) -> bool {
    is_word(
        word,
        &[
            "di", "ke", "dan", "yang", "dari", "pun", "untuk", "dengan", "pada", "atau", "tapi",
            "karena", "kalau", "supaya", "biar", "seperti", "saat", "sambil", "waktu", "sudah",
            "akan", "bisa", "itu", "ini", "ya", "kok", "sih", "lah",
        ],
    )
}

/// Words before which people take the voice up a little and start afresh.
fn opens(word: &[char]) -> bool {
    is_word(
        word,
        &[
            "dan", "yang", "untuk", "dengan", "tapi", "atau", "karena", "kalau", "supaya", "biar",
            "seperti", "saat", "sambil", "waktu", "sebelum", "setelah",
        ],
    )
}

/// The part a word plays among the others up to the next punctuation.
#[derive(Clone, Copy)]
struct Part {
    /// How much it stands out, 1 where the sentence comes to its point.
    weight: f32,
    /// The voice stays up on its last syllable, for more is to come.
    lifts: bool,
    /// Sounds since the voice last started afresh.
    since: usize,
    /// Sounds of the sentence before that.
    before: usize,
    stretch: f32,
    step: f32,
}

impl Part {
    /// `at` lies in a word, or in the space before one.
    fn of(chars: &[char], at: usize) -> Self {
        let from = chars[..at].iter().rposition(|&c| boundary(c));
        let from = from.map_or(0, |i| i + 1);
        let to = chars[at..].iter().position(|&c| boundary(c));
        let to = to.map_or(chars.len(), |i| at + i);
        let mut plain = Self {
            weight: 1.,
            lifts: false,
            since: at - from,
            before: 0,
            stretch: 1.,
            step: 0.,
        };
        let (mut key, mut said, mut fresh) = (17_u32, 0, from);
        let mut start = from;
        while start < to {
            let len = chars[start..to]
                .iter()
                .position(|c| !c.is_alphabetic())
                .unwrap_or(to - start);
            if len == 0 {
                start += 1;
                continue;
            }
            let end = start + len;
            let word = &chars[start..end];
            if said >= 2 && opens(word) {
                (said, fresh) = (0, start);
            }
            // The same words are said the same way, and no two alike.
            for &c in word {
                key = (key ^ c as u32).wrapping_mul(0x0100_0193);
            }
            key ^= key >> 13;
            if at < end {
                let own = |n: u32| {
                    let v = (key ^ n).wrapping_mul(0x9e37_79b1);
                    (v >> 16) as f32 / 32_767.5 - 1.
                };
                let mut rest = chars[end..to]
                    .split(|c| !c.is_alphabetic())
                    .filter(|w| !w.is_empty());
                let next = rest.next();
                let alone = next.is_none() && fresh == from && said == 0;
                plain.since = at.saturating_sub(fresh);
                plain.before = fresh - from;
                if alone {
                    return plain;
                }
                let last = next.is_none();
                plain.lifts = said >= 1 && next.is_some_and(opens);
                let light = leans(word) && !last;
                plain.weight = if last {
                    1.45
                } else if plain.lifts {
                    1.2
                } else if light {
                    0.4
                } else {
                    1. + 0.35 * own(1)
                };
                plain.stretch = if light {
                    0.84
                } else if last {
                    // People slow down as they come to the end.
                    1.07 + 0.05 * own(2)
                } else {
                    0.98 + 0.11 * own(2)
                } * if plain.lifts { 1.10 } else { 1. };
                plain.step = 0.045 * own(3) * if last { 0.4 } else { 1. };
                return plain;
            }
            said += 1;
            start = end;
        }
        plain
    }
}

pub(super) fn contour(chars: &[char], at: usize, c: char) -> Contour {
    let part = Part::of(chars, at);
    let position = part.since.min(52);
    let tail = &chars[at..];
    // Align the final pitch turn with the vowel nucleus. A digraph or
    // a long unvoiced coda should not swallow the question rise.
    let terminal = tail.iter().take(16).position(|&c| boundary(c));
    let nuclei = terminal
        .map(|n| tail[..n].iter().filter(|&&ch| vowel(ch)).count() as f32)
        .unwrap_or_default();
    let cadence = |progress: f32| {
        let Some(n) = terminal else { return 0. };
        let d = nuclei - if vowel(c) { progress } else { 0. };
        let turn = super::articulation::ease(1. - d / 1.65);
        let settle = super::articulation::ease(1. - d / 3.2);
        match tail[n] {
            '?' => -0.10 * settle + 0.36 * turn,
            ',' | ';' | ':' => 0.085 * turn,
            '!' => 0.16 * settle - 0.35 * turn,
            _ => -0.08 * settle - 0.11 * turn,
        }
    };
    let remaining = tail
        .iter()
        .take(24)
        .take_while(|c| c.is_alphabetic())
        .filter(|&&c| vowel(c))
        .count();
    let start = chars[..at]
        .iter()
        .rev()
        .take(24)
        .take_while(|ch| ch.is_alphabetic())
        .count();
    let end = tail
        .iter()
        .take(24)
        .take_while(|ch| ch.is_alphabetic())
        .count();
    let word = &chars[at - start..at + end];
    let weak = leans(word) && terminal != Some(end);
    let accent = if !vowel(c) {
        0.
    } else if weak {
        0.12
    } else if c == 'ə' {
        0.09
    } else if remaining == 2 {
        if terminal == Some(end) { 1. } else { 0.82 }
    } else if remaining == 1
        && word[..start]
            .iter()
            .rposition(|&ch| vowel(ch))
            .is_some_and(|i| word[i] == 'e' && e_sound(word, i) == 'ə')
    {
        0.91
    } else if remaining == 1 {
        0.49
    } else {
        0.25
    };
    let accent = accent * part.weight;
    // Up on the last syllable before the sentence goes on, as in
    // "waktu hujan turun / kami pulang".
    let lift = if part.lifts && remaining <= 1 {
        0.15
    } else {
        0.
    };
    let begins = if vowel(c) { 0.25 * lift } else { lift };
    // The voice sinks within a group and a little over the whole sentence.
    let phrase = 0.095 - position as f32 * 0.0036 - part.before.min(80) as f32 * 0.0011 + part.step;
    let slow = if lift > 0. && vowel(c) { 1.16 } else { 1. };
    Contour {
        accent,
        base: phrase + cadence(0.) + begins,
        end: phrase + cadence(1.) + lift,
        stretch: part.stretch * slow,
    }
}
