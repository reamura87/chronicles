//! Bones, muscles and tendons as rounded lengths that flow into one another,
//! and one skin drawn round all of them. Every named muscle that can be seen
//! on a fit horse is there, so light finds its edges as on a living one.
use crate::{
    rig::*,
    shape::{Carried, Corner, Kind, Shape},
    smooth,
};
use glam::Vec3;

/// A place along a length: its middle, how wide it is to the side, how thick
/// to one face and to the other, and the bone that carries it.
#[derive(Clone, Copy)]
struct Ring {
    at: Vec3,
    /// Sideways, and the two ways across that.
    r: Vec3,
    /// The bones it lies between, and how far to the second.
    bones: (usize, usize, f32),
}

/// What is known beforehand of the stretch between two rings.
struct Link {
    at: Vec3,
    u: Vec3,
    x: Vec3,
    y: Vec3,
    long: f32,
    per: f32,
    r: [Vec3; 2],
    most: f32,
}

struct Tube {
    rings: Vec<Ring>,
    links: Vec<Link>,
    /// How far it flows into what is there already.
    k: f32,
    /// Below 2 the first face comes to a ridge.
    ridge: f32,
    carve: bool,
    low: Vec3,
    high: Vec3,
}

pub struct Flesh {
    tubes: Vec<Tube>,
}

/// Where the left eyeball is and how large.
pub const EYE: (Vec3, f32) = (Vec3::new(0.0655, 1.829, 1.098), 0.0245);

/// Middle, sideways, first and second face.
type Station = [f32; 6];

fn catmull(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    b + 0.5 * t * (c - a + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
}

impl Tube {
    fn new(k: f32, line: &[(usize, Station)]) -> Self {
        let mut rings = Vec::new();
        let n = line.len();
        let thick = line.iter().any(|l| l.1[4] > 0.12);
        let parts = match (n, thick) {
            (0..=2, _) => 1,
            (_, true) => 10,
            _ => 5,
        };
        for i in 0..n - 1 {
            let at = |j: isize| line[(i as isize + j).clamp(0, n as isize - 1) as usize].1;
            let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
            for s in 0..parts {
                let t = s as f32 / parts as f32;
                let v: Station = std::array::from_fn(|q| catmull(a[q], b[q], c[q], d[q], t));
                rings.push(Self::ring(v, (line[i].0, line[i + 1].0, t)));
            }
        }
        rings.push(Self::ring(
            line[n - 1].1,
            (line[n - 1].0, line[n - 1].0, 0.),
        ));
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for r in &rings {
            let most = r.r.max_element();
            low = low.min(r.at - most);
            high = high.max(r.at + most);
        }
        let links = rings
            .windows(2)
            .map(|w| {
                let ab = w[1].at - w[0].at;
                let long = ab.length().max(1e-5);
                let u = ab / long;
                let x = (Vec3::X - u * u.x).normalize_or(Vec3::Z);
                Link {
                    at: w[0].at,
                    u,
                    x,
                    y: u.cross(x),
                    long,
                    per: 1. / long,
                    r: [w[0].r, w[1].r],
                    most: w[0].r.max_element().max(w[1].r.max_element()),
                }
            })
            .collect();
        Self {
            rings,
            links,
            k,
            ridge: 2.,
            carve: false,
            low,
            high,
        }
    }

    fn ring(v: Station, bones: (usize, usize, f32)) -> Ring {
        Ring {
            at: Vec3::new(v[0], v[1], v[2]),
            r: Vec3::new(v[3], v[4], v[5]).max(Vec3::splat(0.001)),
            bones,
        }
    }

    /// At least so far away.
    fn beyond(&self, p: Vec3) -> f32 {
        (self.low - p).max(p - self.high).max(Vec3::ZERO).length()
    }

    /// How far away, and by which ring.
    fn far(&self, p: Vec3) -> (f32, usize, f32) {
        let mut best = (f32::MAX, 0, 0.);
        for (i, l) in self.links.iter().enumerate() {
            let from = p - l.at;
            let t = (from.dot(l.u) * l.per).clamp(0., 1.);
            let q = from - l.u * (t * l.long);
            if q.length_squared() > (best.0 + l.most) * (best.0 + l.most) && best.0 < f32::MAX {
                continue;
            }
            let r = l.r[0].lerp(l.r[1], t);
            let (dx, dy, dz) = (q.dot(l.x), q.dot(l.y), q.dot(l.u));
            let ry = if dy > 0. { r.y } else { r.z };
            let rz = r.x.min(ry);
            let d = if self.ridge < 2. && dy > 0. {
                // It goes over from round to sharp, so nobody sees where.
                let e = 2. - (2. - self.ridge) * smooth(1.6 * dy / ry);
                let (nx, ny, nz) = ((dx / r.x).abs(), dy / ry, (dz / rz).abs());
                let s = nx.powf(e) + ny.powf(e) + nz.powf(e);
                let k0 = s.powf(1. / e).max(1e-4);
                let g = Vec3::new(
                    nx.powf(e - 1.) / r.x,
                    ny.powf(e - 1.) / ry,
                    nz.powf(e - 1.) / rz,
                )
                .length()
                    * k0.powf(1. - e);
                ((k0 - 1.) / g.max(1e-3)).max(-r.x.min(ry))
            } else {
                let n = Vec3::new(dx / r.x, dy / ry, dz / rz);
                let k0 = n.length();
                let k1 = Vec3::new(n.x / r.x, n.y / ry, n.z / rz).length();
                if k0 < 1e-3 {
                    -r.x.min(ry)
                } else {
                    k0 * (k0 - 1.) / k1
                }
            };
            if d < best.0 {
                best = (d, i, t);
            }
        }
        best
    }
}

fn slope(far: impl Fn(Vec3) -> f32, p: Vec3, e: f32) -> Vec3 {
    let d = |v: Vec3| far(p + v) - far(p - v);
    Vec3::new(d(Vec3::X * e), d(Vec3::Y * e), d(Vec3::Z * e)).normalize_or(Vec3::Y)
}

fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.) / k;
    a.min(b) - h * h * k * 0.25
}

