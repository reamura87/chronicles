//! Small-scale mountain relief and the habitat shared by rocks, ground
//! cover, forest, forage and wildlife. The continental climate stays intact.
use crate::{biome::Zone, planet, terrain::smooth};
use bevy::prelude::*;
pub(crate) mod activity;
pub(crate) mod display;
mod ice;
pub(crate) mod massif;
pub(crate) mod range;
pub(crate) mod snow;
pub(crate) mod trail;
pub(crate) mod wind;

pub(crate) const FOOT: f32 = 115.;

#[derive(Clone, Copy, Default)]
pub(crate) struct Preview {
    pub erupt: bool,
    pub lava: bool,
    pub ash: bool,
    pub hut: bool,
    pub snow: bool,
    pub cold: bool,
    pub faint: bool,
    pub fire: bool,
    pub coat: bool,
    pub aerial: bool,
    pub walk: bool,
    pub scree: bool,
    pub foothill: bool,
    pub trail: bool,
    pub thaw: bool,
    pub range: bool,
}
pub(crate) fn preview() -> Preview {
    static MODE: std::sync::OnceLock<Preview> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        if !crate::terrain::solo() || !std::env::args().any(|a| a == "--highlands-004") {
            return Preview::default();
        }
        let flag = |name: &str| std::env::args().any(|a| a == name);
        let fire = flag("--campfire-004");
        let coat = flag("--coat-004");
        let cold = flag("--hypothermia-004") || flag("--faint-004") || fire || coat;
        Preview {
            erupt: flag("--eruption-004")
                || flag("--lava-004")
                || flag("--ash-004")
                || flag("--hut-004"),
            lava: flag("--lava-004") || flag("--hut-004"),
            hut: flag("--hut-004"),
            ash: flag("--ash-004"),
            snow: flag("--snow-004") || flag("--snowfall-004") || cold,
            cold,
            fire,
            coat,
            faint: flag("--faint-004"),
            scree: flag("--scree-004"),
            foothill: flag("--foothill-004"),
            aerial: flag("--aerial-004"),
            walk: flag("--walk-004") && flag("--capture-004"),
            trail: flag("--trail-004"),
            thaw: flag("--thaw-004"),
            range: flag("--range-004"),
        }
    })
}

/// Only the remote survey camera is kilometres away from the simulation
/// focus. Use one continuous mountain mesh there, without streaming the
/// close-range patch and all its props around the unseen player.
#[derive(Resource)]
pub(crate) struct Aerial;

pub(crate) fn season_tick(z: i32, tick: u64) -> u64 {
    if preview().thaw && !planet::original() && !planet::validating_old_sites() {
        tick.saturating_add(ice::summer(z))
    } else {
        tick
    }
}

pub(crate) fn filming() -> bool {
    static CAPTURE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAPTURE.get_or_init(|| {
        std::env::args().any(|a| a == "--debug-004")
            && std::env::args().any(|a| a == "--capture-004")
            && std::env::args().any(|a| a == "--highlands-004")
    })
}

/// Ordinary panel (English) and survival panel (Indonesian).
pub(crate) fn label(p: IVec2, site: planet::Site) -> (&'static str, &'static str) {
    use massif::Form::*;
    if site.summit.ice > 0.3 {
        return ("Valley glacier", "Gletser lembah");
    }
    if site.summit.lift > 20.
        && let Some(s) = massif::Summit::at(p)
    {
        return match s.form {
            Strato => ("Stratovolcano", "Stratovolkano"),
            Shield => ("Shield volcano", "Gunung api perisai"),
            Caldera => ("Caldera", "Kaldera"),
            Horn if site.summit.trail > 0.1 && (p - s.center).as_vec2().length() > s.radius => {
                ("Mountain pass", "Celah gunung")
            }
            Horn if site.snow() > 0.5 => ("Snow peak", "Puncak bersalju"),
            Horn => ("Mountain ridge", "Punggung gunung"),
        };
    }
    if site.snow() > 0.5 {
        ("Snowfield", "Hamparan salju")
    } else {
        ("Highlands", "Dataran tinggi")
    }
}

