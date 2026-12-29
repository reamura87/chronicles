//! Random-access volcanic cycle. The same drainage lines feed the lava
//! mesh, wildlife avoidance and the scar left after a flow cools.
use super::{
    massif::{Form, Summit},
    *,
};
use crate::{DAY, climate, terrain::land};

const INTERVAL: u64 = DAY as u64 / 6;
const YEAR: u64 = 365 * DAY as u64;
pub(super) const STEPS: usize = 64;
pub(super) const STREAMS: usize = 3;
const REACH: f32 = 3200.;
static PREVIEW_VENT: std::sync::OnceLock<IVec2> = std::sync::OnceLock::new();

pub(super) fn preview_vent(v: Summit) {
    let _ = PREVIEW_VENT.set(v.center);
}

/// A near view on the bank of the longest channel already reached by
/// the preview flow. No special route or rocks are created for the shot.
pub(crate) fn overlook(v: Summit) -> Option<(IVec2, IVec2)> {
    channels(v, |c| {
        let path = c.paths.iter().max_by_key(|p| p.end)?;
        if path.end < 4 {
            return None;
        }
        let mid = if super::preview().hut {
            path.end * 3 / 4
        } else {
            path.end / 2
        };
        let node = path.nodes[mid];
        let side = (path.nodes[mid + 1].p - path.nodes[mid - 1].p)
            .normalize()
            .perp();
        let stream = v.center + node.p.round().as_ivec2();
        for sign in [1., -1.] {
            let at = node.p + side * (sign * (node.width + 8.));
            if c.sample(at, 1.) == 0. {
                return Some((v.center + at.round().as_ivec2(), stream));
            }
        }
        None
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Event {
    /// Time since vent opening, measured in watershed growth periods.
    pub age: f32,
    pub intensity: f32,
    pub front: f32,
    pub hot: f32,
    scar: f32,
}
impl Event {
    fn phase(age: f32, form: Form) -> Self {
        let erupt = smooth(age / 0.08) * (1. - smooth((age - 0.65) / 0.35));
        let pressure = match form {
            Form::Shield => 0.45,
            Form::Caldera => 1.,
            _ => 0.88,
        };
        Self {
            age,
            intensity: erupt * pressure,
            front: smooth(age / 0.86),
            hot: smooth(age / 0.04) * (1. - smooth((age - 0.78) / 0.73)),
            scar: 1. - smooth((age - 6.) / 120.),
        }
    }
    pub fn at(peak: Summit, tick: u64) -> Option<Self> {
        if peak.form == Form::Horn {
            return None;
        }
        let seed = land().hash(peak.center.x, peak.center.y, 9971);
        let start = if PREVIEW_VENT.get() == Some(&peak.center) {
            (INTERVAL * 3) / 5
        } else {
            (seed as f64 * YEAR as f64) as u64
        };
        let age = ((tick % YEAR + start) % YEAR) as f32 / INTERVAL as f32;
        (age < 126.).then(|| Self::phase(age, peak.form))
    }
    pub fn ash(self, relative: Vec2, wind: Vec2) -> f32 {
        let down = relative.dot(wind.normalize_or_zero());
        let width = 145. + 0.22 * down.max(0.);
        let cross = relative.perp_dot(wind.normalize_or_zero()).abs();
        let fall = smooth((self.age - (down.max(0.) / REACH) * 0.48) / 0.24);
        let clear = 1. - smooth((self.age - 1.) / 18.);
        let cone = smooth((down + 180.) / 340.) * (1. - smooth(cross / width));
        let reach = REACH * wind.length().clamp(0.35, 1.);
        cone * fall * clear * (1. - smooth((relative.length() - 0.28 * reach) / (0.72 * reach)))
    }
}

/// Match the circulation used for visible weather and the rain shadow.
pub fn air(peak: Summit) -> Vec2 {
    crate::climate::circulation(planet::latitude(peak.center.y))
        * wind::Barrier::at(peak.center).gust()
}

/// Only live vents expose occupants. Deposits last much longer on the ground.
#[derive(Clone, Copy)]
pub(crate) struct Hazard {
    peak: Summit,
    event: Event,
}

impl Hazard {
    pub fn at(g: IVec2, tick: u64) -> Option<Self> {
        if planet::home(g.x, g.y) || planet::original() {
            return None;
        }
        let peak = Summit::at(g)?;
        let event = Event::at(peak, tick)?;
        (event.hot > 0. && (g - peak.center).as_vec2().length_squared() < REACH * REACH)
            .then_some(Self { peak, event })
    }

    pub fn heat(self, g: IVec2) -> f32 {
        let q = (g - self.peak.center).as_vec2();
        if q.length_squared() > self.peak.radius.powi(2) {
            return 0.;
        }
        self.event.hot * channels(self.peak, |paths| paths.sample(q, self.event.front))
    }

    pub fn ash(self, g: IVec2) -> f32 {
        let q = (g - self.peak.center).as_vec2();
        self.event.intensity * self.event.ash(q, air(self.peak))
    }
}

/// The same extinction used by the weather fog and short-range sight tests.
pub fn extinction(ash: f32) -> f32 {
    0.079 * ash * ash
}

pub fn visibility(ash: f32) -> f32 {
    extinction(ash).max(f32::EPSILON).recip()
}

/// Test only the neighbourhood of a moving front. A stationary player
/// sees ash settle and the plants under lava disappear between growth ticks.
pub fn changed(g: IVec2, side: i32, old: u64, now: u64) -> bool {
    let Some(v) = Summit::at(g) else { return false };
    if v.form == Form::Horn || (g - v.center).as_vec2().length_squared() > REACH * REACH {
        return false;
    }
    let events = [Event::at(v, old), Event::at(v, now)];
    if events.iter().flatten().all(|e| e.age > 1.51) {
        return false;
    }
    let mid = (g - v.center).as_vec2();
    let wind = air(v);
    let [before, after] = events.map(|e| e.map_or(0., |e| e.ash(mid, wind)));
    if (before * 20.).round() != (after * 20.).round() {
        return true;
    }
    let [a, b] = events.map(|e| e.map_or(0., |e| e.front));
    if a == b || mid.length() > v.radius + side as f32 {
        return false;
    }
    // A chunk can straddle the stream even if its centre is on dry land.
    channels(v, |c| {
        c.paths.iter().any(|path| {
            if path.end == 0 {
                return false;
            }
            let start = (a.min(b) * path.end as f32).floor() as usize;
            let end = (a.max(b) * path.end as f32).ceil() as usize;
            path.nodes[start..=end].windows(2).any(|pair| {
                let d = pair[1].p - pair[0].p;
                let q = mid - pair[0].p;
                let t = (q.dot(d) / d.length_squared()).clamp(0., 1.);
                (q - d * t).length_squared()
                    < (pair[0].width.max(pair[1].width) + side as f32 * 0.75 + 2.).powi(2)
            })
        })
    })
}

#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Node {
    pub p: Vec2,
    pub bed: f32,
    pub width: f32,
}
#[derive(Clone)]
pub(super) struct Path {
    pub nodes: [Node; STEPS + 1],
    pub end: usize,
}
pub(super) struct Channels {
    pub paths: [Path; STREAMS],
    start: f32,
    step: f32,
}
impl Channels {
    fn trace(v: Summit) -> Self {
        // A breach on the crater lip supplies each channel. Search a fan
        // one contour downslope and stop at a closed basin, never climb out.
        let base = match v.form {
            Form::Caldera => 0.31,
            Form::Shield => 0.10,
            _ => 0.115,
        };
        let start = v.radius * base;
        let step = (v.radius * 0.93 - start) / STEPS as f32;
        let sample = |q: Vec2| {
            let g = v.center + q.round().as_ivec2();
            planet::site(g.x, g.y).bed
        };
        let paths = std::array::from_fn(|j| {
            let mut path = Path {
                nodes: [Node::default(); STEPS + 1],
                end: 0,
            };
            let mut angle = [0., -0.68, 0.73][j];
            let radial = |a: f32| v.flow.rotate(Vec2::from_angle(a));
            let p = radial(angle) * start;
            let width = if v.form == Form::Shield { 16. } else { 11. };
            path.nodes[0] = Node {
                p,
                bed: sample(p),
                width,
            };
            for i in 1..=STEPS {
                let r = start + step * i as f32;
                let prev = path.nodes[i - 1];
                let mut best = prev.bed;
                let mut next = None;
                for k in [0., -0.46, 0.46, -1., 1., -1.55, 1.55] {
                    let a = angle + k * step / r;
                    let p = radial(a) * r;
                    let bed = sample(p);
                    let score = bed + 0.06 * k.abs() * step;
                    if score < best && bed > crate::terrain::WATER {
                        best = score;
                        next = Some((a, p, bed));
                    }
                }
                let Some((a, p, bed)) = next else { break };
                let drop = (prev.bed - bed) / p.distance(prev.p);
                let spread = width
                    * (0.77 + 0.61 * (1. - smooth(drop)))
                    * (1. - 0.37 * i as f32 / STEPS as f32);
                path.nodes[i] = Node {
                    p,
                    bed,
                    width: spread,
                };
                path.end = i;
                angle = a;
            }
            path
        });
        Self { paths, start, step }
    }
    pub fn sample(&self, q: Vec2, front: f32) -> f32 {
        self.footprint(q, front).0
    }
    // Lava and the scorched verge share one lookup of the nearest segment.
    fn footprint(&self, q: Vec2, front: f32) -> (f32, f32) {
        let ring = (q.length() - self.start) / self.step;
        if !(-2.0..=66.).contains(&ring) {
            return (0., 0.);
        }
        let mut cover = 0f32;
        let mut burn = 0f32;
        for path in &self.paths {
            let stop = front * path.end as f32;
            let begin = (ring.floor() as i32 - 2).max(0) as usize;
            let end = ((ring.ceil() as usize + 2).min(path.end)).min(stop.ceil() as usize);
            for i in begin..end {
                let (a, b) = (path.nodes[i], path.nodes[i + 1]);
                let d = b.p - a.p;
                let t = ((q - a.p).dot(d) / d.length_squared()).clamp(0., 1.);
                if i as f32 + t > stop {
                    continue;
                }
                let width = a.width.lerp(b.width, t);
                let dist = (q - a.p - t * d).length_squared();
                if dist < (width + 6.).powi(2) {
                    let dist = dist.sqrt();
                    let arrival = (i as f32 + t) / path.end as f32;
                    let wet = smooth((front - arrival) / 0.026);
                    cover = cover.max(wet * (1. - smooth((dist / width - 0.52) / 0.48)));
                    burn = burn.max(wet * (1. - smooth((dist - width) / 6.)));
                }
            }
        }
        (cover, burn)
    }
}

// Fixed worker-local memory. Only active or recently cooled vents need
// a trace. Sampling the static rock never enters the watershed recursively.
type Entry = Option<(u64, IVec2, Channels)>;
thread_local! {
    static FLOWS:std::cell::RefCell<[Entry;2]>=const {std::cell::RefCell::new([None,None])};
}
pub(super) fn channels<T>(peak: Summit, f: impl FnOnce(&Channels) -> T) -> T {
    FLOWS.with_borrow_mut(|cache| {
        let slot = &mut cache[((peak.center.x ^ peak.center.y) & 1) as usize];
        if slot
            .as_ref()
            .is_none_or(|(s, k, _)| *s != land().0 || *k != peak.center)
        {
            *slot = Some((land().0, peak.center, Channels::trace(peak)));
        }
        f(&slot.as_ref().unwrap().2)
    })
}

pub(crate) fn apply(s: &mut planet::Site, g: IVec2, tick: u64) {
    if s.ocean || planet::original() || planet::validating_old_sites() {
        return;
    }
    let Some(v) = Summit::at(g) else {
        return;
    };
    let q = (g - v.center).as_vec2();
    if s.summit.lift > 0. {
        // Seasonal snow line and ice are held over a vegetation epoch. The
        // same step controls the collision surface and terrain mesh cache.
        let ice_tick = super::season_tick(g.y, tick);
        super::ice::update(s, g, v, ice_tick);
        let season = ice_tick / super::ice::INTERVAL * super::ice::INTERVAL;
        if season > 0 && s.climate.temp.abs() < 16. {
            let c = s.seasonal(g.x, g.y, climate::Ocean::sample(land(), season));
            s.summit.snow_bias += (c.temp - s.climate.temp) * 0.62;
        }
    }
    if q.length_squared() >= REACH * REACH {
        return;
    }
    let Some(event) = Event::at(v, tick) else {
        return;
    };
    let ash = if event.age < 19. {
        event.ash(q, air(v))
    } else {
        0.
    };
    let (lava, burn) = if s.summit.lift > 0. && event.front > 0. {
        channels(v, |paths| paths.footprint(q, event.front))
    } else {
        (0., 0.)
    };
    s.summit.ash = ash;
    s.summit.lava = lava * event.scar;
    s.summit.scorch = burn * event.scar;
    s.summit.basalt = s.summit.basalt.max(burn * event.scar);
    s.summit.melt += s.summit.ice * burn * event.hot;
    s.summit.ice *= 1. - s.summit.lava;
    s.summit.snow_bias += burn * event.hot * 22.;
}

pub fn danger(p: IVec2, clock: u64) -> Option<Vec2> {
    let v = Summit::at(p)?;
    let e = Event::at(v, clock)?;
    if e.hot <= 0. {
        return None;
    }
    let q = (p - v.center).as_vec2();
    if q.length_squared() > REACH * REACH {
        return None;
    }
    let away = q.normalize_or(v.flow);
    if e.ash(q, air(v)) > 0.34 {
        let sideways = air(v).normalize_or(v.flow).perp();
        return Some(sideways * sideways.dot(q).signum());
    }
    channels(v, |paths| {
        [away.perp(), -away.perp(), away]
            .into_iter()
            .find(|&side| paths.sample(q - side * 7., e.front) > 0.05)
    })
}

#[cfg(test)]
pub(crate) fn test_flow() -> (IVec2, IVec2, u64) {
    let v = Summit::at(Summit::locate(Form::Strato, false).unwrap()).unwrap();
    let offset = (land().hash(v.center.x, v.center.y, 9971) as f64 * YEAR as f64) as u64;
    let (_, river) = overlook(v).unwrap();
    let downwind = v.center + (air(v).normalize() * 650.).round().as_ivec2();
    (river, downwind, YEAR - offset + INTERVAL * 3 / 5)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visiting_an_active_flank_replays_the_same_scar_and_ash_fall() {
        crate::terrain::elsewhere(Some(4217));
        let v = Summit::at(Summit::locate(Form::Strato, false).unwrap()).unwrap();
        let offset = (land().hash(v.center.x, v.center.y, 9971) as f64 * YEAR as f64) as u64;
        let start = YEAR - offset;
        let tick = start + INTERVAL * 3 / 5;
        let (bank, stream) = overlook(v).unwrap();
        let sample = |p: IVec2, t| {
            let mut s = planet::site(p.x, p.y);
            apply(&mut s, p, t);
            s.summit
        };
        let flooded = sample(stream, tick);
        assert!(flooded.scorch > 0.95);
        assert_eq!(sample(stream, tick + 22 * DAY as u64).scorch, 0.);
        let live = Hazard::at(stream, tick).unwrap();
        assert!(live.heat(stream) > 0.95);
        assert_eq!(live.heat(bank), 0.);
        assert!(Hazard::at(stream, tick + DAY as u64).is_none());
        assert!(flooded.lava > 0.95 && flooded.growth() == 0.);
        assert!(danger(stream, tick).is_some());
        assert_eq!(sample(bank, tick).lava, 0.);
        assert_eq!(sample(stream, start).lava, 0.);
        assert!(changed(stream, 16, start, tick));
        assert!(!changed(stream, 16, tick, tick));
        assert_eq!(sample(stream, tick + YEAR).lava, flooded.lava);
        assert_eq!(sample(stream, tick + 22 * DAY as u64).lava, 0.);
        assert!(danger(stream, tick + DAY as u64).is_none());
        let downwind = v.center + (air(v).normalize() * 650.).round().as_ivec2();
        assert!(live.ash(downwind) > 0.4);
        assert_eq!(live.ash(v.center * 2 - downwind), 0.);
        assert!(visibility(live.ash(downwind)) < visibility(0.));
        assert!(sample(downwind, tick).ash > 0.5);
        assert_eq!(sample(downwind, tick + 4 * DAY as u64).ash, 0.);
        crate::terrain::elsewhere(None);
    }

    #[test]
    fn eruption_moves_downhill_then_cools_and_the_forest_can_return() {
        crate::terrain::elsewhere(Some(4217));
        let v = Summit::at(Summit::locate(Form::Strato, false).unwrap()).unwrap();
        let early = Event::phase(0.07, v.form);
        let eruption = Event::phase(0.72, v.form);
        let late = Event::phase(3., v.form);
        let old = Event::phase(127., v.form);
        assert!(
            early.front < eruption.front && eruption.hot > 0.5 && late.hot == 0. && old.scar == 0.
        );
        let wind = air(v);
        let q = wind.normalize() * 740.;
        assert!(
            eruption.ash(q, wind) > 0.5 && eruption.ash(-q, wind) == 0. && early.ash(q, wind) == 0.
        );
        let paths = Channels::trace(v);
        assert!(paths.paths.iter().any(|p| p.end > 18));
        for p in &paths.paths {
            for pair in p.nodes[..=p.end].windows(2) {
                assert!(pair[0].bed > pair[1].bed);
            }
            if p.end > 8 {
                let q = p.nodes[p.end / 2].p;
                assert_eq!(paths.sample(q, early.front), 0.);
                assert!(paths.sample(q, eruption.front) > 0.9);
            }
        }
        let mut s = massif::Surface {
            ash: 1.,
            ..default()
        };
        assert_eq!(s.growth(), 0.);
        s.ash = old.ash(q, wind);
        assert!(s.growth() > 0.9);
        crate::terrain::elsewhere(None);
    }
}
