//! What grows on the fields, standing in the furrows it was sown in.
use super::*;
use country::{Country, Crop, Land, Plot};

/// How one kind of crop stands: plants on a square metre near and far, the
/// height, the colour of the leaf and that of the ear, and how far apart the
/// rows are.
struct Habit {
    count: [u64; 2],
    height: f32,
    leaf: Vec3,
    ear: Option<Vec3>,
    row: f32,
}

fn habit(crop: Crop) -> Option<Habit> {
    let v = Vec3::new;
    let h = |count, height, leaf, ear, row| Habit {
        count,
        height,
        leaf,
        ear,
        row,
    };
    Some(match crop {
        Crop::Wheat => h(
            [3, 2],
            0.92,
            v(0.56, 0.40, 0.12),
            Some(v(0.80, 0.56, 0.17)),
            0.33,
        ),
        Crop::Barley => h(
            [3, 2],
            0.80,
            v(0.30, 0.40, 0.10),
            Some(v(0.60, 0.58, 0.20)),
            0.33,
        ),
        Crop::Sprouts => h([3, 2], 0.24, v(0.16, 0.40, 0.07), None, 0.40),
        Crop::Stubble => h([2, 1], 0.17, v(0.60, 0.46, 0.21), None, 0.36),
        Crop::Flax => h(
            [3, 2],
            0.62,
            v(0.16, 0.34, 0.12),
            Some(v(0.24, 0.36, 0.86)),
            0.33,
        ),
        Crop::Paddy => h([3, 2], 0.38, v(0.18, 0.46, 0.07), None, 0.34),
        Crop::Rice => h(
            [3, 2],
            0.82,
            v(0.30, 0.46, 0.08),
            Some(v(0.72, 0.60, 0.17)),
            0.34,
        ),
        Crop::Millet => h(
            [2, 1],
            1.45,
            v(0.38, 0.42, 0.11),
            Some(v(0.56, 0.31, 0.12)),
            0.70,
        ),
        Crop::Hay => h(
            [2, 1],
            0.55,
            v(0.36, 0.42, 0.13),
            Some(v(0.62, 0.52, 0.24)),
            0.,
        ),
        Crop::Cabbage | Crop::Vine | Crop::Fallow | Crop::Pasture => return None,
    })
}

/// A handful of stalks from one root, with or without ears.
fn stalks(m: &mut Batch, p: Vec3, h: &Habit, height: f32, seed: f32) {
    let count = if m.thin { 3 } else { 6 };
    let wide = if m.thin { 0.019 } else { 0.0085 };
    m.uv.resize(m.positions.len(), ground_art::NEUTRAL);
    m.begin_patch();
    for i in 0..count {
        let a = seed * TAU + 2.39996 * i as f32;
        let d = Vec3::new(a.cos(), 0., a.sin());
        let side = d.cross(Vec3::Y) * wide;
        let own = 0.86 + 0.24 * (seed * 91. + i as f32 * 1.7).sin().abs();
        let root = p + d * (0.05 + 0.03 * i as f32 / count as f32);
        // All of a field leans before the same wind.
        let lean = d * 0.13 + Vec3::new(0.12, 0., 0.05);
        let at = |t: f32| root + (Vec3::Y * t + lean * t * t) * height * own;
        let first = m.positions.len() as u32;
        let lever = (0.34 * height).min(0.6);
        let mut put = |q: Vec3, c: Vec3, s: f32, t: f32| {
            m.vertex(q, (Vec3::Y + d * 0.35).normalize(), c);
            m.uv.push(ground_art::blade_uv(s, t));
            m.colors.last_mut().unwrap()[3] = 1. - lever * t * t;
        };
        for (t, w, shade) in [(0., 1., 0.34), (0.62, 0.9, 0.86)] {
            put(at(t) - side * w, h.leaf * shade * own, -1., t);
            put(at(t) + side * w, h.leaf * shade * own, 1., t);
        }
        m.indices.extend([0, 2, 1, 1, 2, 3].map(|k| first + k));
        let mut put = |q: Vec3, c: Vec3, s: f32, t: f32| {
            m.vertex(q, (Vec3::Y + d * 0.35).normalize(), c);
            m.uv.push(ground_art::blade_uv(s, t));
            m.colors.last_mut().unwrap()[3] = 1. - lever * t * t;
        };
        if let Some(ear) = h.ear {
            let fat = side * if height > 1.2 { 3.4 } else { 2.3 };
            put(at(0.84) - fat, ear * 0.92, -1., 0.84);
            put(at(0.84) + fat, ear, 1., 0.84);
            put(at(1.04), ear * 1.12, 0., 1.);
            m.indices
                .extend([2, 4, 3, 3, 4, 5, 4, 6, 5].map(|k| first + k));
        } else {
            put(at(1.), h.leaf * 1.08, 0., 1.);
            m.indices.extend([2, 4, 3].map(|k| first + k));
        }
    }
    m.end_patch();
}

/// Plant one square metre, whose corner is `(x, z)` in the scene and `g` in the
/// world. Says whether anything that grows wild may stand there as well.
pub(super) fn plant(
    m: &mut Batch,
    country: &Country,
    (x, z): (i32, i32),
    g: IVec2,
    floor: &dyn Fn(f32, f32) -> f32,
) -> bool {
    let world = country.own(g);
    let Plot { crop, .. } = match country.at(world + 0.5) {
        Land::Road(_) => return false,
        Land::Field(f) => f,
        _ => return true,
    };
    if matches!(crop, Crop::Pasture) {
        return true;
    }
    let rand = |k: u64| land().hash(g.x, g.y, 0xC0_0600 + k);
    // Where in the scene a plant stands that was meant for this spot, once it
    // is moved into its row. Nothing is sown on the edge of a strip.
    let spot = |k: u64, row: f32| {
        let p = world + Vec2::new(rand(k * 3), rand(k * 3 + 1));
        let Land::Field(f) = country.at(p) else {
            return None;
        };
        if f.crop != crop || f.across.min(f.width - f.across) < 0.35 {
            return None;
        }
        let shift = if row > 0. {
            (f.across / row).round() * row - f.across
        } else {
            0.
        };
        let q = p + f.dir.perp() * shift - world;
        let (u, v) = (x as f32 + q.x, z as f32 + q.y);
        let y = floor(u, v);
        (y > WATER + 0.1).then_some(Vec3::new(u, y - 0.015, v))
    };
    match crop {
        Crop::Cabbage => {
            for k in 0..2 {
                if let Some(p) = spot(k, 0.7) {
                    let green = Vec3::new(0.20, 0.42, 0.15) * (0.8 + 0.4 * rand(40 + k));
                    detail::rosette(m, p, 0.27, 0.075, green, rand(k + 50), 7);
                }
            }
        }
        Crop::Vine => {
            // Trained on poles, waist high, and a way free between the rows.
            for k in 0..2 {
                let Some(p) = spot(k, 2.2) else { continue };
                let green = Vec3::new(0.17, 0.33, 0.07) * (0.8 + 0.4 * rand(40 + k));
                for up in 0..3 {
                    let q = p + Vec3::Y * (0.38 + 0.30 * up as f32);
                    detail::rosette(m, q, 0.34, 0.085, green, rand(k * 5 + up + 60), 5);
                }
            }
        }
        _ => {
            let Some(h) = habit(crop) else { return false };
            for k in 0..h.count[usize::from(m.thin)] {
                if let Some(p) = spot(k, h.row) {
                    let height = h.height * (0.88 + 0.22 * rand(k + 30));
                    stalks(m, p, &h, height, rand(k + 20));
                }
            }
        }
    }
    false
}
