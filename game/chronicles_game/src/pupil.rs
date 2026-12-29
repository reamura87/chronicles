//! What goes on in the iris: the pupil widens in the dark and narrows in the
//! light, and does so for what somebody feels.
//!
//! The eye's own shader (`portrait`) draws all of it: the iris lies behind
//! the cornea, which bends the look at it, and its fibres are drawn out or
//! pushed together by the pupil. It is told no more than how wide that is and
//! whose iris it is. Only those who are near have a material of their own for
//! it; all others share one, as they always did.
use super::*;
use chronicles_motion::math::{signed, unit, wander};
use portrait::Portrait;

/// Metres from the lower to the upper edge of the picture, where somebody
/// is: if there are more, an iris is no more than a few pixels wide. Those who
/// were near keep their own until there are more still.
const SEEN: f32 = 1.9;
const GONE: f32 = 2.5;
/// Of the radius of the iris.
pub(super) const NARROW: f32 = 0.22;
pub(super) const WIDE: f32 = 0.66;

/// The eyes of one person.
#[derive(Clone, Debug, Default)]
pub(super) struct Sight {
    /// How wide the pupils are; zero before they were first seen.
    size: f32,
    clock: f64,
    /// How far the eyes of the dead have clouded; `blood` tells.
    pub(super) dim: f32,
    own: Option<Handle<Portrait>>,
    shown: [f32; 2],
    tint: Vec4,
}

/// How wide the pupils mean to be in this light, 0 to 1, with that look and
/// so much agitation.
fn meant(seed: u64, light: f32, old: f32, e: &face::Expression, shaken: f32) -> f32 {
    // Half the light is far more than half as bright to an eye.
    let light = light.clamp(0., 1.).powf(0.45);
    let calm = 0.55 - 0.24 * light + 0.030 * signed(seed, 0x9091);
    // Old pupils no longer open as they did.
    let calm = calm - 0.10 * old * (1. - light) - 0.02 * old;
    // Fear, surprise, tenderness and pain open them. Anger and disgust fix on
    // what is before them and close them a little.
    let opens = 0.085 * e.lids.max(0.) + 0.075 * e.blush + 0.105 * shaken.clamp(0., 1.);
    let closes = 0.045 * (-e.brow).max(0.) + 0.040 * e.sneer + 0.020 * e.squint;
    (calm + opens - closes).clamp(NARROW, WIDE)
}

impl Sight {
    fn step(&mut self, seed: u64, goal: f32, dt: f32) {
        self.clock += f64::from(dt);
        if self.size == 0. {
            self.size = goal;
        }
        // They are never quite still.
        let goal = goal + 0.011 * wander(seed, 0x9092, self.clock, 0.9);
        // They close within half a second and take their time to open.
        let rate = if goal < self.size { 5.5 } else { 1.9 };
        self.size += (goal - self.size) * (1. - (-rate * dt).exp());
    }

    /// What the shader is told, in steps nobody sees.
    fn told(&self) -> [f32; 2] {
        let wide = self.size + (0.62 - self.size) * self.dim;
        [(wide * 160.).round() / 160., self.dim]
    }
}

/// Which iris somebody has. Never zero, which means nobody's.
pub(super) fn whose(seed: u64) -> f32 {
    1. + (unit(seed, 0x9090) * 900.).floor()
}

/// How many metres high the picture is at `place`.
fn view_height(eye: &Transform, lens: &Projection, place: Vec3) -> f32 {
    match lens {
        Projection::Perspective(p) => 2. * (0.5 * p.fov).tan() * eye.translation.distance(place),
        // The village from above.
        _ => f32::INFINITY,
    }
}