/// The trunk from the tail to the breast.
const TRUNK: [(usize, Station); 13] = [
    (PELVIS, [0., 1.300, -0.930, 0.060, 0.090, 0.090]),
    (PELVIS, [0., 1.280, -0.800, 0.150, 0.215, 0.180]),
    (PELVIS, [0., 1.260, -0.620, 0.205, 0.288, 0.220]),
    (PELVIS, [0., 1.240, -0.450, 0.236, 0.308, 0.232]),
    (LOIN, [0., 1.220, -0.280, 0.258, 0.292, 0.272]),
    (BARREL, [0., 1.200, -0.100, 0.284, 0.282, 0.312]),
    (BARREL, [0., 1.190, 0.060, 0.280, 0.298, 0.330]),
    (CHEST, [0., 1.190, 0.200, 0.250, 0.352, 0.330]),
    (CHEST, [0., 1.190, 0.300, 0.222, 0.375, 0.312]),
    (CHEST, [0., 1.190, 0.400, 0.198, 0.352, 0.280]),
    (CHEST, [0., 1.185, 0.500, 0.172, 0.290, 0.235]),
    (CHEST, [0., 1.175, 0.590, 0.135, 0.195, 0.160]),
    (CHEST, [0., 1.165, 0.655, 0.070, 0.085, 0.080]),
];

impl Default for Flesh {
    fn default() -> Self {
        Self::new()
    }
}

