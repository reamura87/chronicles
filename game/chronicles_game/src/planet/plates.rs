//! The continents of a new world. Every seed throws its own: how many there
//! are, how they are strung out, where they broke and folded, and which seas
//! have chains of islands in them. Shapes are laid out in degrees, so that a
//! map shows them as they are, whatever latitude the player begins at.
use super::{WIDTH, continents::Globe, wrap};
use crate::{
    realm::Belt,
    terrain::{Region, smooth},
};
use bevy::math::{IVec2, Vec2};
use chronicles_mind::{culture::CultureKey, standing::Standing};
use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

/// Metres in a degree along the equator.
const DEGREE: f64 = WIDTH as f64 / 360.;
/// Every continent has at least this many places.
pub(crate) const FEWEST: usize = 104;

struct Mass {
    /// Longitude, latitude and how far the land goes round it, in degrees.
    nodes: Vec<(Vec2, f32)>,
    /// Where it folded up.
    ranges: Vec<Vec<Vec2>>,
}

pub(crate) struct City {
    /// About where it lies, in metres.
    pub at: IVec2,
    pub standing: Standing,
    pub belt: Belt,
    pub culture: CultureKey,
    pub name: String,
    pub continent: usize,
}

pub(crate) struct Plates {
    region: Region,
    masses: Vec<Mass>,
    arcs: Vec<Vec<Vec2>>,
    /// From which latitude on there is ice instead of a sea, south and north.
    caps: [f32; 2],
    /// The longitude of the place where a world begins.
    pub shift: f64,
    cities: OnceLock<Vec<City>>,
    /// Which of them lies about a square of the world.
    squares: OnceLock<BTreeMap<(i32, i32), usize>>,
}

/// What the plates say about a place before anything local is added.
#[derive(Clone, Copy, Default)]
pub(super) struct Crust {
    /// Below nought is sea; it grows by one in about twelve degrees.
    pub shelf: f32,
    pub fold: f32,
    pub arc: f32,
    pub mass: usize,
}

fn east(a: f32, b: f32) -> f32 {
    (a - b + 540.).rem_euclid(360.) - 180.
}

/// How far, and how far along, a point is from a line; the earth is round.
fn to_line(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let q = Vec2::new(east(p.x, a.x), p.y - a.y);
    let d = Vec2::new(east(b.x, a.x), b.y - a.y);
    let t = (q.dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
    (q.distance(d * t), t)
}

impl Mass {
    fn shelf(&self, p: Vec2) -> f32 {
        let (first, r) = self.nodes[0];
        let mut best = (r - to_line(p, first, first).0) / 12.;
        for w in self.nodes.windows(2) {
            let (d, t) = to_line(p, w[0].0, w[1].0);
            best = best.max((w[0].1 + (w[1].1 - w[0].1) * t - d) / 12.);
        }
        best
    }
}

static ALL: OnceLock<RwLock<BTreeMap<u64, &'static Plates>>> = OnceLock::new();

/// The plates of a world. They are small, and there are few worlds in a day,
/// so they are never thrown away and a sampler can be copied freely.
pub(super) fn of(region: Region, coast: [f32; 2]) -> Option<&'static Plates> {
    let belt = crate::realm::read(region.0)?.belt;
    if !crate::realm::folded(region.0) {
        return None;
    }
    let all = ALL.get_or_init(RwLock::default);
    let known = all
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&region.0)
        .copied();
    Some(known.unwrap_or_else(|| {
        let made = Plates::new(region, coast, belt);
        let mut all = all
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *all.entry(region.0)
            .or_insert_with(|| Box::leak(Box::new(made)))
    }))
}

impl Plates {
    // A seed being typed is a draft. Drop its plates with the render job
    // instead of retaining each prefix in the permanent gameplay cache.
    pub(super) fn draft(region: Region, coast: [f32; 2]) -> Option<Self> {
        let belt = crate::realm::read(region.0)?.belt;
        crate::realm::folded(region.0).then(|| Self::new(region, coast, belt))
    }

