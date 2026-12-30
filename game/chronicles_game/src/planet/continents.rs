//! A periodic continental shelf, island arcs and mountain belts in metres.
//! Everything is queried by absolute coordinates, including the atlas.
use super::{WIDTH, latitude_in, plates, wrap};
use crate::terrain::{Region, smooth};
use bevy::utils::default;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(crate) struct Globe {
    pub region: Region,
    // Outward normal of the estuary in the detailed starting watershed.
    pub coast: [f32; 2],
    shore: f32,
    pub plates: Option<&'static plates::Plates>,
}

#[derive(Clone, Copy)]
pub(crate) struct Province {
    pub bed: f32,
    pub temp: f32,
    pub rain: f32,
    pub islands: f32,
    /// Below nought is sea.
    pub shelf: f32,
    /// How much the land is folded up into mountains.
    pub fold: f32,
    /// Which continent it is on, where a world has any.
    pub mass: u8,
}

impl Province {
    /// In worlds from before the continents drifted.
    pub const NOWHERE: u8 = u8::MAX;
}

impl Default for Province {
    fn default() -> Self {
        Self {
            bed: 0.,
            temp: 0.,
            rain: 0.,
            islands: 0.,
            shelf: 0.,
            fold: 0.,
            mass: Self::NOWHERE,
        }
    }
}

impl Province {
    fn mix(self, b: Self, t: f32) -> Self {
        Self {
            bed: self.bed + (b.bed - self.bed) * t,
            temp: self.temp + (b.temp - self.temp) * t,
            rain: self.rain + (b.rain - self.rain) * t,
            islands: self.islands + (b.islands - self.islands) * t,
            shelf: self.shelf + (b.shelf - self.shelf) * t,
            fold: self.fold + (b.fold - self.fold) * t,
            mass: self.mass,
        }
    }
}

fn band(t: f32, center: f32, width: f32) -> f32 {
    smooth(1. - (t - center).abs() / width)
}

impl Globe {
    pub(crate) fn new(region: Region) -> Self {
        let bare = Self::bare(region);
        Self {
            plates: plates::of(region, bare.coast),
            ..bare
        }
    }

    /// Without its continents: enough to measure the noise they are made of.
    pub(super) fn bare(region: Region) -> Self {
        if region.is_classic() {
            return Self {
                region,
                coast: [0., 1.],
                shore: 106.,
                plates: None,
            };
        }
        let g = region.geo();
        Self {
            region,
            coast: g.coast_dir.to_array(),
            shore: g.coast_dist,
            plates: None,
        }
    }

    // Periodic gradient noise. f64 keeps metres distinct at the date line.
    pub(super) fn field(&self, x: f64, z: f64, n: i32, salt: u64) -> f32 {
        let scale = f64::from(n) / f64::from(WIDTH);
        let u = x * scale;
        let v = z * scale;
        let i = u.floor() as i32;
        let j = v.floor() as i32;
        let a = (u - u.floor()) as f32;
        let b = (v - v.floor()) as f32;
        let dot = |dx: i32, dz: i32| {
            let k = (self.region.hash((i + dx).rem_euclid(n), j + dz, salt) * 8.) as usize;
            let [gx, gz] = [
                [1., 0.],
                [-1., 0.],
                [0., 1.],
                [0., -1.],
                [
                    std::f32::consts::FRAC_1_SQRT_2,
                    std::f32::consts::FRAC_1_SQRT_2,
                ],
                [
                    -std::f32::consts::FRAC_1_SQRT_2,
                    std::f32::consts::FRAC_1_SQRT_2,
                ],
                [
                    std::f32::consts::FRAC_1_SQRT_2,
                    -std::f32::consts::FRAC_1_SQRT_2,
                ],
                [
                    -std::f32::consts::FRAC_1_SQRT_2,
                    -std::f32::consts::FRAC_1_SQRT_2,
                ],
            ][k];
            gx * (a - dx as f32) + gz * (b - dz as f32)
        };
        let (s, t) = (smooth(a), smooth(b));
        let row = |dz| dot(0, dz) * (1. - s) + dot(1, dz) * s;
        1.8 * (row(0) * (1. - t) + row(1) * t)
    }

    pub(crate) fn province(&self, x: i32, z: i32) -> Province {
        self.province_on(self.plates, x, z)
    }

