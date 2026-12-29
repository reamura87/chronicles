//! The watershed, rendered vertices and feet share a settled snow surface.
//! Only recent tracks are local to the observer and discarded on relocation.
use super::{massif::Summit, *};
use crate::{direct::Control, hydro::world::Epoch};

pub(crate) fn settle(site: &mut planet::Site, p: IVec2) {
    let s = site.summit;
    if site.ocean
        || site.water > 0.
        || s.ice >= 0.2
        || s.lava > 0.
        || planet::validating_old_sites()
        || planet::original()
    {
        return;
    }
    let cover = site.snow();
    if cover <= 0. {
        return;
    }
    // Wind-scoured ridges and deeper pockets share the mountain's lee
    // field. Ease the pack away on trails and at the edge of the glacier.
    let shelter = planet::field(p.x + p.y, p.y, 772_697, 9820);
    let drift = planet::field(p.x - p.y, p.y, 2_163_109, 9821);
    let depth = cover
        * cover
        * (0.12 + 0.22 * shelter + 0.11 * drift)
        * smooth(s.lift / 20.)
        * (1. - smooth(s.ice / 0.2))
        * (1. - 0.84 * s.trail)
        * (1. - s.ash);
    site.summit.powder = depth;
    site.bed += depth;
}

pub(crate) fn up(c: &Control, g: IVec2) -> f32 {
    let diff = |d| c.surface(g - d).site.bed - c.surface(g + d).site.bed;
    Vec3::new(diff(IVec2::X), 2., diff(IVec2::Y)).normalize().y
}

