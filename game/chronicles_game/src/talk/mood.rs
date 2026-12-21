//! Faces for the mind's states. A listener's stance toward the player and
//! a felt emotion each become an expression of the procedural face, and
//! the letters being spoken become lip shapes. The numbers are proposals
//! the owner may tune; every one stays inside the face's -1..1 range.
use crate::figure::face::Expression;
use bevy::prelude::{Color, Vec2};
use chronicles_mind::dialogue::Stance;
use chronicles_mind::soul::Emotion;

#[allow(clippy::too_many_arguments)]
fn face(
    smile: f32,
    open: f32,
    brow: f32,
    inner: f32,
    lids: f32,
    squint: f32,
    skew: f32,
    gaze: (f32, f32),
) -> Expression {
    Expression {
        smile,
        open,
        round: 0.,
        brow,
        inner,
        lids,
        squint,
        skew,
        gaze: Vec2::new(gaze.0, gaze.1),
    }
}

/// The face of someone taking a line this way.
pub(super) fn stance(s: Stance) -> Expression {
    use Stance::*;
    match s {
        Warm => face(0.55, 0.05, 0.12, 0.1, 0.05, 0.3, 0., (0., 0.)),
        Polite => face(0.22, 0., 0.05, 0., 0., 0.1, 0., (0., 0.)),
        Cold => face(-0.12, 0., -0.12, -0.1, -0.22, 0.1, 0., (0.15, 0.)),
        Pleased => face(0.85, 0.08, 0.22, 0.15, 0., 0.45, 0., (0., 0.)),
        Engaged => face(0.18, 0.06, 0.36, 0.1, 0.18, 0., 0., (0., 0.05)),
        Moved => face(0.35, 0.04, 0.12, 0.62, -0.18, 0.25, 0., (0., -0.2)),
        Intrigued => face(0.12, 0.16, 0.42, 0.05, 0.25, 0., 0.35, (0., 0.1)),
        Agreeable => face(0.42, 0., 0.12, 0.05, 0., 0.2, 0., (0., 0.)),
        Obeying => face(-0.05, 0., -0.05, 0.2, -0.15, 0., 0., (0., -0.55)),
        Flustered => face(0.42, 0.06, 0.18, 0.35, -0.1, 0.2, 0.1, (0.65, -0.3)),
        Softening => face(0.22, 0., 0.05, 0.32, -0.05, 0.1, 0., (0., -0.15)),
        Doubtful => face(-0.15, 0., 0.08, 0., -0.12, 0.1, 0.55, (0.2, 0.)),
        Suspicious => face(-0.1, 0., -0.3, -0.25, -0.38, 0.35, 0.25, (0.25, 0.)),
        Unconvinced => face(-0.22, 0., -0.1, 0., -0.15, 0.15, 0.3, (0., 0.)),
        Uncomfortable => face(-0.15, 0., 0.05, 0.38, -0.05, 0., 0., (-0.6, -0.15)),
        Confused => face(-0.08, 0.12, 0.25, 0.45, 0.1, 0., 0.6, (0., 0.1)),
        Inquiring => face(-0.02, 0.05, 0.3, -0.1, 0.1, 0.1, 0.2, (0., 0.)),
        Irritated => face(-0.35, 0., -0.38, -0.5, -0.15, 0.2, 0., (0., 0.)),
        Offended => face(-0.45, 0., -0.28, -0.42, 0.05, 0., 0.15, (0., 0.)),
        Defiant => face(-0.22, 0., -0.5, -0.6, -0.1, 0.15, 0., (0., 0.1)),
        Refusing => face(-0.25, 0., -0.1, 0.1, -0.05, 0., 0., (-0.4, 0.)),
        Confronting => face(-0.42, 0.06, -0.55, -0.72, 0.12, 0., 0., (0., 0.)),
        Angry => face(-0.62, 0.16, -0.72, -0.92, 0.18, 0.1, 0., (0., 0.)),
        Afraid => face(-0.32, 0.34, 0.6, 0.88, 0.65, 0., 0., (0.2, 0.)),
        Leaving => face(-0.08, 0., 0., 0.05, -0.1, 0., 0., (-0.5, -0.1)),
    }
}