    fn new(region: Region, coast: [f32; 2], belt: Belt) -> Self {
        let roll = |a: usize, b: usize, k: u64| region.hash(a as i32, b as i32, 0xD0_0000 + k);
        // How the world broke: like ours, in many pieces, two halves with
        // something between them, or one great land.
        let sizes: &[f32] = match (roll(0, 0, 1) * 5.) as usize {
            0 => &[19., 17., 16., 14., 13., 11., 9.],
            1 => &[16., 15., 14., 14., 13., 12., 11., 10., 9.],
            2 => &[25., 23., 13., 12., 10.],
            3 => &[28., 16., 14., 12., 10., 9.],
            _ => &[22., 19., 16., 14., 12., 10.],
        };
        let mut masses: Vec<Mass> = Vec::new();
        for (i, &size) in sizes.iter().enumerate() {
            let mut best: Option<(f32, Mass)> = None;
            for t in 0..64 {
                let of = |b: usize| roll(i * 64 + t, b, 2);
                let r = size * (0.86 + 0.28 * of(0));
                let mut p = Vec2::new(of(1) * 360. - 180., (of(2) - 0.5) * 2. * (58. - r * 0.8));
                let mut turn = of(3) * std::f32::consts::TAU;
                let curl = (of(4) - 0.5) * 1.5;
                let count = 3 + (of(5) * 3.99) as usize;
                let mut nodes = Vec::new();
                for k in 0..count {
                    // Thick shoulders, narrow necks and a tail.
                    let thick = [1., 0.72, 1.08, 0.60, 0.86, 0.5][(k + i) % 6];
                    let own = r * thick * (0.80 + 0.40 * of(10 + k));
                    nodes.push((p, own));
                    turn += curl + (of(20 + k) - 0.5) * 1.3;
                    p += Vec2::from_angle(turn) * r * (0.95 + 0.6 * of(30 + k));
                    // Land that runs into the ice turns back.
                    let edge = 66. - own * 0.7;
                    if p.y.abs() > edge {
                        p.y = p.y.clamp(-edge, edge);
                        turn = -turn;
                    }
                }
                let gap = masses
                    .iter()
                    .flat_map(|m| &m.nodes)
                    .flat_map(|(q, s)| {
                        nodes
                            .iter()
                            .map(move |(p, r)| to_line(*p, *q, *q).0 - r - s)
                    })
                    .fold(60., f32::min);
                // Enough sea between them, but some come close.
                let good = gap.min(5. + 5. * of(6)) + of(7);
                if best.as_ref().is_none_or(|b| good > b.0) {
                    let ranges = fold(&nodes, &of);
                    best = Some((good, Mass { nodes, ranges }));
                }
            }
            if let Some((gap, m)) = best
                && (gap > 1.5 || masses.len() < 4)
            {
                masses.push(m);
            }
        }
        let arcs = (0..3 + (roll(1, 0, 1) * 4.) as usize)
            .map(|i| {
                let of = |b: usize| roll(900 + i, b, 3);
                let mid = Vec2::new(of(0) * 360. - 180., (of(1) - 0.5) * 100.);
                let (r, from) = (11. + 21. * of(2), of(3) * std::f32::consts::TAU);
                let long = 1.1 + 1.7 * of(4);
                (0..=10)
                    .map(|k| mid + Vec2::from_angle(from + long * k as f32 / 10.) * r)
                    .filter(|p| p.y.abs() < 72.)
                    .collect::<Vec<_>>()
            })
            .filter(|a| a.len() > 1)
            .collect();
        let cap = |k: usize| {
            if roll(2, k, 1) < 0.22 {
                90.
            } else {
                77. + 7. * roll(3, k, 1)
            }
        };
        let mut p = Self {
            region,
            masses,
            arcs,
            caps: [cap(0), cap(1)],
            shift: 0.,
            cities: OnceLock::new(),
            squares: OnceLock::new(),
        };
        p.shift = p.begin(Vec2::from(coast), belt);
        p
    }

