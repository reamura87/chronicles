//! Words and colours for the mind's states: the mood word beside the
//! speaker's name, the glow at the edges of the frozen scene, and the lip
//! shapes of the letters being spoken. The faces themselves are in
//! `style`.
use bevy::prelude::Color;
use chronicles_mind::dialogue::Stance;

/// The mood word shown beside the speaker's name.
pub(super) fn label(s: Stance) -> &'static str {
    use Stance::*;
    match s {
        Warm => "hangat",
        Polite => "sopan",
        Cold => "dingin",
        Pleased => "senang",
        Engaged => "tertarik",
        Moved => "terharu",
        Intrigued => "penasaran",
        Agreeable => "bersedia",
        Obeying => "patuh",
        Flustered => "tersipu",
        Softening => "melunak",
        Doubtful => "ragu",
        Suspicious => "curiga",
        Unconvinced => "belum yakin",
        Uncomfortable => "risih",
        Confused => "bingung",
        Inquiring => "bertanya-tanya",
        Irritated => "jengkel",
        Offended => "tersinggung",
        Defiant => "menantang",
        Refusing => "menolak",
        Confronting => "menuntut",
        Angry => "marah",
        Afraid => "takut",
        Leaving => "pamit",
        Hurt => "terluka hati",
        Shaken => "terguncang",
        Grieving => "berkabung",
        Caring => "iba",
    }
}

pub(super) const STANCES: [Stance; 29] = {
    use Stance::*;
    [
        Warm,
        Polite,
        Cold,
        Pleased,
        Engaged,
        Moved,
        Intrigued,
        Agreeable,
        Obeying,
        Flustered,
        Softening,
        Doubtful,
        Suspicious,
        Unconvinced,
        Uncomfortable,
        Confused,
        Inquiring,
        Irritated,
        Offended,
        Defiant,
        Refusing,
        Confronting,
        Angry,
        Afraid,
        Leaving,
        Hurt,
        Shaken,
        Grieving,
        Caring,
    ]
};

/// The colour the edges of the frozen scene take on with a stance:
/// amber for warmth, crimson for anger, violet for fear, deep blue else.
pub(super) fn tint(s: Option<Stance>) -> Color {
    use Stance::*;
    match s {
        Some(Warm | Pleased | Moved | Agreeable | Flustered | Softening | Engaged | Caring) => {
            Color::srgb(0.36, 0.2, 0.07)
        }
        Some(Irritated | Offended | Defiant | Confronting | Angry) => Color::srgb(0.36, 0.03, 0.04),
        Some(Afraid | Shaken) => Color::srgb(0.15, 0.05, 0.24),
        Some(Cold | Suspicious | Uncomfortable | Refusing | Hurt) => Color::srgb(0.04, 0.08, 0.12),
        _ => Color::srgb(0.03, 0.06, 0.1),
    }
}

/// How far a letter parts the lips: open vowels wide, closed vowels a
/// little, lips pressed shut for m, b and p, a breath between words.
pub(super) fn viseme(c: char) -> f32 {
    match c.to_ascii_lowercase() {
        'a' => 0.95,
        'o' => 0.78,
        'e' => 0.6,
        'u' => 0.42,
        'i' | 'y' => 0.38,
        'm' | 'b' | 'p' => 0.,
        'f' | 'v' | 'w' => 0.14,
        c if c.is_ascii_alphabetic() => 0.3,
        _ => 0.06,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_shape_the_lips() {
        assert!(viseme('A') > viseme('i'));
        assert_eq!(viseme('m'), 0.);
        assert!(viseme(' ') < viseme('t'));
        let spoken: Vec<f32> = "Selamat pagi".chars().map(viseme).collect();
        assert!(spoken.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}