/// The face of a feeling held at full strength.
pub(crate) fn feeling(e: Emotion) -> Expression {
    use Emotion::*;
    match e {
        Joy => face(0.6, 0.06, 0.15, 0.1, 0., 0.35, 0., (0., 0.)),
        Sadness => face(-0.42, 0., -0.05, 0.7, -0.3, 0., 0., (0., -0.45)),
        Anger => face(-0.55, 0.05, -0.62, -0.85, 0.1, 0.1, 0., (0., 0.)),
        Fear => face(-0.3, 0.25, 0.55, 0.85, 0.6, 0., 0., (0.3, 0.)),
        Shame => face(-0.2, 0., -0.05, 0.4, -0.3, 0., 0., (-0.3, -0.7)),
        Guilt => face(-0.25, 0., 0., 0.5, -0.25, 0., 0., (0.2, -0.6)),
        Love => face(0.45, 0.05, 0.12, 0.2, -0.15, 0.25, 0., (0., 0.)),
        Disgust => face(-0.4, 0.04, -0.3, -0.2, -0.3, 0.45, 0.45, (0., 0.)),
        Grief => face(-0.6, 0.06, -0.1, 0.92, -0.42, 0., 0., (0., -0.6)),
        Pride => face(0.3, 0., 0.1, -0.1, -0.15, 0.1, 0.2, (0., 0.15)),
        Jealousy => face(-0.25, 0., -0.32, -0.3, -0.3, 0.2, 0.2, (0.45, 0.)),
        Gratitude => face(0.5, 0.04, 0.15, 0.35, -0.05, 0.3, 0., (0., 0.)),
    }
}

/// The face of someone thinking a line over, `t` seconds in. Eyes drift up
/// and aside, back now and then; a slow mind knits its brows and presses its
/// lips, a quick one lifts its brows as it gets there.
pub(super) fn pondering(quick: f32, t: f32) -> Expression {
    let slow = (1. - quick).clamp(0., 1.);
    let drift = (t * 0.9).sin();
    let glance = 0.5 + 0.5 * (t * 0.37 + 1.3).sin();
    face(
        -0.06 - 0.1 * slow,
        0.,
        0.24 * quick - 0.22 * slow,
        0.18 - 0.42 * slow,
        -0.12 * slow,
        0.25 * slow,
        0.25 * drift,
        (0.45 * drift * glance, 0.3 + 0.2 * glance),
    )
}

/// Scale an expression toward rest, for a feeling held weakly.
pub(super) fn faint(e: Expression, amount: f32) -> Expression {
    Expression::default().lerp(e, amount.clamp(0., 1.))
}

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
    }
}

pub(super) const STANCES: [Stance; 25] = {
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
    ]
};

/// The colour the edges of the frozen scene take on with a stance:
/// amber for warmth, crimson for anger, violet for fear, deep blue else.
pub(super) fn tint(s: Option<Stance>) -> Color {
    use Stance::*;
    match s {
        Some(Warm | Pleased | Moved | Agreeable | Flustered | Softening | Engaged) => {
            Color::srgb(0.36, 0.2, 0.07)
        }
        Some(Irritated | Offended | Defiant | Confronting | Angry) => Color::srgb(0.36, 0.03, 0.04),
        Some(Afraid) => Color::srgb(0.15, 0.05, 0.24),
        Some(Cold | Suspicious | Uncomfortable | Refusing) => Color::srgb(0.04, 0.08, 0.12),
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

    fn within(e: Expression) -> bool {
        [e.smile, e.brow, e.inner, e.lids, e.skew, e.gaze.x, e.gaze.y]
            .iter()
            .all(|v| (-1.0..=1.0).contains(v))
            && (0.0..=1.0).contains(&e.open)
            && (0.0..=1.0).contains(&e.squint)
    }

    #[test]
    fn every_stance_and_feeling_is_a_distinct_face_within_range() {
        let mut faces: Vec<Expression> = STANCES.iter().map(|s| stance(*s)).collect();
        faces.extend(Emotion::ALL.iter().map(|e| feeling(*e)));
        assert!(faces.iter().all(|e| within(*e)));
        for (i, a) in faces.iter().enumerate() {
            for b in &faces[i + 1..] {
                assert_ne!(a, b);
            }
        }
        // Anger draws the inner brows down, fear and grief lift them.
        assert!(stance(Stance::Angry).inner < -0.5);
        assert!(stance(Stance::Afraid).inner > 0.5 && stance(Stance::Afraid).lids > 0.3);
        assert!(stance(Stance::Pleased).smile > 0.5 && stance(Stance::Pleased).squint > 0.3);
        assert_eq!(faint(stance(Stance::Angry), 0.), Expression::default());
    }

    #[test]
    fn a_thinking_face_looks_up_and_a_slow_one_frowns_harder() {
        for k in 0..=40 {
            let t = k as f32 * 0.37;
            for quick in [0., 0.5, 1.] {
                let e = pondering(quick, t);
                assert!(within(e), "{quick} at {t}: {e:?}");
                assert!(e.gaze.y > 0.25, "eyes go up while thinking");
            }
            assert!(pondering(0.1, t).inner < pondering(0.9, t).inner);
            assert!(pondering(0.1, t).brow < pondering(0.9, t).brow);
        }
    }

    #[test]
    fn letters_shape_the_lips() {
        assert!(viseme('A') > viseme('i'));
        assert_eq!(viseme('m'), 0.);
        assert!(viseme(' ') < viseme('t'));
        let spoken: Vec<f32> = "Selamat pagi".chars().map(viseme).collect();
        assert!(spoken.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}