    /// Find the coast that looks the way the land of the start does, below
    /// the sky that was asked for.
    fn begin(&self, coast: Vec2, belt: Belt) -> f64 {
        let globe = Globe::bare(self.region);
        let (lat, warm, wet) = belt.sky();
        let at = |lon: f32, lat: f32| self.crust(&globe, f64::from(lon), lat).shelf;
        let lons: Vec<i32> = (0..1440).collect();
        let shelf: Vec<f32> = lons
            .iter()
            .map(|k| at(*k as f32 * 0.25 - 180., lat))
            .collect();
        let mut best = (f32::MIN, 0.);
        for k in 0..1440 {
            if (shelf[k] < 0.) == (shelf[(k + 1) % 1440] < 0.) {
                continue;
            }
            let lon = k as f32 * 0.25 - 179.875;
            // Out to sea is where the shelf falls; the south is at the bottom.
            let down = Vec2::new(
                at(lon - 1.2, lat) - at(lon + 1.2, lat),
                at(lon, lat + 1.2) - at(lon, lat - 1.2),
            )
            .normalize_or_zero();
            // A long coast of a great land, not some island.
            let behind = at(lon - 7. * down.x, lat + 7. * down.y);
            let (temp, rain) = self.sky(Vec2::new(lon, lat), at(lon, lat), 0.);
            let good = 1.6 * down.dot(coast) + behind.clamp(0., 0.5) * 2.
                - 1.5 * (rain - wet).abs()
                - 0.03 * (temp - warm).abs();
            if good > best.0 {
                best = (good, lon);
            }
        }
        f64::from(best.1)
    }

    /// Longitude and latitude in degrees.
    pub(super) fn crust(&self, g: &Globe, lon: f64, lat: f32) -> Crust {
        let (u, v) = (
            lon * DEGREE + 8_172_351.,
            -f64::from(lat) * DEGREE - 4_258_913.,
        );
        // Every other swell runs aslant, or coasts would follow the grid the
        // noise is laid on.
        let f = |n: i32, k: u64| match k % 3 {
            0 => g.field(u, v, n, k),
            1 => g.field(u + v, v, n, k),
            _ => g.field(u - v, v, n, k),
        };
        // Coasts bend at every scale, and so do the mountains behind them.
        let p = Vec2::new(
            lon as f32 + 9.5 * f(9, 2001) + 3.2 * f(31, 2002) + 1.1 * f(101, 2003),
            lat + 8.0 * f(10, 2004) + 3.0 * f(33, 2005) + 1.0 * f(97, 2006),
        );
        let mut out = Crust {
            shelf: -1.6,
            ..Default::default()
        };
        for (k, m) in self.masses.iter().enumerate() {
            let s = m.shelf(p);
            if s > out.shelf {
                (out.shelf, out.mass) = (s, k);
            }
        }
        let rough = 0.40 * f(15, 2010)
            + 0.27 * f(37, 2011)
            + 0.13 * f(83, 2012)
            + 0.075 * f(191, 2013)
            + 0.041 * f(433, 2014)
            + 0.021 * f(1069, 2015)
            + 0.010 * f(2749, 2016);
        // Deep inside a continent the same swells make lakes and basins
        // only where they are at their lowest.
        out.shelf = out.shelf.min(0.95) + rough * (1.2 - 0.35 * smooth(out.shelf / 0.9));
        if let Some(m) = self.masses.get(out.mass) {
            for r in &m.ranges {
                let d = r
                    .windows(2)
                    .map(|w| to_line(p, w[0], w[1]).0)
                    .fold(99., f32::min);
                let wide = 3.3 + 1.5 * f(29, 2020);
                out.fold = out.fold.max(smooth(1. - d / wide));
            }
            out.fold *= smooth((f(23, 2021) + 0.62) * 1.9);
        }
        if out.shelf < 0.05 {
            for a in &self.arcs {
                let d = a
                    .windows(2)
                    .map(|w| to_line(p, w[0], w[1]).0)
                    .fold(99., f32::min);
                out.arc = out.arc.max(smooth(1. - d / 2.6));
            }
            // Bits of the shelf stand out of the sea before a coast as well.
            let near = smooth(1. - (out.shelf + 0.13).abs() / 0.12);
            let bits = 0.44 * f(131, 2030) + 0.32 * f(311, 2031) + 0.22 * f(877, 2032);
            let isle = out.arc * (1.15 * bits + 0.35 * f(67, 2033) - 0.03);
            out.arc *= smooth(isle * 20.);
            out.shelf = out
                .shelf
                .max(if out.arc > 0. { isle.min(0.14) } else { -9. })
                .max(out.shelf + near * (bits - 0.10).max(0.) * 0.9);
        }
        let ice = lat.abs() - self.caps[usize::from(lat > 0.)];
        out.shelf = out
            .shelf
            .max((ice + 11. * f(7, 2040) + 6. * f(23, 2041) + 3. * f(71, 2042)) / 9.);
        out
    }