    pub(super) fn province_on(&self, plates: Option<&plates::Plates>, x: i32, z: i32) -> Province {
        let x = wrap(x);
        if let Some(p) = plates {
            return self.folded(p, x, z);
        }
        let lat = latitude_in(self.region, z).abs();
        let (u, v) = (f64::from(x), f64::from(z));
        let f = |n, k| self.field(u + 8172351., v - 4258913., n, k);
        let wx = u
            + 3214786.
            + f64::from(810000. * f(12, 1901) + 144000. * f(57, 1902) + 18700. * f(393, 1903));
        let wz = v - 2758233.
            + f64::from(782000. * f(13, 1904) + 152000. * f(59, 1905) + 19900. * f(384, 1906));
        let w = |n, k| self.field(wx, wz, n, k);
        let inland = 0.78 * w(6, 1911)
            + 0.52 * w(11, 1912)
            + 0.29 * w(27, 1913)
            + 0.146 * w(67, 1914)
            + 0.085 * w(157, 1915)
            + 0.042 * w(433, 1916)
            + 0.019 * w(1069, 1917)
            + 0.009 * w(2749, 1918)
            - 0.137;
        let trench = w(24, 1940).abs();
        let arc = smooth((0.135 - trench) * 9.0) * smooth((-inland - 0.025) * 8.);
        let volcanic = arc
            * (0.29
                + 0.38 * w(113, 1941)
                + 0.3 * w(387, 1942)
                + 0.2 * w(980, 1943)
                + 0.105 * w(2621, 1944));
        let mut shelf = inland + volcanic;
        // Preserve the estuary's outlet and connect its inland side to a
        // continent, instead of forcing a moat around the editable tiles.
        let (a, b) = (x as f32, z as f32);
        let r = a.hypot(b);
        let seaward = a * self.coast[0] + b * self.coast[1];
        let estuary = self.shore - seaward
            + 0.31 * r.min(500000.) * w(22, 1950)
            + 0.19 * r.min(80000.) * w(161, 1951)
            + 0.19 * r.min(16000.) * w(1047, 1952)
            + 0.12 * r.min(2000.) * w(6751, 1953);
        let margin = smooth((r - 410000.) / 1150000.);
        shelf = (estuary / 1250000.).clamp(-0.64, 0.72) * (1. - margin) + shelf * margin;
        // Narrower overlapping ridges follow the same long fold axis.
        let fold = w(25, 1920) + 0.28 * w(77, 1921) + 0.08 * w(270, 1922);
        let belts = (1. - smooth(fold.abs() / 0.38)) * smooth((w(13, 1923) + 0.35) * 1.7);
        let crest = 1.
            - (w(323, 1924) + 0.4 * w(899, 1925) + 0.16 * w(2111, 1926))
                .abs()
                .min(1.);
        let peaks = belts * (1300. + 2450. * crest * crest + 860. * w(151, 1927));
        let plateau = 440. + 1120. * shelf.max(0.) + 380. * w(79, 1928) + 165. * w(324, 1929);
        let land =
            (plateau + peaks).max(70.) * smooth(shelf / 0.11) + shelf.clamp(0., 0.09) * 1520.;
        let bottom = -(smooth(-shelf / 0.35) * 3850. + (-shelf).clamp(0., 0.1) * 1390.);
        // Foothills above the starting river lead into a real walkable
        // watershed. Distance and tangent are in metres, not chunk numbers.
        let along = b * self.coast[0] - a * self.coast[1];
        let front = estuary - 1960. - 430. * (along / 716.).sin() - 510. * w(9132, 1954);
        let spine = band(front, 0., 1590.);
        let realm = crate::realm::read(self.region.0);
        let local = if estuary > 0. && realm.is_some() {
            // Open lowland first, then wooded hills, and the high mountains
            // behind them, far enough away to be seen whole.
            let hills = band(front - 1300., 0., 1700.);
            let bend = 900. * (along / 2300.).sin() + 1500. * w(9132, 1958);
            let range = band(estuary - 7300. - bend, 0., 3900.);
            let ridge = 1. - (w(34812, 1957).abs() * 1.5).min(1.);
            let spurs = 1. - (w(74109, 1959).abs() * 1.6).min(1.);
            estuary.min(4800.) * 0.014
                + smooth((estuary - 250.) / 2100.) * (26. + 30. * w(15101, 1955))
                + hills * (150. + 90. * w(10831, 1956) + 90. * ridge)
                + range * (700. + 420. * w(10831, 1956) + 900. * ridge * ridge + 330. * spurs)
        } else if estuary > 0. {
            estuary.min(4800.) * 0.031
                + smooth(estuary / 680.)
                    * (50.
                        + 45. * w(15101, 1955)
                        + spine
                            * (308. + 142. * w(10831, 1956) + 127. * (1. - w(34812, 1957).abs())))
        } else {
            (0.095 * estuary).max(-580.)
        };
        let k = smooth((r - 5000.) / 28000.);
        let bed = local + (land + bottom - local) * k;
        let rainbelt = lat + 3.8 * f(9, 1961) + 1.4 * f(23, 1962);
        let air = 30. - 51. * (lat / 90.).powf(1.51) + 4.8 * f(9, 1963) + 2. * f(25, 1964);
        let moisture = 0.52 + 0.34 * band(rainbelt, 0., 17.) - 0.43 * band(rainbelt, 26., 15.)
            + 0.12 * band(rainbelt, 49., 17.)
            + 0.28 * f(14, 1965)
            + 0.16 * f(33, 1966)
            - 0.19 * smooth(shelf / 0.55)
            + 0.12 * band(shelf, 0., 0.10);
        // A world starts under the sky it was begun with.
        let near = realm.map_or(0., |_| 1. - smooth((r - 9000.) / 380000.));
        let (_, warm, wet) = realm.map_or((0., air, moisture), |r| r.belt.sky());
        Province {
            bed,
            temp: air + (warm - air) * near,
            rain: (moisture + (wet - moisture) * near).clamp(0., 1.),
            islands: arc * margin,
            shelf,
            ..default()
        }
    }

