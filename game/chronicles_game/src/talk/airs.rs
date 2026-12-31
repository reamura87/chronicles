//! What somebody goes about with when nothing in particular moves them.
//!
//! No face is ever empty. Whoever is on their way to work thinks of the work,
//! whoever mourns looks it, and a cheerful person smiles at nothing. What it
//! is follows from what they are doing, what they lack, the weather and who
//! they are; it holds for a while and then gives way to something else that
//! suits the same day. Nothing here changes the world.
use super::style::{Persona, unit};
use super::*;
use chronicles_mind::person::{Activity, Person};
use chronicles_mind::soul::Need;

/// What there is to know of somebody's day.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hours {
    pub doing: Activity,
    /// Rest and food they have had, 0 to 1, and the strain they are under.
    pub rest: f32,
    pub fed: f32,
    pub stress: f32,
    /// How outgoing, tender, gentle, diligent and curious they are.
    pub traits: [f32; 5],
    /// Rain or snow on them, 0 to 1, and the hour of the day.
    pub wet: f32,
    pub hour: f32,
}

impl Hours {
    pub fn of(p: &Person, wet: f32, hour: f32) -> Self {
        let t = &p.traits;
        Self {
            doing: p.doing,
            rest: p.needs.get(Need::Rest),
            fed: p.needs.get(Need::Hunger),
            stress: p.affect.stress,
            traits: [
                t.extraversion,
                t.emotionality,
                t.agreeableness,
                t.conscientiousness,
                t.openness,
            ],
            wet,
            hour,
        }
    }
}

/// How long one of these lasts, in seconds.
pub(super) fn lasts(who: Persona) -> f32 {
    9. + 9. * unit(who.seed, 1201, 0)
}

/// What goes with a thing they do, and how much each of it counts.
#[rustfmt::skip]
fn suits(doing: Activity) -> &'static [(Cue, f32)] {
    use Activity::*;
    match doing {
        Sleep | Ail => &[(Cue::Tired, 1.)],
        Eat => &[(Cue::Relieved, 0.5), (Cue::Smile, 0.5), (Cue::Think, 0.2)],
        Work => &[(Cue::Determined, 0.6), (Cue::Think, 0.5), (Cue::Tired, 0.25)],
        Worship => &[(Cue::Grateful, 0.7), (Cue::Think, 0.4)],
        Socialize => &[(Cue::Smile, 0.8), (Cue::Curious, 0.6), (Cue::Smirk, 0.2)],
        Court => &[(Cue::Love, 0.8), (Cue::Shy, 0.4), (Cue::Smile, 0.5)],
        Family => &[(Cue::Smile, 0.6), (Cue::Love, 0.5), (Cue::Worried, 0.2)],
        Leisure => &[(Cue::Smile, 0.4), (Cue::Curious, 0.5), (Cue::Think, 0.4), (Cue::Relieved, 0.3)],
        Shop => &[(Cue::Curious, 0.6), (Cue::Think, 0.6), (Cue::Doubt, 0.4)],
        Brood => &[(Cue::Think, 0.7), (Cue::Sad, 0.6), (Cue::Worried, 0.4)],
        Mourn => &[(Cue::Sad, 1.), (Cue::Cry, 0.12)],
        Petition => &[(Cue::Worried, 0.5), (Cue::Determined, 0.6), (Cue::Think, 0.3)],
        Scheme => &[(Cue::Smirk, 0.6), (Cue::Think, 0.7), (Cue::Doubt, 0.3)],
        Beg => &[(Cue::Pleading, 0.7), (Cue::Sad, 0.5), (Cue::Tired, 0.3)],
        Steal => &[(Cue::Worried, 0.7), (Cue::Curious, 0.3), (Cue::Determined, 0.3)],
        Study => &[(Cue::Think, 1.), (Cue::Curious, 0.5), (Cue::Confused, 0.25)],
        Play => &[(Cue::Smile, 1.), (Cue::Laugh, 0.35), (Cue::Curious, 0.4)],
        Shelter => &[(Cue::Worried, 0.8), (Cue::Tired, 0.4)],
        Prepare | Repair => &[(Cue::Determined, 0.8), (Cue::Worried, 0.4), (Cue::Think, 0.3)],
        Flee => &[(Cue::Afraid, 1.)],
        Rescue => &[(Cue::Determined, 0.8), (Cue::Worried, 0.7)],
        FetchWater => &[(Cue::Tired, 0.7), (Cue::Determined, 0.5)],
        Watch => &[(Cue::Curious, 0.7), (Cue::Worried, 0.6)],
        Nurse => &[(Cue::Worried, 0.6), (Cue::Love, 0.4), (Cue::Tired, 0.3)],
    }
}