impl Flesh {
    #[allow(clippy::too_many_lines)] // One animal, part by part.
    pub fn new() -> Self {
        let mut t: Vec<Tube> = Vec::new();
        let mut trunk = Tube::new(0.01, &TRUNK);
        trunk.ridge = 1.72;
        t.push(trunk);
        let f = |part| leg(0, part);
        let h = |part| leg(2, part);
        let mut add = |k: f32, line: &[(usize, Station)]| t.push(Tube::new(k, line));
        let [n0, n1, n2] = NECK;

        // The neck, crest and throat.
        add(
            0.14,
            &[
                (CHEST, [0., 1.290, 0.350, 0.138, 0.232, 0.255]),
                (n0, [0., 1.415, 0.505, 0.132, 0.228, 0.250]),
                (n0, [0., 1.545, 0.645, 0.114, 0.214, 0.222]),
                (n1, [0., 1.675, 0.775, 0.098, 0.190, 0.186]),
                (n2, [0., 1.790, 0.885, 0.085, 0.153, 0.150]),
                (HEAD, [0., 1.868, 0.965, 0.070, 0.106, 0.112]),
            ],
        );
        // The skull from the poll to the lips.
        add(
            0.045,
            &[
                (HEAD, [0., 1.895, 0.985, 0.060, 0.074, 0.078]),
                (HEAD, [0., 1.845, 1.040, 0.084, 0.086, 0.126]),
                (HEAD, [0., 1.770, 1.092, 0.083, 0.088, 0.148]),
                (HEAD, [0., 1.690, 1.146, 0.070, 0.083, 0.132]),
                (HEAD, [0., 1.608, 1.200, 0.056, 0.074, 0.098]),
                (HEAD, [0., 1.535, 1.250, 0.052, 0.068, 0.076]),
                (HEAD, [0., 1.482, 1.292, 0.056, 0.063, 0.062]),
                (HEAD, [0., 1.440, 1.324, 0.049, 0.047, 0.046]),
            ],
        );

        // Shoulder and upper arm.
        add(
            0.06,
            &[
                (f(BLADE), [0.085, 1.450, 0.255, 0.035, 0.050, 0.060]),
                (f(BLADE), [0.130, 1.270, 0.390, 0.055, 0.085, 0.110]),
                (f(BLADE), [0.160, 1.090, 0.510, 0.062, 0.075, 0.115]),
                (f(UPPER), [0.160, 0.960, 0.400, 0.062, 0.095, 0.090]),
                (f(LOWER), [0.158, 0.880, 0.365, 0.058, 0.070, 0.075]),
            ],
        );
        // Forearm, knee, cannon and pastern.
        add(
            0.030,
            &[
                (f(LOWER), [0.158, 0.930, 0.355, 0.055, 0.066, 0.076]),
                (f(LOWER), [0.156, 0.800, 0.372, 0.047, 0.052, 0.056]),
                (f(LOWER), [0.150, 0.670, 0.382, 0.036, 0.040, 0.041]),
                (f(LOWER), [0.145, 0.560, 0.386, 0.0315, 0.034, 0.034]),
                (f(LOWER), [0.143, 0.515, 0.388, 0.0385, 0.039, 0.037]),
                (f(CANNON), [0.142, 0.470, 0.388, 0.0385, 0.037, 0.037]),
                (f(CANNON), [0.141, 0.425, 0.385, 0.0275, 0.026, 0.028]),
                (f(CANNON), [0.139, 0.330, 0.382, 0.0220, 0.021, 0.024]),
                (f(CANNON), [0.138, 0.235, 0.379, 0.0235, 0.022, 0.026]),
                (f(CANNON), [0.138, 0.178, 0.377, 0.0310, 0.030, 0.033]),
                (f(PASTERN), [0.138, 0.140, 0.392, 0.0270, 0.027, 0.027]),
                (f(PASTERN), [0.138, 0.105, 0.417, 0.0270, 0.026, 0.026]),
                (f(HOOF), [0.138, 0.078, 0.437, 0.0370, 0.037, 0.034]),
            ],
        );
        // Thigh, gaskin, hock, cannon and pastern.
        add(
            0.07,
            &[
                (PELVIS, [0.110, 1.290, -0.640, 0.095, 0.140, 0.170]),
                (h(BLADE), [0.128, 1.130, -0.640, 0.095, 0.180, 0.165]),
                (h(BLADE), [0.140, 0.990, -0.600, 0.080, 0.130, 0.120]),
                (h(LOWER), [0.150, 0.880, -0.585, 0.058, 0.085, 0.085]),
            ],
        );
        add(
            0.035,
            &[
                (h(LOWER), [0.160, 0.920, -0.560, 0.062, 0.085, 0.080]),
                (h(LOWER), [0.158, 0.800, -0.640, 0.047, 0.058, 0.060]),
                (h(LOWER), [0.153, 0.715, -0.705, 0.034, 0.040, 0.040]),
                (h(LOWER), [0.150, 0.660, -0.752, 0.031, 0.036, 0.036]),
                (h(LOWER), [0.149, 0.620, -0.780, 0.0385, 0.040, 0.040]),
                (h(CANNON), [0.148, 0.565, -0.788, 0.0385, 0.038, 0.038]),
                (h(CANNON), [0.146, 0.500, -0.786, 0.0275, 0.028, 0.030]),
                (h(CANNON), [0.144, 0.380, -0.782, 0.0225, 0.023, 0.025]),
                (h(CANNON), [0.142, 0.260, -0.778, 0.0240, 0.024, 0.027]),
                (h(CANNON), [0.142, 0.198, -0.774, 0.0320, 0.032, 0.034]),
                (h(PASTERN), [0.142, 0.155, -0.761, 0.0275, 0.028, 0.028]),
                (h(PASTERN), [0.142, 0.110, -0.738, 0.0275, 0.027, 0.027]),
                (h(HOOF), [0.142, 0.080, -0.720, 0.0365, 0.036, 0.034]),
            ],
        );
        // The dock of the tail.
        add(
            0.04,
            &[
                (PELVIS, [0., 1.435, -0.840, 0.040, 0.036, 0.040]),
                (TAIL[0], [0., 1.425, -0.915, 0.031, 0.028, 0.030]),
                (TAIL[0], [0., 1.385, -0.965, 0.026, 0.024, 0.025]),
                (TAIL[1], [0., 1.300, -0.998, 0.021, 0.020, 0.020]),
                (TAIL[1], [0., 1.200, -1.015, 0.014, 0.014, 0.014]),
            ],
        );

        // The muscles that show. First the shoulder: the two on the blade
        // either side of its spine, the deltoid and the heads of the triceps.
        add(
            0.022,
            &[
                (f(BLADE), [0.100, 1.430, 0.310, 0.022, 0.028, 0.028]),
                (f(BLADE), [0.150, 1.290, 0.425, 0.030, 0.040, 0.034]),
                (f(BLADE), [0.180, 1.130, 0.530, 0.032, 0.036, 0.030]),
            ],
        );
        add(
            0.020,
            &[
                (f(BLADE), [0.108, 1.420, 0.220, 0.022, 0.034, 0.034]),
                (f(BLADE), [0.166, 1.280, 0.335, 0.030, 0.042, 0.044]),
                (f(UPPER), [0.203, 1.110, 0.470, 0.024, 0.028, 0.030]),
            ],
        );
        add(
            0.030,
            &[
                (f(BLADE), [0.170, 1.330, 0.170, 0.030, 0.035, 0.050]),
                (f(BLADE), [0.190, 1.180, 0.245, 0.045, 0.070, 0.075]),
                (f(UPPER), [0.196, 1.040, 0.310, 0.044, 0.062, 0.058]),
                (f(LOWER), [0.178, 0.945, 0.319, 0.026, 0.030, 0.030]),
            ],
        );
        add(
            0.018,
            &[
                (f(UPPER), [0.206, 1.120, 0.395, 0.026, 0.040, 0.040]),
                (f(UPPER), [0.206, 1.030, 0.370, 0.029, 0.040, 0.036]),
                (f(LOWER), [0.190, 0.945, 0.352, 0.020, 0.024, 0.024]),
            ],
        );
        add(
            0.03,
            &[
                (f(UPPER), [0.178, 1.085, 0.560, 0.036, 0.036, 0.036]),
                (f(UPPER), [0.176, 1.020, 0.500, 0.036, 0.040, 0.036]),
            ],
        );
        add(
            0.02,
            &[
                (f(LOWER), [0.160, 0.965, 0.292, 0.024, 0.026, 0.026]),
                (f(LOWER), [0.160, 0.930, 0.300, 0.024, 0.026, 0.026]),
            ],
        );
        // From behind the jaw to the arm, and below it the one to the
        // breastbone. Between them runs the groove of the great vein.
        add(
            0.026,
            &[
                (n2, [0.052, 1.810, 0.935, 0.022, 0.030, 0.034]),
                (n1, [0.079, 1.610, 0.796, 0.028, 0.048, 0.050]),
                (n0, [0.110, 1.400, 0.668, 0.036, 0.058, 0.060]),
                (CHEST, [0.150, 1.215, 0.585, 0.044, 0.058, 0.060]),
                (f(UPPER), [0.176, 1.060, 0.500, 0.034, 0.040, 0.044]),
            ],
        );
        add(
            0.024,
            &[
                (n2, [0.044, 1.725, 0.968, 0.020, 0.026, 0.026]),
                (n1, [0.046, 1.565, 0.872, 0.026, 0.034, 0.034]),
                (n0, [0.046, 1.370, 0.758, 0.032, 0.042, 0.042]),
                (CHEST, [0.040, 1.180, 0.655, 0.034, 0.040, 0.040]),
            ],
        );
        // The long muscles under the mane.
        add(
            0.045,
            &[
                (n2, [0.045, 1.850, 0.860, 0.024, 0.035, 0.035]),
                (n1, [0.066, 1.720, 0.680, 0.030, 0.052, 0.050]),
                (n0, [0.088, 1.585, 0.490, 0.032, 0.062, 0.060]),
                (CHEST, [0.100, 1.470, 0.330, 0.026, 0.050, 0.050]),
            ],
        );
        // The breast.
        add(
            0.026,
            &[
                (CHEST, [0.056, 1.120, 0.610, 0.050, 0.060, 0.060]),
                (CHEST, [0.076, 1.030, 0.565, 0.056, 0.064, 0.060]),
                (f(UPPER), [0.118, 0.945, 0.450, 0.044, 0.055, 0.050]),
            ],
        );
        add(
            0.05,
            &[
                (CHEST, [0.060, 0.920, 0.360, 0.060, 0.050, 0.050]),
                (CHEST, [0.055, 0.885, 0.180, 0.060, 0.040, 0.040]),
            ],
        );
        // Point of the hip, and what lies over the croup.
        add(
            0.05,
            &[
                (PELVIS, [0.192, 1.385, -0.345, 0.030, 0.034, 0.034]),
                (PELVIS, [0.196, 1.345, -0.365, 0.030, 0.034, 0.034]),
            ],
        );
        add(
            0.055,
            &[
                (LOIN, [0.066, 1.440, -0.220, 0.050, 0.050, 0.050]),
                (PELVIS, [0.098, 1.425, -0.430, 0.078, 0.092, 0.090]),
                (PELVIS, [0.112, 1.400, -0.620, 0.092, 0.108, 0.110]),
                (h(BLADE), [0.118, 1.300, -0.770, 0.080, 0.090, 0.100]),
            ],
        );
        add(
            0.030,
            &[
                (PELVIS, [0.196, 1.330, -0.390, 0.026, 0.040, 0.034]),
                (h(BLADE), [0.206, 1.160, -0.440, 0.032, 0.060, 0.050]),
                (h(BLADE), [0.202, 1.000, -0.465, 0.026, 0.044, 0.040]),
            ],
        );
        // Biceps of the thigh and the two behind it.
        add(
            0.022,
            &[
                (PELVIS, [0.094, 1.370, -0.770, 0.036, 0.042, 0.042]),
                (h(BLADE), [0.158, 1.220, -0.775, 0.056, 0.064, 0.066]),
                (h(BLADE), [0.184, 1.060, -0.695, 0.052, 0.078, 0.070]),
                (h(BLADE), [0.188, 0.930, -0.610, 0.036, 0.062, 0.058]),
                (h(LOWER), [0.176, 0.820, -0.630, 0.020, 0.034, 0.036]),
            ],
        );
        add(
            0.020,
            &[
                (PELVIS, [0.060, 1.350, -0.858, 0.038, 0.040, 0.040]),
                (h(BLADE), [0.088, 1.200, -0.880, 0.054, 0.056, 0.056]),
                (h(BLADE), [0.120, 1.020, -0.848, 0.054, 0.056, 0.054]),
                (h(LOWER), [0.140, 0.880, -0.765, 0.036, 0.040, 0.040]),
                (h(LOWER), [0.146, 0.765, -0.735, 0.018, 0.020, 0.022]),
            ],
        );
        add(
            0.035,
            &[
                (h(BLADE), [0.062, 1.130, -0.780, 0.056, 0.080, 0.080]),
                (h(BLADE), [0.092, 0.930, -0.700, 0.050, 0.075, 0.070]),
                (h(LOWER), [0.122, 0.820, -0.665, 0.032, 0.048, 0.046]),
            ],
        );
        add(
            0.045,
            &[
                (h(BLADE), [0.186, 1.130, -0.520, 0.050, 0.070, 0.070]),
                (h(BLADE), [0.196, 1.000, -0.485, 0.042, 0.052, 0.050]),
                (h(LOWER), [0.190, 0.925, -0.470, 0.028, 0.028, 0.028]),
            ],
        );
        // The fold of the flank.
        add(
            0.09,
            &[
                (h(BLADE), [0.172, 1.000, -0.440, 0.026, 0.050, 0.050]),
                (LOIN, [0.215, 1.090, -0.290, 0.022, 0.045, 0.045]),
            ],
        );
        // Gaskin: the long extensor before, the calf behind, and its tendon.
        add(
            0.016,
            &[
                (h(LOWER), [0.186, 0.885, -0.525, 0.028, 0.034, 0.034]),
                (h(LOWER), [0.176, 0.780, -0.615, 0.026, 0.028, 0.030]),
                (h(LOWER), [0.160, 0.680, -0.705, 0.014, 0.015, 0.016]),
                (h(CANNON), [0.152, 0.590, -0.752, 0.008, 0.008, 0.008]),
            ],
        );
        add(
            0.026,
            &[
                (h(LOWER), [0.156, 0.900, -0.655, 0.036, 0.042, 0.040]),
                (h(LOWER), [0.150, 0.800, -0.728, 0.026, 0.034, 0.028]),
                (h(LOWER), [0.148, 0.735, -0.786, 0.0125, 0.038, 0.014]),
                (h(CANNON), [0.148, 0.675, -0.838, 0.0130, 0.040, 0.014]),
            ],
        );
        add(
            0.020,
            &[
                (h(CANNON), [0.148, 0.680, -0.850, 0.0165, 0.017, 0.016]),
                (h(CANNON), [0.148, 0.590, -0.832, 0.0170, 0.018, 0.018]),
            ],
        );
        add(
            0.010,
            &[
                (h(CANNON), [0.147, 0.590, -0.834, 0.0125, 0.013, 0.012]),
                (h(CANNON), [0.143, 0.330, -0.820, 0.0110, 0.012, 0.011]),
                (h(CANNON), [0.142, 0.215, -0.810, 0.0150, 0.014, 0.013]),
            ],
        );
        // Forearm: extensors before, flexors behind; then the pea bone of the
        // knee and the tendons under it.
        add(
            0.016,
            &[
                (f(LOWER), [0.176, 0.905, 0.398, 0.026, 0.034, 0.034]),
                (f(LOWER), [0.170, 0.790, 0.410, 0.024, 0.027, 0.028]),
                (f(LOWER), [0.154, 0.640, 0.412, 0.014, 0.014, 0.016]),
                (f(LOWER), [0.146, 0.535, 0.416, 0.008, 0.008, 0.009]),
            ],
        );
        add(
            0.018,
            &[
                (f(LOWER), [0.170, 0.890, 0.300, 0.030, 0.034, 0.032]),
                (f(LOWER), [0.160, 0.760, 0.328, 0.025, 0.028, 0.026]),
                (f(LOWER), [0.148, 0.600, 0.352, 0.012, 0.014, 0.013]),
            ],
        );
        add(
            0.018,
            &[
                (f(LOWER), [0.142, 0.515, 0.341, 0.013, 0.014, 0.013]),
                (f(CANNON), [0.142, 0.470, 0.345, 0.014, 0.014, 0.013]),
            ],
        );
        add(
            0.010,
            &[
                (f(CANNON), [0.141, 0.465, 0.350, 0.0120, 0.012, 0.011]),
                (f(CANNON), [0.138, 0.310, 0.344, 0.0105, 0.012, 0.011]),
                (f(CANNON), [0.138, 0.195, 0.341, 0.0145, 0.014, 0.013]),
            ],
        );

        // The ribs, faintly.
        for i in 0..9 {
            let z = 0.115 - 0.058 * i as f32;
            let mut line = Vec::new();
            for j in 0..4 {
                let s = j as f32 / 3.;
                let (y, z) = (1.375 - 0.36 * s, z - 0.105 * s * (1. - 0.3 * s));
                let x = Self::flank(y, z) - 0.0118;
                let r = 0.0040 * (0.10 + 2.9 * s * (1. - s));
                line.push((BARREL, [x, y, z, r, 1.3 * r, 1.3 * r]));
            }
            add(0.040, &line);
        }

        // Cheek, the edge of the jaw, and the crest below the eye.
        add(
            0.018,
            &[
                (HEAD, [0.066, 1.800, 1.012, 0.020, 0.048, 0.050]),
                (HEAD, [0.066, 1.735, 1.050, 0.021, 0.060, 0.062]),
                (HEAD, [0.055, 1.680, 1.090, 0.015, 0.038, 0.040]),
            ],
        );
        add(
            0.024,
            &[
                (HEAD, [0.060, 1.850, 0.968, 0.016, 0.018, 0.018]),
                (HEAD, [0.064, 1.745, 0.976, 0.018, 0.024, 0.022]),
                (JAW, [0.054, 1.668, 1.024, 0.018, 0.024, 0.022]),
                (JAW, [0.040, 1.588, 1.112, 0.016, 0.021, 0.020]),
                (JAW, [0.030, 1.505, 1.206, 0.016, 0.019, 0.019]),
            ],
        );
        add(
            0.026,
            &[
                (HEAD, [0.080, 1.800, 1.084, 0.009, 0.011, 0.011]),
                (HEAD, [0.0740, 1.725, 1.132, 0.0075, 0.009, 0.009]),
                (HEAD, [0.0590, 1.650, 1.182, 0.004, 0.005, 0.005]),
            ],
        );
        // The flat of the nose, and the muscle that lifts the lip.
        add(
            0.022,
            &[
                (HEAD, [0.030, 1.850, 1.108, 0.026, 0.018, 0.024]),
                (HEAD, [0.021, 1.700, 1.206, 0.020, 0.015, 0.020]),
                (HEAD, [0.013, 1.560, 1.296, 0.016, 0.012, 0.016]),
            ],
        );
        add(
            0.024,
            &[
                (HEAD, [0.056, 1.750, 1.162, 0.004, 0.006, 0.006]),
                (HEAD, [0.047, 1.625, 1.240, 0.005, 0.007, 0.007]),
                (HEAD, [0.034, 1.530, 1.312, 0.004, 0.005, 0.005]),
            ],
        );
        // Lips and chin.
        add(
            0.012,
            &[
                (HEAD, [0.044, 1.500, 1.268, 0.010, 0.012, 0.012]),
                (HEAD, [0.034, 1.468, 1.306, 0.017, 0.021, 0.021]),
                (HEAD, [0.012, 1.440, 1.342, 0.021, 0.020, 0.020]),
            ],
        );
        add(
            0.010,
            &[
                (JAW, [0.036, 1.488, 1.240, 0.012, 0.015, 0.015]),
                (JAW, [0.026, 1.445, 1.272, 0.018, 0.020, 0.020]),
                (JAW, [0.010, 1.413, 1.304, 0.019, 0.018, 0.018]),
            ],
        );
        add(
            0.012,
            &[
                (JAW, [0.008, 1.425, 1.262, 0.019, 0.019, 0.019]),
                (JAW, [0.006, 1.412, 1.272, 0.018, 0.018, 0.018]),
            ],
        );
        // The rims of the nostril and of the eye.
        let ring = |c: Vec3, a: Vec3, b: Vec3, thick: [f32; 2]| {
            (0..=10)
                .map(|i| {
                    let w = std::f32::consts::TAU * i as f32 / 10.;
                    let p = c + a * w.cos() + b * w.sin();
                    let r = thick[0] + (thick[1] - thick[0]) * (0.5 + 0.5 * w.cos());
                    (HEAD, [p.x, p.y, p.z, r, r, r])
                })
                .collect::<Vec<_>>()
        };
        let nostril = Vec3::new(0.0385, 1.497, 1.322);
        let up = Vec3::new(-0.010, 0.0215, -0.004);
        add(
            0.012,
            &ring(
                nostril,
                up,
                Vec3::new(-0.0085, -0.004, 0.0125),
                [0.0058, 0.0066],
            ),
        );
        let eye = EYE.0 + Vec3::new(0.0105, 0., 0.003);
        let brow = Vec3::new(-0.007, 0.0215, 0.012);
        let round = Vec3::new(-0.0065, -0.0165, 0.026);
        add(0.020, &ring(eye, brow, round, [0.0060, 0.0130]));
        // The ear, a leaf rolled up.
        add(
            0.014,
            &[
                (HEAD, [0.040, 1.935, 0.952, 0.020, 0.022, 0.022]),
                (EARS[0], [0.046, 1.980, 0.946, 0.0225, 0.021, 0.021]),
                (EARS[0], [0.053, 2.035, 0.945, 0.0240, 0.018, 0.018]),
                (EARS[0], [0.050, 2.085, 0.955, 0.0145, 0.011, 0.011]),
                (EARS[0], [0.043, 2.118, 0.966, 0.0035, 0.004, 0.004]),
            ],
        );

        // What is hollow.
        let mut cut = |k: f32, line: &[(usize, Station)]| {
            let mut c = Tube::new(k, line);
            c.carve = true;
            t.push(c);
        };
        cut(
            0.008,
            &[
                (EARS[0], [0.052, 1.985, 0.972, 0.0110, 0.012, 0.012]),
                (EARS[0], [0.056, 2.035, 0.966, 0.0150, 0.014, 0.014]),
                (EARS[0], [0.050, 2.088, 0.970, 0.0070, 0.008, 0.008]),
            ],
        );
        let n = nostril + Vec3::new(0.004, 0., 0.004);
        cut(
            0.006,
            &[
                (
                    HEAD,
                    [n.x - 0.006, n.y + 0.013, n.z - 0.002, 0.006, 0.006, 0.006],
                ),
                (HEAD, [n.x, n.y, n.z, 0.0085, 0.0095, 0.0095]),
                (HEAD, [n.x + 0.004, n.y - 0.012, n.z, 0.0075, 0.008, 0.008]),
            ],
        );
        let r = EYE.1 - 0.0005;
        cut(
            0.004,
            &[
                (HEAD, [EYE.0.x, EYE.0.y, EYE.0.z, r, r, r]),
                (
                    HEAD,
                    [
                        EYE.0.x + 0.02,
                        EYE.0.y,
                        EYE.0.z + 0.004,
                        r * 0.8,
                        r * 0.7,
                        r * 0.7,
                    ],
                ),
            ],
        );
        // The hollow over the eye, and the groove between the lips.
        cut(
            0.020,
            &[
                (HEAD, [0.082, 1.880, 1.040, 0.012, 0.014, 0.014]),
                (HEAD, [0.080, 1.866, 1.052, 0.012, 0.014, 0.014]),
            ],
        );
        cut(
            0.004,
            &[
                (HEAD, [0.0590, 1.497, 1.254, 0.0020, 0.0030, 0.0030]),
                (HEAD, [0.0580, 1.462, 1.290, 0.0060, 0.0048, 0.0048]),
                (HEAD, [0.0370, 1.424, 1.340, 0.0070, 0.0050, 0.0050]),
                (HEAD, [0.0000, 1.410, 1.366, 0.0080, 0.0050, 0.0050]),
            ],
        );
        Self { tubes: t }
    }

