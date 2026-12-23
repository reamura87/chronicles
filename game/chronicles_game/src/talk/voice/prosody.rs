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
}

impl Delivery {
    pub fn new((cue, strength): (Cue, f32)) -> Self {
        use Cue::*;
        // Pitch, register range, pressure, aspiration, duration, pause,
        // glottal tension, tremor. Blend from neutral for subtle moods.
        let (pitch, range, effort, air, tempo, pause, tension, tremor) = match cue {
            Smile | Smirk | Love | Grateful | Proud => {
                (0.08, 0.18, 0.06, 0.13, -0.04, -0.05, 0.08, 0.)
            }
            Laugh | Surprised => (0.17, 0.38, 0.14, 0.45, -0.10, 0.07, 0.15, 0.31),
            Worried | Afraid | Pleading | Cry => {
                (0.11, 0.23, -0.03, 0.75, -0.065, 0.20, 0.10, 0.78)
            }
            Angry | Annoyed | Disgust | Determined | Jealous => {
                (0.06, 0.24, 0.26, -0.22, -0.12, -0.28, 0.85, 0.14)
            }
            Tired | Sad | Ashamed | Shy => (-0.14, -0.29, -0.20, 0.81, 0.21, 0.38, -0.41, 0.21),
            Curious | Doubt | Confused => (0.04, 0.27, 0.01, 0.05, 0.02, 0.12, 0., 0.),
            Cold | Think => (-0.08, -0.43, -0.10, 0.08, 0.08, 0.23, -0.12, 0.),
            Relieved => (-0.035, 0.10, -0.07, 0.70, 0.10, 0.30, -0.28, 0.),
            // Through the teeth, with little breath behind it.
            Pain => (0.06, -0.08, -0.06, 0.62, 0.10, 0.34, 0.32, 0.47),
            _ => (0., 0., 0., 0., 0., 0., 0., 0.),
        };
        let s = strength.clamp(0., 1.);
        Self {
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
}

pub(super) fn contour(chars: &[char], at: usize, c: char) -> Contour {
    let boundary = |c: char| matches!(c, '.' | ',' | '?' | '!' | ':' | ';');
    let position = chars[..at]
        .iter()
        .rev()
        .take(52)
        .take_while(|&&c| !boundary(c))
        .count();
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
    let weak = is_word(
        word,
        &["di", "ke", "dan", "yang", "dari", "pun", "untuk", "dengan"],
    ) && terminal != Some(end);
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
    let phrase = 0.065 - position as f32 * 0.0026;
    Contour {
        accent,
        base: phrase + cadence(0.),
        end: phrase + cadence(1.),
    }
}