/// How bright it is where they are.
fn brightness(
    day: &daylight::Day,
    preview: &daylight::SunPreview,
    weather: Option<&weather::Weather>,
    portrait: bool,
) -> f32 {
    if let Some(hour) = preview.hour() {
        return daylight::Day::sample(u64::from(hour), 24, 0.).light;
    }
    if portrait {
        return 0.55;
    }
    let (cloud, flash) = weather.map_or((0., 0.), |w| (w.cloud(), w.flash));
    (day.light * (1. - 0.55 * cloud) + flash).min(1.)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn pupils(
    cast: Option<Res<Cast>>,
    (day, preview, view): (
        Option<Res<daylight::Day>>,
        Option<Res<daylight::SunPreview>>,
        Option<Res<viewpoint::View>>,
    ),
    weather: Option<Res<weather::Weather>>,
    cameras: Query<(&Transform, &Projection), (water_view::mirror::MainCamera, Without<Pose>)>,
    mut roots: Query<(&mut Pose, &Children)>,
    mut pieces: Query<(&Part, &mut MeshMaterial3d<Portrait>)>,
    mut skins: ResMut<Assets<Portrait>>,
) {
    let Some(cast) = cast else { return };
    let light = match (&day, &preview) {
        (Some(day), Some(preview)) => {
            let portrait = view.is_some_and(|v| v.portrait());
            brightness(day, preview, weather.as_deref(), portrait)
        }
        _ => 0.55,
    };
    let eye = cameras.iter().next();
    for (mut pose, children) in &mut roots {
        let far = eye.map_or(0., |(at, lens)| view_height(at, lens, pose.eyes()));
        let has = pose.sight.own.is_some();
        let dye = pose.profile.dyed(profile::Dye::Eyes).is_some();
        let near = dye || far < if has { GONE } else { SEEN } && pose.lod < 3;
        if !near && !has && pose.sight.dim == 0. {
            continue;
        }
        if near || pose.sight.dim > 0. {
            let seed = pose.profile.seed;
            let d = &pose.direction;
            let shaken = 0.75 * d.bearing.shiver + 0.35 * d.bearing.tense + 0.6 * pose.pang();
            let old = body::build(pose.profile).old;
            let goal = meant(seed, light, old, &pose.face, shaken);
            let dt = pose.passed().min(0.1);
            // Nothing moves in the eyes of the dead.
            if pose.sight.dim == 0. {
                pose.sight.step(seed, goal, dt);
            } else if pose.sight.size == 0. {
                pose.sight.size = goal;
            }
            let told = pose.sight.told();
            // The colour goes to the shader as light, with the last of it set.
            let tint = if dye {
                colour(pose.profile, profile::Dye::Eyes).extend(1.)
            } else {
                Vec4::ZERO
            };
            if !has {
                let Some(mut mine) = skins.get(&cast.eyes).cloned() else {
                    continue;
                };
                mine.extension.sight(told[0], whose(seed), told[1], tint);
                pose.sight.own = Some(skins.add(mine));
            } else if (told != pose.sight.shown || tint != pose.sight.tint)
                && let Some(mine) = pose.sight.own.as_ref().and_then(|h| skins.get_mut(h))
            {
                mine.extension.sight(told[0], whose(seed), told[1], tint);
            }
            pose.sight.shown = told;
            pose.sight.tint = tint;
        } else {
            pose.sight.own = None;
        }
        let wears = pose.sight.own.as_ref().unwrap_or(&cast.eyes);
        for c in children.iter() {
            if let Ok((Part::Eyes, mut m)) = pieces.get_mut(c)
                && m.0 != *wears
            {
                m.0 = wears.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calm() -> face::Expression {
        face::Expression::default()
    }

    #[test]
    fn pupils_open_in_the_dark_and_for_fear() {
        for seed in [0, 17, 471_938, 0xdead_beef] {
            let at = |light, e: &face::Expression, shaken| meant(seed, light, 0.2, e, shaken);
            let (noon, dusk, night) = (
                at(1., &calm(), 0.),
                at(0.3, &calm(), 0.),
                at(0., &calm(), 0.),
            );
            assert!(
                noon + 0.05 < dusk && dusk + 0.05 < night,
                "{noon} {dusk} {night}"
            );
            let wild = face::Expression { lids: 1., ..calm() };
            assert!(at(1., &wild, 1.) > noon + 0.12);
            let stern = face::Expression {
                brow: -1.,
                sneer: 0.5,
                ..calm()
            };
            assert!(at(0.5, &stern, 0.) < at(0.5, &calm(), 0.) - 0.04);
            for light in [0., 1.] {
                for e in [wild, stern] {
                    assert!((NARROW..=WIDE).contains(&at(light, &e, 1.)));
                }
            }
        }
    }

    #[test]
    fn they_close_faster_than_they_open_and_are_never_quite_still() {
        let run = |from: f32, to: f32| {
            let mut s = Sight {
                size: from,
                ..default()
            };
            let half = (from + to) * 0.5;
            let mut n = 0;
            while (s.size - half) * (from - to).signum() > 0. {
                s.step(3, to, 1. / 60.);
                n += 1;
                assert!(n < 600);
            }
            n
        };
        assert!(run(0.55, 0.30) * 2 < run(0.30, 0.55));
        let mut s = Sight::default();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..600 {
            let before = s.size;
            s.step(3, 0.4, 1. / 60.);
            assert!(before == 0. || (s.size - before).abs() < 0.004);
            assert!((s.size - 0.4).abs() < 0.02);
            seen.insert(s.told()[0].to_bits());
        }
        // Yet the material is not sent anew each frame.
        assert!((2..12).contains(&seen.len()), "{}", seen.len());
    }

    #[test]
    fn a_long_lens_brings_eyes_near_and_the_village_view_does_not() {
        let at = Transform::from_xyz(0., 0., 12.);
        let lens = |fov| Projection::Perspective(PerspectiveProjection { fov, ..default() });
        assert!(view_height(&at, &lens(0.8), Vec3::ZERO) > GONE);
        assert!(view_height(&at, &lens(0.05), Vec3::ZERO) < SEEN);
        let map = Projection::Orthographic(OrthographicProjection::default_3d());
        assert!(view_height(&Transform::from_xyz(0., 0., 1.), &map, Vec3::ZERO) > GONE);
    }

    #[test]
    fn the_dead_have_wide_pupils_whatever_the_light() {
        for size in [NARROW, 0.4, WIDE] {
            let s = Sight {
                size,
                dim: 1.,
                ..default()
            };
            assert!((s.told()[0] - 0.62).abs() < 0.01);
        }
    }

    #[test]
    fn everybody_has_an_iris_of_their_own() {
        let all: std::collections::BTreeSet<_> = (0..40).map(|s| whose(s) as u32).collect();
        assert!(all.len() > 36 && !all.contains(&0));
    }
}
