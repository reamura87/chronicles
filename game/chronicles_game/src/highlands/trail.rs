//! A path crosses the slope on alternating traverses. Closest-point
//! projection onto the same graded centreline drives tread, cut and plants.
use super::{
    massif::{Form, Summit},
    *,
};
use crate::terrain::land;

const TURNS: i32 = 10;
const STEPS: i32 = 32;
const N: usize = (TURNS * STEPS + 1) as usize;
struct Route {
    key: (u64, IVec2),
    points: [Vec2; N],
}
thread_local! {
    static ROUTE:std::cell::RefCell<Option<Route>>=const{std::cell::RefCell::new(None)};
}
#[derive(Clone, Copy)]
pub struct Track {
    pub edge: f32,
    pub tangent: Vec2,
    start: Vec2,
    span: Vec2,
    t: f32,
}

impl Track {
    pub(super) fn segment(q: Vec2, a: Vec2, b: Vec2, hit: &mut Option<Self>) {
        let span = b - a;
        let t = ((q - a).dot(span) / span.length_squared()).clamp(0., 1.);
        let d = (a + span * t).distance_squared(q);
        if d < hit.map_or(5.5f32.powi(2), |h| h.edge * h.edge) {
            *hit = Some(Self {
                edge: d.sqrt(),
                start: a,
                span,
                t,
                tangent: span.normalize(),
            });
        }
    }
}

impl Summit {
    fn limits(self) -> (f32, f32) {
        (
            0.92,
            if self.form == Form::Caldera {
                0.29
            } else {
                0.14
            },
        )
    }
    pub(super) fn waypoint(self, index: i32) -> Vec2 {
        let t = index as f32 / STEPS as f32;
        let (base, rim) = self.limits();
        let r = base.lerp(rim, t / TURNS as f32);
        // Cross the flank away from the glacier. The upper bends are
        // shorter. Narrow cuts and rough ledges break up the traverses.
        let leg = t.floor() as i32;
        let part = t.fract();
        let swing = |k: i32| {
            let jitter = land().hash(self.center.x, k, 9961);
            (0.43 + 0.26 * jitter) * if k % 2 == 0 { 1. } else { -1. }
        };
        let angle = swing(leg).lerp(swing(leg + 1), part * 0.79 + smooth(part) * 0.21)
            + 0.21 * (t * 0.88 + self.phase).sin();
        let bend = 0.0047 * (t * 11. + self.phase).sin() + 0.0026 * (t * 19.).sin();
        -self.flow.rotate(Vec2::from_angle(angle)) * ((r + bend) * self.radius)
    }
    pub fn track(self, q: Vec2) -> Option<Track> {
        let (base, rim) = self.limits();
        let r = q.length() / self.radius;
        if self.form == Form::Horn && r >= 1. {
            return range::crossing(self, q);
        }
        if !(rim - 0.02..=base + 0.02).contains(&r) || q.dot(self.flow) > -0.58 * q.length() {
            return None;
        }
        let step = ((base - r) / (base - rim) * (TURNS * STEPS) as f32).round() as i32;
        // The radial wobble is < four steps. Avoid traversing all bends.
        let begin = (step - 6).max(0);
        let end = (step + 7).min(TURNS * STEPS);
        ROUTE.with_borrow_mut(|slot| {
            let key = (land().0, self.center);
            if slot.as_ref().is_none_or(|r| r.key != key) {
                *slot = Some(Route {
                    key,
                    points: std::array::from_fn(|i| self.waypoint(i as i32)),
                });
            }
            let points = &slot.as_ref().unwrap().points;
            let mut a = points[begin.clamp(0, TURNS * STEPS) as usize];
            let mut hit = None;
            for k in begin + 1..=end {
                let b = points[k as usize];
                Track::segment(q, a, b, &mut hit);
                a = b;
            }
            hit
        })
    }
    pub(super) fn trailhead(self) -> Option<IVec2> {
        let mut fallback = None;
        for i in [108, 85, 142, 53, 38, 25, 170, 12]
            .into_iter()
            .chain(14..155)
        {
            let g = self.center + self.waypoint(i).round().as_ivec2();
            let s = crate::hydro::world::Epoch::default().at(g.x, g.y);
            if s.site.summit.trail > 0.8
                && !s.channel
                && s.site.water <= 0.
                && s.site.snow() < 0.29
                && s.site.summit.ash < 0.2
                && s.site.summit.basalt < 0.45
            {
                fallback.get_or_insert(g);
                let Some(track) = self.track((g - self.center).as_vec2()) else {
                    continue;
                };
                let mut last = s.site.bed;
                // Dry, gently inclined stretch long enough for a walker
                // and a trailing camera. The path itself is unchanged.
                if (1..=12).chain(-6..0).all(|i| {
                    let q = g + (track.tangent * (i as f32 * 1.5)).round().as_ivec2();
                    let sample = crate::hydro::world::Epoch::default().at(q.x, q.y);
                    if i == -6 {
                        last = sample.site.bed;
                    }
                    let step = (sample.site.bed - last).abs();
                    last = sample.site.bed;
                    !sample.channel
                        && sample.site.water <= 0.
                        && step < 0.82
                        && sample.site.summit.trail > 0.44
                }) {
                    return Some(g);
                }
            }
        }
        fallback
    }
}