    /// Whether there is land about there, without its bays.
    fn broad(&self, p: Vec2) -> f32 {
        let s = self.masses.iter().map(|m| m.shelf(p));
        smooth(s.fold(-1., f32::max) * 2.2 + 0.5)
    }

    /// Mean warmth at sea level in degrees and water from nought to one. The
    /// sun decides on the first, and the winds between the seas and the
    /// mountains on the second.
    pub(super) fn sky(&self, p: Vec2, shelf: f32, fold: f32) -> (f32, f32) {
        let lat = p.y.abs();
        let band = |mid: f32, wide: f32| smooth(1. - (lat - mid).abs() / wide);
        let temp = 27.4 - 0.0068 * lat * lat;
        // Trade winds come from the east, the winds farther north from the
        // west. The side they come from is wet, the other side is dry.
        let (west, sea) = (self.broad(p - Vec2::X * 8.), self.broad(p + Vec2::X * 8.));
        let trade = 1. - 2. * smooth((lat - 29.) / 9.);
        let lee = (sea - west) * trade;
        let rain = 0.50 + 0.37 * band(0., 17.) - 0.43 * band(25., 14.) + 0.13 * band(51., 17.)
            - 0.21 * lee * smooth((lat - 6.) / 9.) * smooth((74. - lat) / 14.)
            - 0.20 * smooth((shelf - 0.14) / 0.75) * smooth((lat - 7.) / 12.)
            + 0.10 * smooth(1. - shelf.abs() / 0.09)
            + 0.10 * fold;
        (temp, rain)
    }

    pub(super) fn place(&self, x: i32, lat: f32) -> (f64, Vec2) {
        let lon = f64::from(wrap(x)) / DEGREE + self.shift;
        let lon = (lon + 540.).rem_euclid(360.) - 180.;
        (lon, Vec2::new(lon as f32, lat))
    }

    #[cfg(test)]
    pub(crate) fn continents(&self) -> usize {
        self.masses.len()
    }

    /// Every place people live in, continent by continent. They are found
    /// once, when somebody first asks.
    pub(crate) fn cities(&self) -> &[City] {
        self.cities.get_or_init(|| {
            let ids: Vec<usize> = (0..self.masses.len()).collect();
            let mut out: Vec<City> = ids.iter().flat_map(|&k| self.settle(k)).collect();
            // The place where the world begins is there already.
            out.retain(|c| c.at.as_vec2().length() > 12_000.);
            out
        })
    }