pub(crate) fn underfoot(c: &Control, g: IVec2) -> f32 {
    if c.cave.is_some() || c.aloft.is_some() || c.rides.is_some() || planet::home(g.x, g.y) {
        return 0.;
    }
    let s = c.surface(g).site;
    if s.summit.powder <= 0. || s.water > 0. {
        return 0.;
    }
    s.summit.powder * smooth((up(c, g) - 0.57) / 0.29)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Belt {
    Foot,
    Scree,
    Snow,
}

/// Search an actual shelf on this mountain. Reject bare cliffs, channels
/// and glacier crevasses even if their broad climate is below freezing.
pub(super) fn viewpoint(p: IVec2, belt: Belt) -> Option<IVec2> {
    let peak = Summit::at(p)?;
    let epoch = Epoch::default();
    let height = |q: IVec2| epoch.at(q.x, q.y).site.bed;
    let mut best = None;
    let mut score = 0.;
    for i in 0..384 {
        let ray = Vec2::from_angle(i as f32 * 2.399963);
        let q = if belt == Belt::Foot {
            peak.center
                + (ray * peak.radius * (0.79 + 0.61 * i as f32 / 384.))
                    .round()
                    .as_ivec2()
        } else if belt == Belt::Scree {
            peak.center
                + (ray * peak.radius * (0.28 + 0.55 * i as f32 / 384.))
                    .round()
                    .as_ivec2()
        } else {
            p + (ray * (i as f32 * 0.83)).round().as_ivec2()
        };
        let sample = epoch.at(q.x, q.y);
        let site = sample.site;
        if sample.channel
            || site.water > 0.
            || site.summit.ice > 0.1
            || site.summit.lift < 20.
            || site.summit.trail > 0.12
            || (belt == Belt::Snow && (site.snow() < 0.65 || site.climate.temp > 0.))
        {
            continue;
        }
        let diff = |d| height(q - d) - height(q + d);
        let up = Vec3::new(diff(IVec2::X), 2., diff(IVec2::Y)).normalize().y;
        let cover = match belt {
            Belt::Foot => {
                let h = Patch::at(q, site, up);
                h.grass * (0.45 + 0.55 * h.forest)
            }
            Belt::Scree => Patch::at(q, site, up).scree,
            Belt::Snow => site.snow_at(up),
        };
        if up * cover <= score || up < 0.72 {
            continue;
        }
        // A lone level vertex may be a sharp ledge with a vertical drop a
        // metre away. Look for a shelf wide enough for several actual steps.
        let mut slope = 0.0_f32;
        for offset in [
            IVec2::X,
            -IVec2::X,
            IVec2::Y,
            -IVec2::Y,
            IVec2::ONE,
            -IVec2::ONE,
            IVec2::new(-1, 1),
            IVec2::new(1, -1),
        ] {
            let delta = offset * 4;
            slope = slope.max((height(q + delta) - site.bed).abs() / delta.as_vec2().length());
        }
        let value = up * cover / (1. + slope * 2.);
        if value > score
            && !crate::cave::at(q).is_some_and(|v| {
                v.mouth_clear(crate::GroundPoint {
                    x: q.x * 10,
                    z: q.y * 10,
                })
            })
        {
            best = Some(q);
            score = value;
            if value > 0.7 {
                break;
            }
        }
    }
    best
}

/// Replay normal walking input after the capture harness reloads the world.
/// No movement commands or keyboard changes are scheduled in live play.
pub(crate) fn walk_preview(mut frame: Local<u32>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    *frame += 1;
    if *frame == 57 {
        keys.press(KeyCode::KeyD);
    }
    if *frame == 95 {
        keys.release(KeyCode::KeyD);
    }
}

pub(crate) const PRINTS: usize = 12;

#[derive(Default)]
pub(crate) struct Tracks {
    pub steps: [Vec4; PRINTS],
    last: Option<(IVec2, Vec2)>,
    right: bool,
    deposit: f32,
}

impl Tracks {
    pub fn walk(&mut self, origin: IVec2, here: Vec2, depth: f32) {
        if depth <= 0.
            || self
                .last
                .is_some_and(|(base, p)| base != origin || p.distance_squared(here) > 9.)
        {
            if self.last.is_some() {
                *self = Self::default();
            }
            if depth <= 0. {
                return;
            }
        }
        let (_, prev) = *self.last.get_or_insert((origin, here));
        let delta = here - prev;
        if delta.length_squared() < 0.55 * 0.55 {
            return;
        }
        let dir = delta.normalize();
        let p = prev + dir.perp() * if self.right { -0.105 } else { 0.105 };
        // Keep the freshest at slot zero so the shader can stop at the
        // first empty slot, even while older prints are filling in.
        self.steps.rotate_right(1);
        self.steps[0] = Vec4::new(p.x, p.y, dir.x, dir.y);
        self.right = !self.right;
        self.last = Some((origin, here));
    }

    /// Integrate fresh snowfall even after the ground has turned white.
    /// Pack remaining contrast into the length of the heel-to-toe vector.
    pub(crate) fn bury(&mut self, amount: f32) {
        if amount <= 0. || self.steps[0] == Vec4::ZERO {
            return;
        }
        self.deposit += amount;
        // Match the material's quantisation. Subtle falls need no upload
        // until they accumulate to a visible change.
        let fill = (self.deposit * 64.).floor() / 64.;
        if fill == 0. {
            return;
        }
        self.deposit -= fill;
        for stamp in &mut self.steps {
            if *stamp == Vec4::ZERO {
                break;
            }
            let strength = stamp.zw().length();
            let left = (strength * 64.).round() / 64. - fill;
            if left <= 0. {
                *stamp = Vec4::ZERO;
            } else {
                let ratio = left / strength;
                stamp.z *= ratio;
                stamp.w *= ratio;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn powder_changes_walkable_height_and_compresses_on_trails() {
        let mut s = planet::site(0, 0);
        let p = IVec2::new(3451, 1775);
        s.ocean = false;
        s.bed = 3200.;
        s.water = 0.;
        s.summit = super::super::massif::Surface {
            lift: 2000.,
            ..default()
        };
        s.climate.temp = -8.;
        s.climate.moisture = 0.7;
        let mut trail = s;
        trail.summit.trail = 1.;
        let mut thaw = s;
        thaw.climate.temp = 12.;
        let mut stream = s;
        stream.water = 0.3;
        settle(&mut s, p);
        settle(&mut trail, p);
        settle(&mut thaw, p);
        settle(&mut stream, p);
        assert!(s.bed > trail.bed && trail.bed > 3200.);
        assert_eq!(thaw.bed, 3200.);
        assert_eq!(stream.bed, 3200.);
        assert_eq!(s.snow_at(0.3), 0.);
        assert_eq!(s.snow_at(1.), 1.);
        let warm = Patch::at(p, thaw, 1.);
        assert_eq!(warm.scree, 0.);
        thaw.climate.temp = 3.;
        assert!(Patch::at(p, thaw, 0.89).scree > Patch::at(p, thaw, 0.41).scree);
    }

    #[test]
    fn snowfall_fills_old_tracks_before_newer_steps() {
        let mut t = Tracks::default();
        t.walk(IVec2::ZERO, Vec2::ZERO, 0.3);
        t.walk(IVec2::ZERO, Vec2::Y, 0.3);
        let first = t.steps[0];
        t.bury(0.);
        t.bury(1. / 128.);
        assert_eq!(first, t.steps[0]);
        t.bury(0.5 - 1. / 128.);
        assert_eq!(t.steps[0].zw().length(), 0.5);
        t.walk(IVec2::ZERO, Vec2::Y * 2., 0.3);
        t.bury(0.5);
        assert_eq!(t.steps[0].zw().length(), 0.5);
        assert_eq!(t.steps[1], Vec4::ZERO);
        t.bury(1.);
        assert_eq!(t.steps, [Vec4::ZERO; PRINTS]);
    }

    #[test]
    fn steps_alternate_and_reset_on_rebase_and_dry_ground() {
        let mut t = Tracks::default();
        for i in 0..=PRINTS + 2 {
            t.walk(IVec2::ZERO, Vec2::Y * i as f32, 0.3);
        }
        assert!(t.steps[0].x * t.steps[1].x < 0.);
        assert_eq!(t.steps[0].y, (PRINTS + 1) as f32);
        assert_eq!(t.steps[PRINTS - 1].y, 2.);
        t.walk(IVec2::X, Vec2::ZERO, 0.3);
        assert_eq!(t.steps, [Vec4::ZERO; PRINTS]);
        t.walk(IVec2::X, Vec2::Y, 0.3);
        t.walk(IVec2::X, Vec2::Y, 0.);
        assert_eq!(t.steps, [Vec4::ZERO; PRINTS]);
    }
}
