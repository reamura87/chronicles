//! Outdoor colours in sRGB. Convert exactly once at the material boundary.
use super::{Day, smooth};
use bevy::{prelude::*, render::view::ColorGrading};

pub(super) struct Palette {
    pub horizon: Vec3,
    pub zenith: Vec3,
    pub air: Vec3,
    pub sun: Vec3,
    pub fill: Vec3,
    pub rim: Vec3,
    pub warmth: f32,
}

impl Day {
    pub(super) fn palette(self, cloud: f32, flash: f32) -> Palette {
        // A low sun warms lit surfaces. The upper sky still contributes
        // blue light to shadowed foliage on both sides of the horizon.
        let y = self.sun.y;
        let warmth = smooth((y + 0.25) / 0.23) * smooth((0.55 - y) / 0.5) * (1. - 0.84 * cloud);
        let dusk = smooth(0.5 - self.sun.x);
        let day = self.light;
        let glow = Vec3::new(1., 0.625, 0.32).lerp(Vec3::new(1., 0.495, 0.216), dusk);
        let overcast = Vec3::new(0.60, 0.68, 0.78) * (0.35 + 0.65 * day);
        let horizon = Vec3::new(0.095, 0.145, 0.25)
            .lerp(Vec3::new(0.55, 0.78, 0.985), day)
            .lerp(glow, warmth)
            .lerp(overcast, cloud * 0.86)
            + Vec3::splat(flash * 0.24);
        let zenith = Vec3::new(0.022, 0.037, 0.11)
            .lerp(Vec3::new(0.205, 0.505, 0.84), day)
            .lerp(Vec3::new(0.225, 0.305, 0.52), warmth)
            .lerp(overcast * 0.80, cloud * 0.69);
        // Haze receives light from the whole sky. Keep the strongest
        // orange near the sun so distant trunks retain their colours.
        let air = horizon
            .lerp(
                Vec3::new(0.475, 0.675, 0.855),
                day * (1. - 0.83 * warmth) * (1. - cloud) * 0.53,
            )
            .lerp(zenith, 0.20 * warmth * (1. - day));
        Palette {
            horizon,
            zenith,
            air,
            sun: Vec3::new(1., 0.975, 0.925).lerp(
                Vec3::new(1., 0.62, 0.295).lerp(Vec3::new(1., 0.496, 0.195), dusk),
                warmth,
            ),
            fill: Vec3::new(0.49, 0.63, 1.)
                .lerp(Vec3::new(0.77, 0.895, 1.), day)
                .lerp(Vec3::new(0.805, 0.75, 0.88), warmth),
            rim: Vec3::new(0.46, 0.59, 0.95)
                .lerp(Vec3::new(0.68, 0.81, 1.), day)
                .lerp(Vec3::new(1., 0.71, 0.49), warmth),
            warmth,
        }
    }
}

// The dialogue camera owns global exposure, white balance and saturation.
// Use the existing HDR sections so those effects still compose with daylight.
pub(super) fn grade(grade: &mut ColorGrading, daylight: f32) {
    grade.shadows.saturation = 0.81 + 0.23 * daylight;
    grade.shadows.gamma = 1.01 + 0.021 * daylight;
    grade.midtones.saturation = 0.92 + 0.21 * daylight;
    grade.midtones.contrast = 1.045 - 0.026 * daylight;
    grade.midtones.gain = 1. + 0.075 * daylight;
    grade.highlights.saturation = 0.84 + 0.20 * daylight;
    grade.highlights.gain = 1.035 - 0.045 * daylight;
}

pub(super) fn extinction(
    visibility: f32,
    clarity: f32,
    detail: f32,
    light: f32,
    cloud: f32,
) -> f32 {
    let panorama = smooth((visibility - 160.) / 160.) * clarity;
    let air = 2.55 - 0.78 * clarity - 0.51 * detail - panorama * (0.93 - 0.18 * detail);
    let clear = clarity * light * (1. - 0.55 * cloud) * (1. - 0.85 * panorama);
    air * (1. - 0.64 * clear) / visibility
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_horizon_retains_a_blue_upper_sky_and_fades_in_cloud() {
        let at = |h, cloud| Day::sample(h, 24, 0.).palette(cloud, 0.);
        for hour in [6, 7, 17, 18] {
            let clear = at(hour, 0.);
            assert!(clear.horizon.x > clear.horizon.y && clear.horizon.y > clear.horizon.z);
            assert!(clear.sun.x > clear.sun.y && clear.sun.y > clear.sun.z);
            assert!(clear.zenith.z > clear.zenith.x);
            assert!(at(hour, 1.).warmth < clear.warmth);
        }
        let noon = at(12, 0.);
        assert_eq!(noon.warmth, 0.);
        assert!(noon.horizon.z > noon.horizon.y && noon.horizon.y > noon.horizon.x);
        assert!(noon.zenith.z > noon.zenith.y && noon.zenith.y > noon.zenith.x);
        assert!(noon.sun.min_element() > 0.9);
        assert_eq!(at(0, 0.).warmth, 0.);
        assert!(at(0, 0.).zenith.max_element() < 0.15);
    }

    #[test]
    fn daylight_sections_leave_dialogue_controls_alone_and_reset_in_studio() {
        let mut camera = ColorGrading::default();
        camera.global.exposure = -0.06;
        camera.global.post_saturation = 0.76;
        camera.global.temperature = -0.05;
        grade(&mut camera, 1.);
        assert!(camera.midtones.saturation > 1. && camera.shadows.saturation > 1.);
        grade(&mut camera, 0.);
        assert_eq!(camera.midtones.saturation, 0.92);
        assert_eq!(camera.midtones.gain, 1.);
        assert_eq!(camera.global.exposure, -0.06);
        assert_eq!(camera.global.post_saturation, 0.76);
        assert_eq!(camera.global.temperature, -0.05);
    }

    #[test]
    fn clear_day_keeps_nearby_contrast_and_preserves_the_clarity_slider() {
        let clear = extinction(120., 0.85, 0., 1., 0.);
        assert!((-(40. * clear).powi(2)).exp() > 0.9);
        for detail in [0., 0.5, 1.] {
            for range in [64., 120., 240., 320.] {
                let air = extinction(range, 1., detail, 1., 0.);
                assert!(air > 0. && air < extinction(range, 0.2, detail, 1., 0.));
                assert!(air < extinction(range, 1., detail, 1., 1.));
            }
        }
    }
}
