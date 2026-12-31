//! A long cloak: down to the waist it goes with the body, and from there it
//! hangs from the net of the skirt and swings with it, over trousers as well.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Wool,
    Fur,
    Royal,
}

/// Where it ends.
const HEM: f32 = 0.125;
/// How finely what hangs is sewn, and how far round the back it goes.
const FINE: [usize; 2] = [48, 21];
const ROUND: [f32; 2] = [0.285, 0.43];

fn kind(p: Profile) -> Option<Kind> {
    match p.piece(profile::CLOAK) {
        Some(0) => None,
        Some(1) => Some(Kind::Wool),
        Some(2) => Some(Kind::Fur),
        Some(_) => Some(Kind::Royal),
        None => (p.noble > 1).then_some(Kind::Royal),
    }
}

pub(super) fn worn(p: Profile) -> bool {
    kind(p).is_some()
}

impl Kind {
    fn cloth(self, p: Profile, d: &Dyes) -> (Vec3, f32) {
        match self {
            Self::Wool => (d.dark, Fabric::Wool.woven(Motif::Edged, 0.024)),
            Self::Fur => (
                d.leather * 0.55 + tone(0x4a3526) * 0.5,
                Fabric::Wool.code(Fabric::Wool, 0.),
            ),
            Self::Royal => {
                let dye = tone([0x5b2167, 0x8c1a28, 0x1f3a80][p.dye_lot() % 3]);
                (dye, Fabric::Brocade.woven(Motif::Gold, 0.048))
            }
        }
    }

    /// Light and dark in it.
    fn shade(self, at: Vec3) -> f32 {
        if self == Self::Fur {
            0.92 + 0.20 * wave(at * 2.6, 3.) + 0.10 * (at.x * 150. + 3. * wave(at, 1.)).sin()
        } else {
            1.
        }
    }
}

/// Over the shoulders and the back, down to the belt.
pub(super) fn sew(s: &Skin, m: &mut Paint, p: Profile, d: &Dyes) {
    let Some(kind) = kind(p) else { return };
    let (dye, code) = kind.cloth(p, d);
    let low = tie(p) + 0.004;
    let fold = |a: &At| {
        let round = a.p.x.atan2(-a.p.z - 0.02);
        (round * 9. + 0.8 * wave(a.p, 2.)).sin()
    };
    s.sew(
        m,
        &Cut {
            on: &|a| {
                // Over the shoulders it comes round to the front.
                let ahead = 0.105 * ramp((a.y - 1.325) / 0.075) - 0.004 - a.p.z;
                neckline(a, 0.064, 1.418, 1.444)
                    .min(ahead)
                    .min(armhole(a, 0.60))
                    .min(a.y - low)
            },
            ease: &|a| {
                let free = ramp((1.40 - a.y) / 0.28);
                0.0195 + 0.0165 * free + 0.0055 * free.sqrt() * fold(a)
            },
            taut: 18,
            dye: &|a| dye * kind.shade(a.p) * (0.94 + 0.09 * fold(a)),
            code,
            thick: 0.010,
        },
    );
    // It is held by a cord between two clasps.
    let gold = tone(0xe6c27a);
    let ends = [-1., 1.].map(|side| ahead(s, 0.088 * side, 1.392) + Vec3::Z * 0.026);
    let first = m.xyz.len();
    let shine = Fabric::Satin.code(Fabric::Satin, 0.);
    for at in ends {
        disc(m, shine, at, 0.0135, |r| {
            if r < 0.45 { tone(0x8e1c2c) } else { gold }
        });
    }
    let mid = ahead(s, 0., 1.375) + Vec3::Z * 0.021;
    hat::stem(
        m,
        shine,
        &[ends[0], mid, ends[1]],
        18,
        |_| 0.0026,
        |t| gold * (0.8 + 0.2 * (t * 120.).sin()),
    );
    lie(s, m, first);
}

/// What hangs below the belt, `lies` being the net without its folds.
pub(super) fn hang(m: &mut Paint, p: Profile, d: &Dyes) {
    let Some(kind) = kind(p) else { return };
    let (dye, code) = kind.cloth(p, d);
    let lies = skirt_to(p, HEM);
    let long = tie(p) + 0.034 - HEM;
    sheet(m, FINE, code, |u, v| {
        let round = ROUND[0] + ROUND[1] * u;
        let at = lies(round, v);
        let out = at.with_y(0.).normalize_or(Vec3::NEG_Z);
        let down = 1. - v;
        let fold = (u * 40. + 1.1 * (u * 13.).sin()).sin();
        let off = 0.0205 + 0.020 * down.sqrt() + 0.013 * down.powf(0.6) * fold;
        let side = u.min(1. - u) * (0.45 + 0.35 * down);
        (
            at + out * off,
            dye * kind.shade(at) * (0.92 + 0.13 * fold * down.powf(0.4)),
            (v * long).min(side),
        )
    });
}

/// How far down whatever hangs from the belt goes at all.
pub(super) fn reach(p: Profile) -> f32 {
    let hem = if falls(p) { Fall::of(p).hem } else { 1. };
    if worn(p) { hem.min(HEM) } else { hem }
}

/// Where each point that hangs is on the net, round it and down, in the order
/// they are drawn in.
pub(in super::super) fn hung(p: Profile) -> Vec<[f32; 2]> {
    let top = tie(p) + 0.034;
    let net = top - reach(p);
    let mut all = Vec::with_capacity((PLEATS[0] + 1) * (PLEATS[1] + 1));
    let mut lay = |[nx, ny]: [usize; 2], hem: f32, [from, wide]: [f32; 2]| {
        for j in 0..=ny {
            let down = (top - hem) * (1. - j as f32 / ny as f32) / net;
            all.extend((0..=nx).map(|i| [from + wide * i as f32 / nx as f32, down]));
        }
    };
    if falls(p) {
        lay(PLEATS, Fall::of(p).hem, [0., 1.]);
    }
    if worn(p) {
        lay(FINE, HEM, ROUND);
    }
    all
}