    /// How far out the bare trunk is on the left at this height.
    fn flank(y: f32, z: f32) -> f32 {
        let i = TRUNK
            .windows(2)
            .position(|w| z <= w[1].1[2])
            .unwrap_or(TRUNK.len() - 2);
        let (a, b) = (TRUNK[i].1, TRUNK[i + 1].1);
        let t = ((z - a[2]) / (b[2] - a[2])).clamp(0., 1.);
        let v: Station = std::array::from_fn(|q| a[q] + (b[q] - a[q]) * t);
        let d = y - v[1];
        let (r, e) = if d > 0. { (v[4], 1.72) } else { (v[5], 2.) };
        v[3] * (1. - (d.abs() / r).min(1.).powf(e)).powf(1. / e)
    }

    /// How far `p` is from the skin: negative inside.
    pub fn far(&self, p: Vec3) -> f32 {
        Self::among(self.tubes.iter(), p)
    }

    fn among<'a>(tubes: impl Iterator<Item = &'a Tube>, p: Vec3) -> f32 {
        let p = Vec3::new(p.x.abs(), p.y, p.z);
        let mut d = f32::MAX;
        for t in tubes {
            let least = t.beyond(p);
            if t.carve {
                if least < t.k - d.min(0.) {
                    d = -join(-d, t.far(p).0, t.k);
                }
            } else if least < d + t.k {
                d = join(d, t.far(p).0, t.k);
            }
        }
        d
    }

    pub fn normal(&self, p: Vec3, e: f32) -> Vec3 {
        slope(|p| self.far(p), p, e)
    }

    /// The nearest place on the skin, and which way it faces.
    pub fn cling(&self, mut p: Vec3) -> (Vec3, Vec3) {
        let mut n = Vec3::Y;
        for _ in 0..5 {
            n = self.normal(p, 0.004);
            p -= n * self.far(p) * 0.9;
        }
        (p, n)
    }

    /// Which bones move this place.
    pub fn carried(&self, p: Vec3) -> Carried {
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let near: Vec<_> = self
            .tubes
            .iter()
            .filter(|t| !t.carve && t.beyond(q) < 0.18)
            .map(|t| (t, t.far(q)))
            .collect();
        let least = near.iter().map(|n| n.1.0).fold(f32::MAX, f32::min);
        let mut all: Vec<(usize, f32)> = Vec::new();
        for (t, (d, i, s)) in near {
            let w = (-(d - least) / 0.028).exp();
            if w < 0.02 {
                continue;
            }
            let (a, b, from) = t.rings[i].bones;
            let step = t.rings[i + 1].bones;
            let to = if step.0 == a && step.1 == b {
                step.2
            } else {
                1.
            };
            let s = smooth(from + (to - from) * s);
            for (bone, w) in [(a, w * (1. - s)), (b, w * s)] {
                let bone = if p.x < 0. { across(bone) } else { bone };
                match all.iter_mut().find(|x| x.0 == bone) {
                    Some(x) => x.1 += w,
                    None => all.push((bone, w)),
                }
            }
        }
        if all.is_empty() {
            return Carried::by(CHEST);
        }
        Carried::most(&mut all)
    }

    fn point(&self, p: Vec3, normal: Vec3) -> Point {
        let open = [0.022, 0.07, 0.16]
            .map(|e| (self.far(p + normal * e) / e).clamp(0., 1.))
            .iter()
            .sum::<f32>()
            / 3.;
        Point {
            at: p,
            normal,
            open,
            carried: self.carried(p),
        }
    }

    /// The skin as a mesh. `coarse` is 1 for one to look at closely.
    pub fn skin(&self, coarse: f32) -> Body {
        let steps = |spans: &[(f32, f32)], from: f32| {
            let mut at = vec![from];
            let mut p = from;
            for &(to, step) in spans {
                let n = ((to - p) / (step * coarse)).ceil().max(1.);
                let step = (to - p) / n;
                for _ in 0..n as usize {
                    p += step;
                    at.push(p);
                }
            }
            at
        };
        let hx = 0.0078 * coarse;
        let xs: Vec<f32> = (0..(0.36 / hx) as usize + 2)
            .map(|i| (i as f32 - 0.5) * hx)
            .collect();
        let ys = steps(&[(0.62, 0.0135), (1.38, 0.0135), (2.15, 0.0078)], 0.045);
        let zs = steps(
            &[
                (-0.36, 0.0125),
                (0.22, 0.0190),
                (0.92, 0.0130),
                (1.40, 0.0068),
            ],
            -1.17,
        );
        let (nx, ny, nz) = (xs.len(), ys.len(), zs.len());
        let at = |i: usize, j: usize, k: usize| (k * ny + j) * nx + i;
        // Whole blocks that lie clear of the skin are not looked into, and in
        // the others only what is near.
        const B: usize = 6;
        let slab = B * nx * ny;
        let mut field = vec![1_f32; nx * ny * nz];
        // A block of the grid: whether the skin goes through it, how far away
        // it is from the middle, and the parts of the body that are near.
        type Block<'a> = ([usize; 6], bool, f32, Vec<&'a Tube>);
        let block = |i0: usize, j0: usize, k0: usize| -> Block<'_> {
            let (i1, j1, k1) = ((i0 + B).min(nx), (j0 + B).min(ny), (k0 + B).min(nz));
            let low = Vec3::new(xs[i0], ys[j0], zs[k0]);
            // One further, for the cells that reach into the next.
            let high = Vec3::new(xs[i1.min(nx - 1)], ys[j1.min(ny - 1)], zs[k1.min(nz - 1)]);
            let at = (low + high) * 0.5;
            let mid = self.far(at);
            let room = (high - low).length() * 0.5 + 0.01;
            let clear = mid.abs() > room * 1.8 + 0.05;
            let near = if clear {
                Vec::new()
            } else {
                self.tubes
                    .iter()
                    .filter(|t| t.beyond(at) < 2. * room + t.k + mid.abs())
                    .collect()
            };
            ([i0, i1, j0, j1, k0, k1], clear, mid, near)
        };
        let blocks = || {
            (0..ny)
                .step_by(B)
                .flat_map(|j| (0..nx).step_by(B).map(move |i| (i, j)))
        };
        let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 6));
        // All of the field first: two blocks that meet then see the same.
        let slabs = std::sync::Mutex::new(field.chunks_mut(slab).enumerate());
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let next = slabs.lock().expect("no hand gives up").next();
                        let Some((n, out)) = next else { return };
                        for (i0, j0) in blocks() {
                            let ([_, i1, _, j1, k0, k1], clear, mid, near) = block(i0, j0, n * B);
                            for (k, j) in (k0..k1).flat_map(|k| (j0..j1).map(move |j| (k, j))) {
                                for i in i0..i1 {
                                    out[((k - k0) * ny + j) * nx + i] = if clear {
                                        mid
                                    } else {
                                        Self::among(
                                            near.iter().copied(),
                                            Vec3::new(xs[i], ys[j], zs[k]),
                                        )
                                    };
                                }
                            }
                        }
                    }
                });
            }
        });
        let field = field;
        let work = |k0: usize| {
            let mut found: Vec<Found> = Vec::new();
            {
                for (i0, j0) in blocks() {
                    let ([_, i1, _, j1, _, k1], clear, _, near) = block(i0, j0, k0);
                    if clear {
                        continue;
                    }
                    let far = |p: Vec3| Self::among(near.iter().copied(), p);
                    // One corner in every cell the skin goes through.
                    let (wi, wj, wk) = (
                        i1.min(nx - 1) - i0,
                        j1.min(ny - 1) - j0,
                        k1.min(nz - 1) - k0,
                    );
                    for (i, j, k) in (0..wk)
                        .flat_map(|k| (0..wj).flat_map(move |j| (0..wi).map(move |i| (i, j, k))))
                    {
                        let v = |n: usize| {
                            field[at(i0 + i + (n & 1), j0 + j + (n >> 1 & 1), k0 + k + (n >> 2))]
                        };
                        let inside = (0..8).filter(|&n| v(n) < 0.).count();
                        if inside == 0 || inside == 8 {
                            continue;
                        }
                        let p = |n: usize| {
                            Vec3::new(
                                xs[i0 + i + (n & 1)],
                                ys[j0 + j + (n >> 1 & 1)],
                                zs[k0 + k + (n >> 2)],
                            )
                        };
                        let (mut sum, mut n) = (Vec3::ZERO, 0.);
                        for (a, axis) in (0..8).flat_map(|a| [(a, 1), (a, 2), (a, 4)]) {
                            if a & axis != 0 {
                                continue;
                            }
                            let (va, vb) = (v(a), v(a | axis));
                            if (va < 0.) != (vb < 0.) {
                                sum += p(a).lerp(p(a | axis), va / (va - vb));
                                n += 1.;
                            }
                        }
                        let mut q: Vec3 = sum / n;
                        let g = slope(far, q, 0.003);
                        q -= g * far(q).clamp(-0.004, 0.004);
                        q = q.clamp(p(0), p(7));
                        if i0 + i == 0 {
                            q.x = 0.;
                        }
                        // Broad muscles are shaded smoothly and a face finely.
                        let fine = if q.z > 0.95 && q.y > 1.38 {
                            0.0024
                        } else if q.y > 0.9 {
                            0.011
                        } else {
                            0.0045
                        };
                        let normal = slope(far, q, fine * coarse.min(2.));
                        found.push(Found {
                            cell: [i0 + i, j0 + j, k0 + k],
                            point: self.point(q, normal),
                        });
                    }
                }
            }
            found
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut found: Vec<(usize, Vec<Found>)> = std::thread::scope(|s| {
            let hands: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if n * B >= nz {
                                return mine;
                            }
                            mine.push((n, work(n * B)));
                        }
                    })
                })
                .collect();
            hands
                .into_iter()
                .flat_map(|h| h.join().expect("every slab is worked out"))
                .collect()
        });
        // The same horse, however many hands made it.
        found.sort_by_key(|f| f.0);
        let mut cell = vec![u32::MAX; field.len()];
        let mut body = Body::default();
        for f in found.into_iter().flat_map(|f| f.1) {
            let [i, j, k] = f.cell;
            cell[at(i, j, k)] = body.points.len() as u32;
            body.points.push(f.point);
        }
        let half: Vec<Vec3> = body.points.iter().map(|p| p.at).collect();
        let mut faces: Vec<u32> = Vec::new();
        for k in 1..nz - 1 {
            for j in 1..ny - 1 {
                for i in 1..nx - 1 {
                    let here = field[at(i, j, k)] < 0.;
                    let mut face = |there: usize, around: [usize; 4]| {
                        let next = field[there] < 0.;
                        if here == next {
                            return;
                        }
                        let v = around.map(|c| cell[c]);
                        if v.contains(&u32::MAX) {
                            return;
                        }
                        let v = if here { v } else { [v[3], v[2], v[1], v[0]] };
                        // The shorter way across, so that ridges stay sharp.
                        let d =
                            |a: u32, b: u32| half[a as usize].distance_squared(half[b as usize]);
                        faces.extend(if d(v[0], v[2]) <= d(v[1], v[3]) {
                            [v[0], v[1], v[2], v[0], v[2], v[3]]
                        } else {
                            [v[1], v[2], v[3], v[1], v[3], v[0]]
                        });
                    };
                    face(
                        at(i + 1, j, k),
                        [
                            at(i, j - 1, k - 1),
                            at(i, j, k - 1),
                            at(i, j, k),
                            at(i, j - 1, k),
                        ],
                    );
                    face(
                        at(i, j + 1, k),
                        [
                            at(i - 1, j, k - 1),
                            at(i - 1, j, k),
                            at(i, j, k),
                            at(i, j, k - 1),
                        ],
                    );
                    face(
                        at(i, j, k + 1),
                        [
                            at(i - 1, j - 1, k),
                            at(i, j - 1, k),
                            at(i, j, k),
                            at(i - 1, j, k),
                        ],
                    );
                }
            }
        }
        // The other half of the horse is the same, seen in a mirror.
        let mut twin = vec![0_u32; half.len()];
        for (i, &p) in half.iter().enumerate() {
            if p.x == 0. {
                twin[i] = i as u32;
                body.points[i].normal.x = 0.;
                continue;
            }
            twin[i] = body.points.len() as u32;
            let flip = Vec3::new(-1., 1., 1.);
            let one = body.points[i];
            let mut carried = one.carried;
            for b in &mut carried.bones {
                *b = across(*b as usize) as u16;
            }
            body.points.push(Point {
                at: one.at * flip,
                normal: one.normal * flip,
                carried,
                ..one
            });
        }
        for f in faces.chunks_exact(3) {
            body.faces.extend(f);
        }
        for f in faces.chunks_exact(3) {
            body.faces
                .extend([f[0], f[2], f[1]].map(|i| twin[i as usize]));
        }
        body
    }
}