    /// The same on continents that drifted, broke and folded.
    fn folded(&self, plates: &plates::Plates, x: i32, z: i32) -> Province {
        let lat = latitude_in(self.region, z);
        let (lon, at) = plates.place(x, lat);
        let crust = plates.crust(self, lon, lat);
        let (u, v) = (f64::from(x) + 11_387_137., f64::from(z) - 7_016_699.);
        let f = |n, k| self.field(u, v, n, k);
        // Valleys bend, and so do the crests between them.
        let wu = u + f64::from(21_000. * f(393, 1903) + 2600. * f(3907, 1907));
        let wv = v + f64::from(21_000. * f(384, 1906) + 2600. * f(3863, 1908));
        let w = |n, k| self.field(wu, wv, n, k);
        let ridge = |n, k| 1. - (w(n, k).abs() * 1.55).min(1.);

        // The land of the start keeps its own coast, which was sought where
        // the continent has one that looks the same way.
        let (a, b) = (x as f32, z as f32);
        let r = a.hypot(b);
        let seaward = a * self.coast[0] + b * self.coast[1];
        let estuary = self.shore - seaward
            + 0.22 * r.min(120000.) * w(161, 1951)
            + 0.19 * r.min(16000.) * w(1047, 1952)
            + 0.12 * r.min(2000.) * w(6751, 1953);
        let margin = smooth((r - 40000.) / 420000.);
        let shelf = (estuary / 1250000.).clamp(-0.4, 0.4) * (1. - margin) + crust.shelf * margin;
        let fold = crust.fold * smooth((r - 60000.) / 400000.);

        let dry = shelf.max(0.);
        let high = smooth((w(41, 1931) - 0.12) * 2.6) * smooth(dry / 0.28);
        let plains = 34.
            + 210. * smooth(dry / 0.8)
            + 560. * high
            + 46. * w(324, 1929)
            + 90. * ridge(1409, 1932) * smooth((w(119, 1933) + 0.2) * 1.6);
        // Ranges are whole landscapes: high crests, spurs off them, and
        // valleys between the spurs wide enough to walk up in.
        let crest = (0.62 * ridge(323, 1924) + 0.38 * ridge(899, 1925)).powi(2);
        let peaks = fold
            * (620.
                + 2650. * crest
                + 620. * w(151, 1927)
                + (0.35 + 0.65 * crest) * (760. * ridge(3511, 1934) - 290.)
                + 330. * ridge(9067, 1935)
                - 110.);
        let cones = crust.arc * margin * 900. * ridge(1201, 1936).powi(3);
        let land =
            (plains + peaks + cones).max(9.) * smooth(shelf / 0.035) + shelf.clamp(0., 0.05) * 900.;
        let bottom = -(smooth(-shelf / 0.33) * 3900. + (-shelf).clamp(0., 0.1) * 1390.);

        let along = b * self.coast[0] - a * self.coast[1];
        let local = if estuary > 0. {
            let front = estuary - 1960. - 430. * (along / 716.).sin() - 510. * w(9132, 1954);
            let hills = band(front - 1300., 0., 1700.);
            let bend = 700. * (along / 2300.).sin() + 1000. * w(9132, 1958);
            let range = band(estuary - 7300. - bend, 0., 3900.);
            let ridge = 1. - (w(20311, 1957).abs() * 1.5).min(1.);
            let spurs = 1. - (w(74109, 1959).abs() * 1.6).min(1.);
            estuary.min(4800.) * 0.014
                + smooth((estuary - 250.) / 2100.) * (26. + 30. * w(15101, 1955))
                + hills * (150. + 90. * w(10831, 1956) + 90. * ridge)
                + range * (820. + 420. * w(10831, 1956) + 430. * ridge * ridge + 95. * spurs)
        } else {
            (0.095 * estuary).max(-580.)
        };
        let k = smooth((r - 5000.) / 28000.);
        let bed = local + (land + bottom - local) * k;

        // Winds and currents carry one belt into the next, but never far:
        // seven degrees are not enough to bring ice to the jungle.
        let bent = at + bevy::math::Vec2::Y * (6.5 * f(8, 1963) + 3. * f(21, 1964));
        let (air, water) = plates.sky(bent, shelf, fold);
        let air = air + 0.9 * f(27, 1967);
        let water = water + 0.24 * f(11, 1965) + 0.14 * f(29, 1966);
        let near = 1. - smooth((r - 9000.) / 380000.);
        let belt = crate::realm::read(self.region.0).map(|r| r.belt.sky());
        let (_, warm, wet) = belt.unwrap_or((0., air, water));
        Province {
            bed,
            temp: air + (warm - air) * near,
            rain: (water + (wet - water) * near).clamp(0., 1.),
            islands: crust.arc * margin,
            shelf,
            fold,
            mass: crust.mass as u8,
        }
    }
}

