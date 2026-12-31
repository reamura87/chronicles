use super::*;

pub(crate) const PANT_DURATION: f32 = 1.56;
pub(crate) fn breath_cycle(t: f32) -> f32 {
    (t * TAU * 3.25 + 0.16 * (t * 8.).sin()).sin()
}
pub(super) fn pant(remaining: f32) -> f32 {
    let t = PANT_DURATION - remaining;
    let fade = terrain::smooth(t * 5.) * terrain::smooth(remaining * 4.);
    fade * (0.31 + 0.09 * breath_cycle(t))
}

pub(super) fn wing(species: Species, side: f32, air: f32, flap: f32) -> Quat {
    if species == Species::Bird {
        let fold = 1. - terrain::smooth(air * 2.);
        // Sweep the primaries back and roll the wing against the ribs.
        Quat::from_rotation_z(side * (flap - 1.24 * fold))
            * Quat::from_rotation_y(side * fold * 1.43)
            * Quat::from_rotation_x(-fold * 0.10)
    } else {
        Quat::from_rotation_z(side * flap)
    }
}

pub(super) struct Collapse {
    pub offset: Vec3,
    pub rotation: Quat,
    pub neck: Quat,
    fold: f32,
    slide: f32,
    pub twitch: f32,
    pub pool: f32,
}

impl Collapse {
    pub fn leg(&self, i: usize) -> Quat {
        let reach = if i % 2 == 0 { 1. } else { 0.61 };
        let pitch = if i < 2 { self.fold } else { -self.fold };
        Quat::from_rotation_z(self.slide) * Quat::from_rotation_x(pitch * reach + self.twitch)
    }
}

pub(super) fn collapse(a: &Animal, t: f32) -> Collapse {
    let h = a.rig.leg_pivots[0].y;
    let width = match a.species {
        Species::Bird => 0.056,
        Species::Chicken => 0.15,
        Species::Cat => 0.078,
        Species::Dog => 0.15,
        Species::Tiger | Species::Lion => 0.235,
        Species::Deer => 0.175,
        Species::Banteng => 0.336,
        Species::Bear => 0.351,
        Species::Boar => 0.21,
        Species::Goat => 0.15,
    };
    let buckle = terrain::smooth(t * 4.);
    let tip = terrain::smooth((t - 0.12) * 2.55);
    let settle = terrain::smooth((t - 0.45) * 2.);
    let breath = (t * TAU * 4.5).sin() * (1. - settle) * buckle;
    let twitch = (t * TAU * 7.).sin() * buckle * (1. - t).powi(2) * 0.16;
    let angle = tip * std::f32::consts::FRAC_PI_2;
    let (s, c) = angle.sin_cos();
    // Rotate about the ribcage and move its centre down to the flank.
    // Rotating a standing model about its feet makes the whole body float.
    let center = h * 1.09;
    // Forefeet slide forward, hocks back. Match the drop to the
    // projected length of a folded leg while the hooves still bear weight.
    let fold = -0.46 * buckle + 0.22 * settle;
    let slide = 0.64 * buckle * (1. - tip);
    let leg = h * fold.cos() * (angle + slide).cos();
    let above = (center - h) * c + width * s + leg + breath * h * 0.022;
    let roll = if a.species == Species::Deer {
        -0.28 * tip
    } else {
        0.
    };
    Collapse {
        offset: Vec3::new(center * s, above - center * c + a.air * (1. - buckle), 0.) * a.scale,
        rotation: Quat::from_rotation_z(angle),
        neck: Quat::from_rotation_x(0.56 * buckle + breath * 0.095)
            * Quat::from_rotation_y(-0.14 * tip + twitch)
            * Quat::from_rotation_z(roll),
        fold,
        slide,
        twitch,
        pool: width * 1.85 * terrain::smooth(t * 1.45),
    }
}