/// A corner of the skin, and the cell of the grid it is in.
struct Found {
    cell: [usize; 3],
    point: Point,
}

/// The same bone on the other side.
pub fn across(b: usize) -> usize {
    if b >= leg(0, 0) {
        let k = (b - leg(0, 0)) / 6;
        return leg(k ^ 1, (b - leg(0, 0)) % 6);
    }
    match b {
        9 => 10,
        10 => 9,
        _ => b,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub at: Vec3,
    pub normal: Vec3,
    pub open: f32,
    pub carried: Carried,
}

/// The bare skin, before it has a colour.
#[derive(Clone, Debug, Default)]
pub struct Body {
    pub points: Vec<Point>,
    pub faces: Vec<u32>,
}

/// The four hooves: horn that slopes with the pastern, the bars and the frog
/// beneath it.
pub fn hooves(shape: &mut Shape, tint: impl Fn(usize, Vec3) -> Vec3, sides: usize) {
    for k in 0..4 {
        let fore = k < 2;
        let top = rest(leg(k, HOOF));
        let toe = if fore { 0.066 } else { 0.062 };
        let wide = if fore { 0.060 } else { 0.056 };
        let carried = Carried::by(leg(k, HOOF));
        // (height, forward, half width, before, behind)
        let lines = [
            (0.092, -0.004, 0.0375, 0.036, 0.034, 1.06),
            (0.086, 0.000, 0.0415, 0.041, 0.040, 1.10),
            (0.078, 0.005, 0.0430, 0.043, 0.042, 1.00),
            (0.060, 0.014, 0.0470, 0.0485, 0.049, 0.98),
            (0.040, 0.023, 0.0515, 0.0545, 0.056, 0.95),
            (0.020, 0.032, 0.0555, 0.0605, 0.062, 0.90),
            (0.002, 0.040, wide, toe, 0.067, 0.80),
            (0.000, 0.040, wide - 0.002, toe - 0.002, 0.065, 0.70),
            (0.004, 0.040, wide - 0.011, toe - 0.012, 0.054, 0.55),
            (0.010, 0.036, 0.030, 0.030, 0.030, 0.42),
        ];
        let rings: Vec<Vec<Corner>> = lines
            .iter()
            .enumerate()
            .map(|(i, &(y, z, x, before, behind, shade))| {
                (0..sides)
                    .map(|j| {
                        let a = std::f32::consts::TAU * j as f32 / sides as f32;
                        let (s, c) = a.sin_cos();
                        // Rounded in front, squarer behind, open at the heel.
                        let r = if c > 0. { before } else { behind };
                        let notch = if c < -0.88 { 0.80 } else { 1. };
                        let at = Vec3::new(top.x + s * x, y, top.z - 0.005 + z + c * r * notch);
                        let wall = Vec3::new(s / x, 0., c / r).normalize();
                        let normal = match i {
                            0..=2 => wall + Vec3::Y * 0.35,
                            3..=5 => wall + Vec3::Y * 0.55 * c.max(0.) - Vec3::Y * 0.1,
                            6 => wall - Vec3::Y * 0.4,
                            _ => Vec3::NEG_Y,
                        };
                        Corner {
                            at,
                            normal,
                            on: Vec3::new(a * 0.05, y, 0.),
                            kind: if i < 2 { Kind::Coat } else { Kind::Horn },
                            tint: tint(k, at) * shade,
                            open: if i > 6 { 0.4 } else { 1. },
                            carried,
                        }
                    })
                    .collect()
            })
            .collect();
        // From above to below: turned round to face outwards.
        let rings: Vec<Vec<Corner>> = rings.into_iter().rev().collect();
        shape.rings(&rings, [true, false]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skin_is_whole_and_faces_outwards() {
        let flesh = Flesh::new();
        let body = flesh.skin(2.);
        assert!(body.points.len() > 3000, "{}", body.points.len());
        let mut edges = std::collections::BTreeMap::new();
        let mut holds = 0.;
        for f in body.faces.chunks_exact(3) {
            let [a, b, c] = [f[0], f[1], f[2]].map(|i| body.points[i as usize].at);
            holds += a.dot(b.cross(c)) / 6.;
            for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
        // A riding horse of this height weighs about half a ton.
        assert!((0.38..0.62).contains(&holds), "{holds} cubic metres");
        // It is open only at the bottom of the legs, inside the hooves.
        for ((a, b), n) in &edges {
            let at = [a, b].map(|i| body.points[*i as usize].at);
            assert!(
                *n == 0 || at.iter().all(|p| p.y < 0.075),
                "a hole at {}",
                at[0]
            );
        }
    }

    #[test]
    fn every_corner_is_carried_by_bones_that_are_near() {
        let body = Flesh::new().skin(3.);
        for p in &body.points {
            assert!((p.carried.shares.iter().sum::<f32>() - 1.).abs() < 1e-4);
            assert!(p.normal.is_finite() && (0. ..=1.).contains(&p.open));
            for (b, w) in p.carried.bones.iter().zip(p.carried.shares) {
                assert!((*b as usize) < COUNT);
                let far = rest(*b as usize).distance(p.at);
                assert!(w < 0.05 || far < 0.95, "{far} from bone {b} to {}", p.at);
            }
        }
    }
}