// Direct-mapped per-worker cache. Four nodes cover a whole 64 m square.
// A different seed or wrapped position never inherits an old climate.
const STEP: i32 = 64;
const SLOTS: usize = 1024;
type Entry = (u64, i32, i32, Province);
thread_local! {
    static NODES:std::cell::RefCell<Box<[Entry]>>=std::cell::RefCell::new(
        vec![(0,i32::MIN,0,Province::default());SLOTS].into_boxed_slice());
    static ACTIVE:std::cell::Cell<Option<Globe>>=const {std::cell::Cell::new(None)};
}
pub(crate) fn current(region: Region) -> Globe {
    ACTIVE.with(|active| {
        if let Some(g) = active.get()
            && g.region.0 == region.0
        {
            return g;
        }
        let g = Globe::new(region);
        active.set(Some(g));
        g
    })
}
impl Globe {
    pub(crate) fn sample(&self, x: i32, z: i32) -> Province {
        let (x, z) = (wrap(x), z);
        let i = x.div_euclid(STEP);
        let j = z.div_euclid(STEP);
        let u = x.rem_euclid(STEP) as f32 / STEP as f32;
        let v = z.rem_euclid(STEP) as f32 / STEP as f32;
        NODES.with_borrow_mut(|cache| {
            let mut node = |i: i32, j: i32| {
                let k = (i.wrapping_add(j.wrapping_mul(47)) as usize) & (SLOTS - 1);
                let cell = &mut cache[k];
                if (cell.0, cell.1, cell.2) != (self.region.0, i, j) {
                    *cell = (self.region.0, i, j, self.province(i * STEP, j * STEP));
                }
                cell.3
            };
            let a = node(i, j);
            if u == 0. && v == 0. {
                return a;
            }
            let north = a.mix(node(i + 1, j), u);
            let south = node(i, j + 1).mix(node(i + 1, j + 1), u);
            north.mix(south, v)
        })
    }
}