pub(crate) fn capture(
    c: &crate::direct::Control,
    target: Vec3,
    g: IVec2,
) -> Option<(Transform, f32)> {
    let site = planet::site(g.x, g.y);
    if let Some(peak) = massif::Summit::at(g)
        && site.summit.lift > 18.
    {
        let along = Vec3::new(peak.flow.x, 0., peak.flow.y);
        if (preview().snow || preview().scree || preview().foothill || preview().ash)
            && !preview().aerial
        {
            let close = preview().cold && !(preview().fire || preview().coat || preview().faint);
            let focus = target + Vec3::Y * if close { 1.35 } else { 1.05 };
            let rise = |d: IVec2| c.surface(g + d).site.bed - c.surface(g - d).site.bed;
            let uphill = Vec2::new(rise(IVec2::X), rise(IVec2::Y)).normalize_or(peak.flow);
            let back = if preview().walk {
                Vec2::new(-0.8, 0.6)
            } else if preview().foothill {
                (g - peak.center).as_vec2().normalize_or(peak.flow)
            } else if preview().scree || preview().ash {
                uphill.perp() * 0.8 + uphill * 0.6
            } else {
                (uphill.perp() - uphill * 0.32).normalize()
            };
            let mut eye = if close {
                target + Vec3::new(1.12, 1.53, 0.95)
            } else {
                target + Vec3::new(back.x * 5.5, 2.45, back.y * 5.5)
            };
            for i in 1..=5 {
                let t = i as f32 / 5.;
                let q = focus.lerp(eye, t);
                eye.y += (c.floor(q.x, q.z, false) + 0.65 - q.y).max(0.) / t;
            }
            return Some((
                Transform::from_translation(eye).looking_at(focus, Vec3::Y),
                1.02,
            ));
        }
        if preview().range
            && !preview().trail
            && let Some(shot) = range::camera(c, peak, g)
        {
            return Some(shot);
        }
        if preview().trail {
            return trail::camera(peak, target, g);
        }
        if preview().lava
            && let Some((_, channel)) = activity::overlook(peak)
        {
            let local = (channel - c.origin).as_vec2();
            let h = c.floor(local.x, local.y, false);
            let focus = Vec3::new(local.x, h + 0.5, local.y);
            let eye = if preview().hut {
                focus + Vec3::Y * 16. + (target - focus).with_y(0.).normalize_or(along) * 9.
            } else {
                target + Vec3::Y * 9.5 + along * 9.
            };
            return Some((
                Transform::from_translation(eye).looking_at(focus, Vec3::Y),
                1.18,
            ));
        }
        let center = peak.center - c.origin;
        let center = Vec3::new(
            center.x as f32,
            planet::site(peak.center.x, peak.center.y).bed,
            center.y as f32,
        );
        let (eye, focus) = if preview().erupt && peak.form != massif::Form::Horn {
            let wind = activity::air(peak).normalize_or_zero();
            let cross = Vec3::new(-wind.y, 0., wind.x) * wind.perp().dot(peak.flow).signum();
            let eye = center
                + (along + cross * 0.66).normalize_or(along) * peak.radius * 1.82
                + Vec3::Y * peak.radius * 0.51;
            (eye, center + Vec3::Y * (peak.height * 0.145))
        } else if site.summit.ice > 0.5 || preview().thaw {
            (
                target + along * 18. + Vec3::Y * 39. + along.cross(Vec3::Y) * 12.,
                target - along * 6. + Vec3::Y * 4.,
            )
        } else {
            let top = center.y.max(target.y);
            let tilt = match peak.form {
                massif::Form::Caldera => 0.91,
                massif::Form::Shield => 0.28,
                _ => 0.40,
            };
            let eye = center
                + along
                    * (peak.radius
                        * if peak.form == massif::Form::Horn {
                            2.21
                        } else {
                            1.12
                        })
                + Vec3::Y * (peak.radius * tilt + top - center.y);
            let drop = if peak.form == massif::Form::Caldera {
                0.
            } else {
                0.37
            };
            (eye, center - Vec3::Y * (peak.height * drop))
        };
        return Some((
            Transform::from_translation(eye).looking_at(focus, Vec3::Y),
            if site.summit.ice > 0.5 || preview().thaw {
                1.04
            } else {
                0.84
            },
        ));
    }
    let v = crate::cave::at(g)?;
    let along = Vec3::new(v.axis.x as f32, 0., v.axis.y as f32);
    let eye = target + Vec3::Y * 2.35 - along * 1.6;
    let focus = target + along * 16.;
    let (base, roof) = c.cavern(v, focus.x, focus.z);
    Some((
        Transform::from_translation(eye)
            .looking_at(focus.with_y(base + (roof - base).min(7.) * 0.62), Vec3::Y),
        1.04,
    ))
}

