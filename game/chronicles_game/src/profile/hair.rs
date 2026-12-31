//! Hair of somebody's own. Nobody is handed a finished cut: a dozen measures
//! are drawn for each person, and the studio moves the same ones.
use super::*;

/// How many settings there were before these.
pub const OUTFIT_COUNT: usize = 52;
/// Below the middle the hair is their own design, and from there on it is
/// one of the [`CUTS`], as in every face that was saved before.
pub const MADE: usize = 52;
pub const PARTING: usize = 53;
pub const FRINGE: usize = 54;
pub const SWEEP: usize = 55;
pub const SIDES: usize = 56;
pub const BACK: usize = 57;
pub const LAYERS: usize = 58;
pub const WAVE: usize = 59;
pub const FLICK: usize = 60;
pub const STAND: usize = 61;
pub const CLUMP: usize = 62;
pub const LOOSE: usize = 63;
pub const TIE: usize = 64;
/// Ash and silver on one side, copper on the other.
pub const TONE: usize = 65;

/// What makes up a design, in the order of the settings.
pub const DESIGN: std::ops::Range<usize> = PARTING..TONE;
pub type Design = [u8; TONE - PARTING];

/// The number of a style that is none of the [`CUTS`].
pub const OWN: u8 = CUTS.len() as u8;

pub const MAKES: [&str; 2] = ["Own design", "Ready cut"];
pub const TIES: [&str; 8] = [
    "Loose",
    "Half up",
    "High tail",
    "Low tail",
    "Twin tails",
    "Bun",
    "Two braids",
    "One braid",
];

/// The style of somebody with these settings.
pub fn style(values: &Values) -> u8 {
    if choice(values[MADE], MAKES.len()) == 0 {
        OWN
    } else {
        cut(values[6]) as u8
    }
}

/// How the hair of the back hangs below the eyes, in millimetres.
pub fn hangs(back: u8) -> f32 {
    48. + 372. * (f32::from(back) / 100.).powf(1.15)
}

/// A design that comes near one of the cuts, to go on from.
pub fn like(cut: usize) -> Design {
    // Parting, fringe, sweep, sides, back, layers, wave, ends, standing,
    // width of the locks, loose hairs, tie.
    let [design @ .., tie] = [
        [76, 62, 70, 22, 12, 45, 8, 45, 20, 45, 35, 0],
        [37, 60, 30, 34, 34, 10, 5, 20, 5, 60, 20, 0],
        [75, 60, 30, 42, 46, 20, 8, 40, 5, 55, 30, 0],
        [22, 8, 40, 70, 74, 60, 15, 45, 5, 50, 40, 0],
        [67, 58, 50, 22, 70, 20, 8, 45, 5, 50, 40, 5],
        [28, 58, 50, 32, 76, 20, 8, 45, 5, 50, 40, 2],
        [55, 10, 40, 78, 84, 40, 70, 50, 5, 50, 45, 0],
        [87, 50, 45, 16, 8, 50, 5, 45, 22, 45, 30, 0],
        [50, 55, 30, 28, 60, 20, 8, 45, 5, 50, 35, 4],
        [50, 45, 30, 12, 6, 80, 0, 85, 85, 70, 30, 0],
        [54, 6, 50, 38, 38, 20, 8, 25, 5, 55, 30, 0],
        [86, 60, 60, 84, 88, 8, 0, 40, 0, 60, 25, 0],
        [58, 8, 40, 50, 70, 20, 8, 45, 5, 50, 40, 6],
        [63, 10, 40, 40, 66, 20, 8, 45, 5, 50, 40, 3],
        [34, 10, 40, 86, 90, 45, 70, 50, 8, 50, 45, 0],
        [42, 50, 40, 14, 8, 70, 30, 60, 55, 50, 45, 0],
        [74, 8, 40, 50, 74, 20, 10, 45, 5, 50, 40, 7],
        // Buzz cut, undercut, mohawk, topknot.
        [50, 40, 20, 4, 0, 100, 0, 50, 0, 8, 0, 0],
        [82, 54, 78, 10, 8, 50, 8, 50, 26, 40, 25, 0],
        [50, 40, 0, 6, 34, 85, 4, 80, 100, 62, 30, 0],
        [50, 58, 30, 30, 62, 20, 6, 45, 5, 45, 35, 2],
        // Tight curls, a halo of them, a curly bob, slicked back.
        [50, 46, 40, 14, 12, 60, 25, 50, 20, 12, 30, 0],
        [50, 40, 30, 28, 26, 55, 30, 60, 45, 12, 45, 0],
        [40, 48, 30, 36, 38, 40, 60, 40, 15, 18, 45, 0],
        [50, 2, 10, 12, 24, 5, 0, 30, 0, 70, 8, 0],
        // Wolf cut, shorn with a tail, blunt bob, long curls.
        [46, 62, 25, 30, 56, 95, 25, 80, 30, 35, 60, 0],
        [70, 58, 60, 34, 74, 20, 8, 45, 5, 45, 30, 2],
        [50, 72, 6, 36, 36, 0, 0, 14, 0, 70, 5, 0],
        [42, 10, 40, 70, 84, 45, 75, 50, 12, 18, 50, 0],
        // Side sweep, half up, warrior braids, shaggy mane.
        [92, 64, 100, 46, 52, 30, 18, 40, 5, 58, 25, 0],
        [50, 10, 40, 66, 78, 30, 20, 48, 6, 48, 40, 1],
        [50, 8, 20, 48, 80, 20, 8, 45, 12, 60, 45, 6],
        [58, 44, 45, 60, 70, 90, 45, 66, 38, 40, 90, 0],
    ][cut.min(CUTS.len() - 1)];
    let mut all = [0u8; TONE - PARTING];
    all[..design.len()].copy_from_slice(&design);
    all[design.len()] = slot(tie.into(), TIES.len());
    all
}