/// What shows on them in the `turn`-th such while, and how much of it.
pub(super) fn wears(who: Persona, h: &Hours, turn: u64) -> (Cue, f32) {
    let [outgoing, tender, gentle, diligent, curious] = h.traits;
    let lacks = |have: f32, from: f32| ((from - have) / from).clamp(0., 1.);
    let late = ((h.hour - 20.) / 3.).max((5. - h.hour) / 3.).clamp(0., 1.);
    let own = [
        (Cue::Smile, 0.45 * outgoing * gentle),
        (Cue::Curious, 0.30 * curious),
        (Cue::Determined, 0.22 * diligent),
        (
            Cue::Worried,
            0.22 * tender + 0.9 * lacks(1. - h.stress, 0.6),
        ),
        (
            Cue::Annoyed,
            0.35 * (0.55 - gentle).max(0.) + 0.35 * h.wet + 0.5 * lacks(h.fed, 0.35),
        ),
        (
            Cue::Tired,
            1.2 * lacks(h.rest, 0.45) + 0.5 * late + 0.2 * h.wet,
        ),
    ];
    let all = || suits(h.doing).iter().copied().chain(own);
    let mut left = unit(who.seed, 1202, turn) * all().map(|w| w.1).sum::<f32>();
    let cue = all().find_map(|(cue, k)| {
        left -= k;
        (left <= 0. && k > 0.).then_some(cue)
    });
    // Some wear their heart on their sleeve.
    let open = 0.62 + 0.16 * outgoing + 0.12 * tender;
    let cue = cue.unwrap_or(Cue::Think);
    (cue, open + 0.18 * unit(who.seed, 1203, turn))
}

/// What a load does to a face that has borne it for `age` seconds: they set
/// their teeth, and it wears them out. `winded` is how far they are out of
/// breath; it shows when they no longer run. In steps, so that a face is
/// not made anew all the time.
pub(super) fn strain(bears: Option<f32>, winded: f32, runs: bool) -> Option<(Cue, f32)> {
    let worn = (4. * winded).floor() / 4.;
    match bears {
        Some(age) if age < 5. => Some((Cue::Determined, 1.)),
        Some(age) => Some((Cue::Tired, 0.85 + 0.1 * (age / 6.).floor().min(3.))),
        None if runs => Some((Cue::Determined, 0.7)),
        None if worn >= 0.5 => Some((Cue::Tired, 0.6 + 0.4 * worn)),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Activity; 26] = {
        use Activity::*;
        [
            Sleep, Eat, Work, Worship, Socialize, Court, Family, Leisure, Shop, Brood, Mourn,
            Petition, Scheme, Beg, Steal, Study, Play, Shelter, Prepare, Flee, Rescue, Repair,
            FetchWater, Watch, Ail, Nurse,
        ]
    };

    fn who(seed: u64) -> Persona {
        Persona {
            seed,
            quick: 0.5,
            seeds: default(),
        }
    }

    fn hours(doing: Activity) -> Hours {
        Hours {
            doing,
            rest: 0.9,
            fed: 0.9,
            stress: 0.1,
            traits: [0.5; 5],
            wet: 0.,
            hour: 12.,
        }
    }

    #[test]
    fn nobody_goes_about_with_an_empty_face() {
        for doing in ALL {
            for seed in 0..40 {
                let (cue, much) = wears(who(seed), &hours(doing), seed * 3);
                assert!(cue != Cue::Calm, "{doing:?}");
                let face = style::face(who(seed), cue, much * 0.7, 0, (None, None), false);
                let plain = Expression::default();
                assert!(face != plain, "{doing:?} {cue:?} shows nothing");
                assert!((0.6..1.).contains(&much));
            }
        }
    }

    #[test]
    fn what_they_do_and_lack_is_seen() {
        let share = |h: Hours, cues: &[Cue]| {
            let n = (0..600).filter(|&t| cues.contains(&wears(who(t % 7), &h, t).0));
            n.count() as f32 / 600.
        };
        assert!(share(hours(Activity::Study), &[Cue::Think]) > 0.35);
        assert!(share(hours(Activity::Mourn), &[Cue::Sad, Cue::Cry]) > 0.55);
        assert!(share(hours(Activity::Play), &[Cue::Smile, Cue::Laugh]) > 0.5);
        let rested = hours(Activity::Work);
        let spent = Hours {
            rest: 0.05,
            ..rested
        };
        assert!(share(spent, &[Cue::Tired]) > 1.8 * share(rested, &[Cue::Tired]));
    }

    #[test]
    fn a_load_wears_them_out() {
        assert_eq!(strain(None, 0.2, false), None);
        assert_eq!(strain(Some(1.), 0., false).unwrap().0, Cue::Determined);
        let (early, late) = (
            strain(Some(7.), 0.3, false).unwrap(),
            strain(Some(30.), 0.3, false).unwrap(),
        );
        assert!(early.0 == Cue::Tired && late.1 > early.1);
        // Having run shows once they no longer do.
        assert_eq!(strain(None, 0.9, false).unwrap().0, Cue::Tired);
        assert_eq!(strain(None, 0.9, true).unwrap().0, Cue::Determined);
    }
}