    /// The place whose land one is on, or almost.
    pub(crate) fn about(&self, g: IVec2) -> Option<usize> {
        const WIDE: i32 = 4096;
        // A place, the fields round it, and how far it may be off the map.
        const NEAR: i32 = 3000;
        let squares = self.squares.get_or_init(|| {
            let mut all = BTreeMap::new();
            for (k, c) in self.cities().iter().enumerate() {
                for i in (c.at.x - NEAR).div_euclid(WIDE)..=(c.at.x + NEAR).div_euclid(WIDE) {
                    for j in (c.at.y - NEAR).div_euclid(WIDE)..=(c.at.y + NEAR).div_euclid(WIDE) {
                        all.entry((wrap(i * WIDE).div_euclid(WIDE), j)).or_insert(k);
                    }
                }
            }
            all
        });
        let g = IVec2::new(wrap(g.x), g.y);
        squares
            .get(&(g.x.div_euclid(WIDE), g.y.div_euclid(WIDE)))
            .copied()
    }

    fn settle(&self, k: usize) -> Vec<City> {
        let g = Globe::new(self.region);
        let m = &self.masses[k];
        let roll = |a: i32, b: u64| self.region.hash(a, k as i32, 0xD1_0000 + b);
        let area: f32 = m.nodes.iter().map(|n| n.1 * n.1 * 2.2).sum();
        let count = ((area / 7.) as usize).clamp(FEWEST + 6, 320);
        let mut found: Vec<(Vec2, IVec2, super::continents::Province)> = Vec::new();
        let mut apart = 3.4_f32;
        let mut missed = 0;
        for t in 0..60_000 {
            if found.len() == count {
                break;
            }
            let (mid, r) = m.nodes[(roll(t, 0) * m.nodes.len() as f32) as usize % m.nodes.len()];
            let off = Vec2::new(roll(t, 1) - 0.5, roll(t, 2) - 0.5) * 2.9 * r;
            let p = Vec2::new(east(mid.x + off.x, 0.), mid.y + off.y);
            // People came to the coasts first, but went everywhere.
            missed += 1;
            if missed > 24 {
                missed = 0;
                apart *= 0.95;
            }
            let near = |q: &(Vec2, IVec2, _)| to_line(p, q.0, q.0).0 < apart;
            if p.y.abs() > 71. || found.iter().any(near) {
                continue;
            }
            let at = IVec2::new(
                wrap(((f64::from(p.x) - self.shift) * DEGREE) as i32),
                super::parallel_of(self.region, p.y),
            );
            let here = g.province(at.x, at.y);
            let lives = here.bed > 6.
                && here.bed < 1500.
                && here.temp - 0.0058 * here.bed > -6.
                && here.mass == k as u8
                && roll(t, 3) < 0.25 + 1.5 * here.rain;
            if lives {
                missed = 0;
                found.push((p, at, here));
            }
        }
        // The best land feeds the greatest places.
        let mut order: Vec<usize> = (0..found.len()).collect();
        let worth = |i: &usize| {
            let p = &found[*i].2;
            let mild = 1. - ((p.temp - 15.).abs() / 22.).min(1.);
            let coast = smooth(1. - p.bed / 160.);
            mild + p.rain.min(0.6) + 0.5 * coast + 1.1 * roll(*i as i32, 4)
        };
        order.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        let n = found.len() as f32;
        order
            .into_iter()
            .enumerate()
            .map(|(rank, i)| {
                let (_, at, p) = found[i];
                let share = rank as f32 / n;
                let standing = match share {
                    s if s < 0.015 => Standing::Capital,
                    s if s < 0.07 => Standing::City,
                    s if s < 0.20 => Standing::LargeTown,
                    s if s < 0.44 => Standing::Town,
                    s if s < 0.74 => Standing::Village,
                    _ => Standing::Hamlet,
                };
                let belt = Belt::of(p.temp, p.rain);
                let culture = people(&p);
                City {
                    at,
                    standing,
                    belt,
                    culture,
                    name: name(culture, |b| roll(i as i32, 10 + b)),
                    continent: k,
                }
            })
            .collect()
    }
}

