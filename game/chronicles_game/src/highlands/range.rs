//! Fold belts between adjacent horns. Both sides sample the same oriented
//! ridge in metres. Its outermost spur ends inside the two owning cells.
use super::{
    massif::{CELL, Form, Summit},
    *,
};
use crate::terrain::land;

#[derive(Clone, Copy)]
struct Divide {
    origin: IVec2,
    axis: Vec2,
    length: f32,
    height: f32,
    phase: f32,
    sag: f32,
    width: f32,
}

fn delta(to: IVec2, from: IVec2) -> Vec2 {
    IVec2::new(planet::wrap(to.x - from.x), to.y - from.y).as_vec2()
}

impl Divide {
    fn between(a: Summit, b: Summit) -> Self {
        let span = delta(b.center, a.center);
        let key = |salt| land().hash(a.center.x, b.center.y, salt);
        Self {
            origin: a.center,
            axis: span.normalize(),
            length: span.length(),
            height: a.height.min(b.height),
            phase: key(9531) * std::f32::consts::TAU,
            sag: 0.43 + 0.14 * key(9532),
            width: 1490. + 590. * key(9533),
        }
    }
    fn bend(self, t: f32) -> f32 {
        // The offset plus the broadest shoulder stays below the minimum
        // distance (3400 m) from an anchor to the adjacent row of cells.
        (555. * (t * 6.3 + self.phase).sin() + 190. * (t * 15.7 - self.phase).sin())
            * smooth(t / 0.22)
            * smooth((1. - t) / 0.22)
    }
    fn saddle(self) -> IVec2 {
        self.origin
            + (self.axis * (self.length * self.sag) + self.axis.perp() * self.bend(self.sag))
                .round()
                .as_ivec2()
    }
    fn sample(self, g: IVec2) -> f32 {
        let q = delta(g, self.origin);
        let t = q.dot(self.axis) / self.length;
        if !(0.10..0.90).contains(&t) {
            return 0.;
        }
        let side = self.axis.perp_dot(q) - self.bend(t);
        let d = side.abs() / self.width;
        if d >= 1. {
            return 0.;
        }
        let broad = planet::field(g.x + g.y, g.y, 49_097, 9541) - 0.5;
        let fractured = planet::field(g.x - g.y, g.y, 185_147, 9542) - 0.5;
        let cross = (side / self.width + 0.19 * broad + 0.057 * fractured).abs();
        let foot = smooth((1. - d) / 0.44);
        let ends = smooth((t - 0.10) / 0.17) * smooth((0.90 - t) / 0.17);
        // Subsidiary summits along the divide leave a lower saddle.
        // Diagonal gullies separate the spurs on either side of the pass.
        let pass = smooth((t - self.sag).abs() / 0.15);
        let ribs = (t * 44. + side * 0.0018 + self.phase + 3.3 * broad).cos();
        let shoulder = (1. - (cross * 1.18).min(1.)).powi(2);
        let crest = (1. - smooth(cross / 0.62)) * (0.33 + 0.13 * ribs);
        let crag = (0.23 + 0.32 * pass) * (0.67 * shoulder + crest);
        let spur = 0.082 * (1. - d) * (1. + ribs) * smooth(d / 0.38);
        let relief =
            (crag + spur + (0.17 * broad + 0.087 * fractured) * (0.38 + 0.62 * pass)).max(0.);
        self.height * ends * foot * relief
    }
}

type Links = [Option<Divide>; 4];
type Entry = Option<(u64, IVec2, Links)>;
thread_local! {
    static DIVIDES:std::cell::RefCell<[Entry;16]>=const{std::cell::RefCell::new([None;16])};
}
fn links(v: Summit) -> Links {
    DIVIDES.with_borrow_mut(|cache| {
        let key = (v.center.x.div_euclid(CELL) + v.center.y.div_euclid(CELL) * 7).rem_euclid(16);
        let slot = &mut cache[key as usize];
        if let Some((seed, center, links)) = *slot
            && seed == land().0
            && center == v.center
        {
            return links;
        }
        let links = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y].map(|dir| {
            let other = Summit::at(v.center + dir * CELL)?;
            if other.form != Form::Horn {
                return None;
            }
            let (a, b) = if dir.x + dir.y > 0 {
                (v, other)
            } else {
                (other, v)
            };
            Some(Divide::between(a, b))
        });
        *slot = Some((land().0, v.center, links));
        links
    })
}

pub(crate) fn join(v: Summit, g: IVec2, bed: f32, s: &mut massif::Surface) {
    if v.form != Form::Horn || bed <= 24. {
        return;
    }
    let d = (g - v.center).as_vec2().length_squared();
    if d < (0.86 * v.radius).powi(2) {
        return;
    }
    let mut h = 0f32;
    for divide in links(v).into_iter().flatten() {
        h = h.max(divide.sample(g));
    }
    if h > 0. {
        // Blend into existing rock, preserving the cirque and summit shape.
        let fade = smooth((d.sqrt() / v.radius - 0.86) / 0.36) * smooth((bed - 24.) / 150.);
        s.lift += fade * h;
    }
}