pub(super) fn camera(peak: Summit, target: Vec3, g: IVec2) -> Option<(Transform, f32)> {
    let track = peak.track((g - peak.center).as_vec2())?;
    let f = Vec3::new(track.tangent.x, 0., track.tangent.y);
    let q = (g - peak.center).as_vec2().normalize();
    let eye = target - f * 6.8 + Vec3::Y * 4.3 + Vec3::new(q.x, 0., q.y) * 0.65;
    Some((
        Transform::from_translation(eye).looking_at(target + f * 4. + Vec3::Y * 0.6, Vec3::Y),
        1.09,
    ))
}

pub(crate) fn grade(g: IVec2, s: &mut planet::Site, peak: Summit) {
    if s.summit.ice > 0.05 || s.bed <= FOOT {
        return;
    }
    let Some(track) = peak.track((g - peak.center).as_vec2()) else {
        return;
    };
    let width = 1.25 + 0.55 * planet::field(g.x, g.y, 3_292_987, 9957);
    let cut = 1. - smooth((track.edge - width) / 3.2);
    if cut <= 0. {
        return;
    }
    // Share the heights at hairpins. Blend the fine folded strata as
    // well, or a path through a ridge becomes a deep, vertical trench.
    let steps = (track.span.length() / 6.).ceil().max(1.);
    let along = track.t * steps;
    let index = along.floor().min(steps - 1.);
    let h = |k: f32| {
        let p = peak.center
            + (track.start + track.span * ((index + k) / steps))
                .round()
                .as_ivec2();
        let bed = planet::ungraded(p.x, p.y).bed;
        Vec2::new(bed, relief(p, bed, 1.))
    };
    let profile = h(0.).lerp(h(1.), along - index);
    s.bed = s.bed.lerp(profile.x - 0.12, cut);
    s.summit.grading = (profile.y - relief(g, s.bed, 1.)) * cut;
    s.summit.trail = 1. - smooth((track.edge - width * 0.61) / (width * 0.93));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traverses_are_connected_and_keep_plants_off_the_tread() {
        crate::terrain::elsewhere(Some(4217));
        let p = Summit::locate(Form::Horn, false).unwrap();
        let peak = Summit::at(p).unwrap();
        let mut length = 0.;
        for k in 1..=TURNS * STEPS {
            let (a, b) = (peak.waypoint(k - 1), peak.waypoint(k));
            length += a.distance(b);
            let mid = a.lerp(b, 0.5);
            assert!(peak.track(mid).is_some_and(|t| t.edge < 0.01), "{k}");
        }
        assert!(length > peak.radius * 3.);
        let p = peak.trailhead().expect("walkable path");
        let s = planet::site(p.x, p.y);
        assert!(s.summit.trail > 0.8 && !s.exposed_soil());
        assert_eq!(Patch::at(p, s, 1.).forest, 0.);
        crate::terrain::elsewhere(None);
    }
}