/// Mountains along one side of a land, and across it where two lands met.
fn fold(nodes: &[(Vec2, f32)], of: &impl Fn(usize) -> f32) -> Vec<Vec<Vec2>> {
    let side = if of(40) < 0.5 { 1. } else { -1. };
    let along = |k: usize| {
        let (a, b) = (
            nodes[k.saturating_sub(1)].0,
            nodes[(k + 1).min(nodes.len() - 1)].0,
        );
        Vec2::new(east(b.x, a.x), b.y - a.y).normalize_or(Vec2::X)
    };
    let coast = (0..nodes.len())
        .map(|k| {
            let (p, r) = nodes[k];
            p + along(k).perp() * side * r * (0.42 + 0.34 * of(41 + k))
        })
        .collect();
    let mut out = vec![coast];
    if nodes.len() > 3 {
        let k = 1 + (of(50) * (nodes.len() - 2) as f32) as usize;
        let (p, r) = nodes[k];
        let d = (along(k).perp() * side + along(k) * (of(51) - 0.5) * 1.6).normalize();
        out.push(vec![
            p + d * r * 0.5,
            p + along(k) * r * 0.2 * (of(52) - 0.5),
            p - d * r * 0.95,
        ]);
    }
    out
}

/// People become what the land lets them be.
pub(super) fn people(p: &super::continents::Province) -> CultureKey {
    if p.temp - 0.0058 * p.bed.max(0.) < 4. {
        CultureKey::NorthernMist
    } else if p.bed > 620. || p.fold > 0.55 {
        CultureKey::FirePeak
    } else if p.rain < 0.40 {
        CultureKey::WindPlains
    } else if p.islands > 0.3 || p.shelf < 0.05 {
        CultureKey::BlueWave
    } else if p.temp > 21. {
        CultureKey::JungleRoots
    } else {
        CultureKey::RiverCurrent
    }
}

fn name(culture: CultureKey, roll: impl Fn(u64) -> f32) -> String {
    type Parts = &'static [&'static str];
    let (a, b): (Parts, Parts) = match culture {
        CultureKey::NorthernMist => (
            &[
                "Frost", "Skar", "Bjorn", "Hel", "Vinter", "Nord", "Ulf", "Grim", "Isen", "Ravn",
                "Hrim", "Tor",
            ],
            &["heim", "vik", "gard", "dal", "by", "holm", "nes", "fell"],
        ),
        CultureKey::FirePeak => (
            &[
                "Stein", "Drachen", "Eisen", "Hoch", "Adler", "Falken", "Silber", "Kupfer",
                "Schwarz", "Berg", "Gold", "Wolfs",
            ],
            &["burg", "fels", "stein", "berg", "tal", "au", "horn", "eck"],
        ),
        CultureKey::WindPlains => (
            &[
                "Alca", "Villa", "Monte", "Cas", "Torre", "Sala", "Val", "Mira", "Arga", "Cara",
                "Llano", "Zara",
            ],
            &["mar", "dor", "seca", "vento", "nera", "manca", "bán", "lon"],
        ),
        CultureKey::BlueWave => (
            &[
                "Porto", "Mar", "Cala", "San ", "Riva", "Cor", "Pel", "Syra", "Ner", "Lagu",
                "Argo", "Tala",
            ],
            &[
                "nova", "vello", "sina", "mare", "tona", "lido", "ssos", "bella",
            ],
        ),
        CultureKey::JungleRoots => (
            &[
                "Verd", "Selva", "Lian", "Ambra", "Bel", "Fior", "Mont", "Clair", "Roch", "Aven",
                "Sylv", "Orch",
            ],
            &[
                "eaux", "ière", "ance", "mont", "ville", "ois", "elle", "and",
            ],
        ),
        CultureKey::RiverCurrent => (
            &[
                "Ash", "Wil", "Ox", "Stan", "Elm", "Brad", "Lang", "Kings", "Mill", "Hart",
                "White", "Thorn",
            ],
            &[
                "ford", "ton", "bury", "wick", "bridge", "ham", "field", "mere",
            ],
        ),
    };
    let of = |l: Parts, k: u64| l[(roll(k) * l.len() as f32) as usize % l.len()];
    format!("{}{}", of(a, 0), of(b, 1))
}