/// Cross the low part of the divide from one valley to the other.
/// Project onto three nearby segments instead of searching a whole route.
pub(super) fn crossing(v: Summit, q: Vec2) -> Option<trail::Track> {
    let mut hit = None;
    for r in links(v).into_iter().flatten() {
        let along = q - delta(r.origin, v.center);
        if (along.dot(r.axis) - r.sag * r.length).abs() > 270. {
            continue;
        }
        let center = delta(r.saddle(), v.center);
        let across = r.axis.perp();
        let z = (q - center).dot(across);
        if z.abs() >= r.width {
            continue;
        }
        let step = r.width / 72.;
        let i = (z / step).floor() as i32;
        let point = |k: i32| {
            let x = k as f32 * step;
            let t = x / r.width;
            let bend =
                (174. * (t * 14. + r.phase).sin() + 55. * (t * 24.).sin() + 23. * (t * 41.).sin())
                    * smooth(t.abs() * 6.);
            center + across * x + r.axis * bend
        };
        let mut a = point(i - 1);
        for k in i..=i + 2 {
            let b = point(k);
            trail::Track::segment(q, a, b, &mut hit);
            a = b;
        }
    }
    hit
}

// A survey selects a real pass. No mountains are created by preview flags.
pub(super) fn locate() -> Option<IVec2> {
    let mut fallback = None;
    for i in 0..2048 {
        let x = ((land().hash(i, 0, 9551) - 0.5) * planet::WIDTH as f32) as i32;
        if x.abs() > planet::WIDTH / 2 - 3 * CELL {
            continue;
        }
        let lat = (32. + 22. * land().hash(i, 0, 9552)) * if i % 2 == 0 { 1. } else { -1. };
        let g = IVec2::new(x, planet::parallel_of(land(), lat));
        let Some(v) = Summit::at(g).filter(|v| v.form == Form::Horn) else {
            continue;
        };
        for link in links(v).into_iter().flatten() {
            let p = link.saddle();
            let s = crate::hydro::world::Epoch::default().at(p.x, p.y);
            if s.channel
                || s.site.ocean
                || s.site.water > 0.
                || s.site.summit.lift < 120.
                || s.site.summit.trail < 0.8
                || s.site.summit.ice > 0.05
            {
                continue;
            }
            fallback.get_or_insert(p);
            let peak = planet::site(v.center.x, v.center.y);
            if peak.snow() > 0.56 && s.site.climate.temp > 1. && s.site.snow() < 0.4 {
                return Some(p);
            }
        }
    }
    fallback
}
pub(super) fn camera(c: &crate::direct::Control, v: Summit, g: IVec2) -> Option<(Transform, f32)> {
    let r = links(v)
        .into_iter()
        .flatten()
        .find(|r| delta(g, r.saddle()).length_squared() < 9.)?;
    let mid = r.origin + (r.axis * r.length * 0.5).as_ivec2();
    let p = delta(mid, c.origin);
    let side = r.axis.perp() * r.length * 0.82;
    let base = planet::site(g.x, g.y).bed;
    let target = Vec3::new(p.x, base + 0.24 * r.height, p.y);
    let eye = target + Vec3::new(side.x, r.height * 0.89, side.y);
    Some((
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
        0.89,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_pass_is_continuous_and_has_two_valley_flanks() {
        crate::terrain::elsewhere(Some(4217));
        let p = locate().expect("a highland pass");
        assert!(planet::site(p.x, p.y).summit.trail > 0.8);
        let v = Summit::at(p).unwrap();
        let r = links(v)
            .into_iter()
            .flatten()
            .find(|r| r.saddle() == p)
            .unwrap();
        assert!(r.sample(p) > 120.);
        for sign in [-1., 1.] {
            let floor = p + (r.axis.perp() * sign * (r.width + 15.)).round().as_ivec2();
            assert_eq!(r.sample(floor), 0.);
        }
        let mut previous = p;
        let mut crossed = false;
        for i in -150..=150 {
            let g = p + (r.axis * (i as f32 * 8.)).round().as_ivec2();
            let Some(peak) = Summit::at(g) else {
                panic!("missing divide endpoint")
            };
            let mut s = massif::Surface::default();
            join(peak, g, 800., &mut s);
            assert!((r.sample(g) - s.lift).abs() < 0.01);
            if i > -150 && Summit::at(previous).unwrap().center != peak.center {
                crossed = true;
                assert!((r.sample(g) - r.sample(previous)).abs() < 50.);
            }
            previous = g;
        }
        assert!(crossed);
        let west = planet::site(p.x, p.y);
        let east = planet::site(p.x + planet::WIDTH, p.y);
        assert_eq!(west.bed, east.bed);
        crate::terrain::elsewhere(None);
    }
}