/// Oblique resistant beds cut by narrower gullies. Apply this after the
/// regional watershed is routed so the river network keeps its old course.
/// Integer shears keep the fields periodic even across the date line.
pub(crate) fn relief(p: IVec2, bed: f32, bank: f32) -> f32 {
    if bed <= FOOT || bank <= 0. {
        return 0.;
    }
    let mass = smooth((bed - FOOT) / 275.) * bank;
    let fold = planet::field(p.x + p.y, p.y, 192_433, 9810) - 0.5;
    let fault = planet::field(p.x - p.y, p.y, 391_147, 9811) - 0.5;
    let ridge = 1. - (fold * 2. + fault * 0.38).abs().min(1.);
    let crest = ridge * ridge * ridge;
    let spur = planet::field(p.x, p.y, 807_731, 9812) - 0.5;
    let height = 16. * crest + 7. * fault + (2.8 + 4. * crest) * spur;
    // Shallow shelves on the steeper sides of the fold.
    let shelf = ((bed + height) * 1.26 + fold * 3.).sin();
    mass * (height + 0.32 * shelf - 2.)
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Patch {
    pub weight: f32,
    pub rock: f32,
    pub scree: f32,
    pub grass: f32,
    pub forest: f32,
    pub frost: f32,
}

impl Patch {
    pub fn at(p: IVec2, site: planet::Site, up: f32) -> Self {
        let weight = smooth((site.bed - FOOT) / 205.);
        if weight == 0. || site.ocean || site.water > 0. {
            return Self::default();
        }
        let c = wind::Barrier::at(p).air(site.climate);
        let lee = planet::field(p.x + p.y, p.y, 772_697, 9820);
        let seams = planet::field(p.x - p.y, p.y, 2_163_109, 9821);
        let steep = smooth((0.943 - up) / 0.265);
        let exposure = smooth((0.68 * seams + 0.32 * (1. - lee) - 0.40) / 0.39);
        let rock = steep + (1. - steep) * exposure * 0.72;
        let frost = 1. - smooth((c.temp + 5.) / 8.);
        let wet = smooth((c.moisture - 0.09 + (lee - 0.5) * 0.18) / 0.39);
        // Freeze-thaw debris banks below cliff faces, thinning out where
        // perennial snow settles or the slope can no longer hold sand.
        let snow = site.snow();
        let scree = smooth((10. - c.temp + 3. * (seams - 0.5)) / 8.)
            * smooth((up - 0.54) / 0.24)
            * (0.56 + 0.44 * lee)
            * (1. - snow)
            * site.summit.growth();
        let grass = (1. - rock)
            * (1. - frost)
            * (0.22 + 0.78 * wet).sqrt()
            * site.summit.growth()
            * (1. - snow)
            * (1. - scree);
        let forest = grass
            * smooth((c.temp - 1.) / 6.)
            * smooth((lee - 0.21) / 0.43)
            * (1. - smooth((site.bed - 2400.) / 700.));
        let barren = site.zone().bare();
        Self {
            weight,
            rock,
            scree,
            grass: if barren { 0. } else { grass },
            forest: if barren || site.zone() == Zone::Alpine {
                0.
            } else {
                forest
            },
            frost,
        }
    }

    pub fn tree_cover(self) -> f32 {
        1. - self.weight * (1. - self.forest)
    }

    pub fn tint(self, base: Vec3, zone: Zone) -> Vec3 {
        if self.weight == 0. {
            return base;
        }
        let heath = Vec3::new(0.35, 0.30, 0.155)
            .lerp(Vec3::new(0.22, 0.38, 0.103), self.grass)
            .lerp(Vec3::new(0.083, 0.185, 0.079), self.forest);
        let slate = Vec3::new(0.32, 0.285, 0.235).lerp(Vec3::new(0.28, 0.32, 0.37), self.frost);
        let soil = if zone.bare() { base } else { heath };
        let grit = Vec3::new(0.52, 0.413, 0.30).lerp(slate, self.rock * 0.72);
        base.lerp(
            soil.lerp(slate, self.rock).lerp(grit, self.scree),
            self.weight,
        )
    }
}

/// Sample the same central differences as the one-metre terrain mesh.
pub(crate) fn habitat(c: &crate::direct::Control, p: IVec2, site: planet::Site) -> Patch {
    if site.bed <= FOOT {
        return Patch::default();
    }
    let slope = |d| c.surface(p - d).site.bed - c.surface(p + d).site.bed;
    let normal = Vec3::new(slope(IVec2::X), 2., slope(IVec2::Y)).normalize();
    Patch::at(p, site, normal.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beds_wrap_and_leave_the_shore_and_channels_alone() {
        let p = IVec2::new(-1955, 716);
        assert_eq!(relief(p, 42., 1.), 0.);
        assert_eq!(relief(p, 640., 0.), 0.);
        let mut span = (0f32, 0f32);
        for i in 0..256 {
            let at = p + IVec2::new(i, -i);
            let y = relief(at, 640., 1.);
            assert!((y - relief(at + IVec2::X * planet::WIDTH, 640., 1.)).abs() < 0.001);
            span = (span.0.min(y), span.1.max(y));
        }
        assert!(span.1 - span.0 > 3.);
    }
    #[test]
    fn rock_frost_and_shelter_set_the_tree_line() {
        let mut s = planet::site(0, 0);
        s.bed = 800.;
        s.ocean = false;
        s.water = 0.;
        s.climate.moisture = 0.78;
        s.climate.temp = 8.;
        let p = IVec2::new(1223, -851);
        let cliff = Patch::at(p, s, 0.45);
        assert_eq!((cliff.rock, cliff.grass, cliff.forest), (1., 0., 0.));
        s.climate.temp = -9.;
        let peak = Patch::at(p, s, 1.);
        assert_eq!((peak.frost, peak.grass, peak.forest), (1., 0., 0.));
    }
}