/// How high a cut is shorn at the sides, how tight it curls and how far the
/// front goes back.
pub fn trimmed(cut: usize) -> [u8; 3] {
    match cut.wrapping_sub(DESIGNED) {
        0 => [100, 0, 0],
        1 => [62, 0, 0],
        2 => [84, 0, 0],
        3 => [58, 0, 100],
        4 => [0, 62, 0],
        5 => [0, 100, 0],
        6 => [0, 55, 0],
        7 => [0, 0, 100],
        9 => [56, 0, 0],
        11 => [0, 48, 0],
        14 => [44, 0, 0],
        _ => [0; 3],
    }
}

/// The hair somebody comes with. `r` gives the same number from 0 to 1 for
/// the same key. Its measures go together: a tail needs length, and only
/// short hair stands up.
pub fn born(r: impl Fn(u64) -> f32, broad: bool) -> Design {
    // Most men wear it short and most women long, and some of both do not.
    let long = if broad {
        r(1).powf(2.1)
    } else {
        0.14 + 0.86 * r(1).powf(0.85)
    };
    let near = |k: u64| r(k) + r(k + 1) - 1.;
    let share = |x: f32| (100. * x).round().clamp(0., 100.) as u8;
    let sides = if r(2) < 0.16 {
        // Longer before the ears than behind.
        long + 0.12 + 0.25 * r(3)
    } else {
        long * (0.45 + 0.55 * r(3))
    };
    let tied = long > 0.36 && r(4) < if broad { 0.34 } else { 0.42 };
    let tie = if !tied {
        0
    } else {
        let ways: &[usize] = if broad {
            &[1, 1, 2, 3, 3, 5, 7]
        } else {
            &[1, 1, 2, 2, 3, 4, 5, 6, 7]
        };
        ways[((r(5) * ways.len() as f32) as usize).min(ways.len() - 1)]
    };
    let open = r(6) < if tied { 0.60 } else { 0.46 };
    let fringe = if open {
        0.18 * r(7)
    } else {
        0.36 + 0.60 * r(7)
    };
    // It lies as heavy as it is. Only here and there some of it stands up.
    let stand = 0.30 * r(14) * (1. - 2.2 * long).max(0.12 * r(15));
    [
        share(0.5 + 0.46 * near(8)),
        share(fringe),
        share(0.10 + 0.88 * r(10)),
        share(sides),
        share(long),
        share(0.06 + 0.50 * r(11)),
        // Few heads of hair hang quite straight.
        share(0.14 + 0.70 * r(12).powf(1.5)),
        share(0.38 + 0.24 * near(16)),
        share(stand),
        share(0.42 + 0.46 * r(18)),
        share(0.06 + 0.34 * r(19)),
        slot(tie, TIES.len()),
    ]
}
