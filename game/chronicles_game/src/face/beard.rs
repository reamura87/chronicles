//! Beards. The skin is drawn again a few times, each time a little farther
//! out, and the shader leaves of each layer only the hairs that reach it.
//! The layers are made from the posed face, so a beard goes with the jaw.
use super::*;
use anatomy::POINTS;
use profile::Beard;

/// How many layers there are. The shader knows this number.
pub(super) const LAYERS: usize = 9;

/// How thick it stands at a place on the face at rest, 0 to 1.
pub(super) fn growth(b: &Beard, v: Vec3, row: i16) -> f32 {
    let (x, y, z) = (v.x.abs(), v.y, v.z);
    if y > 8. || row.abs() > 1 {
        return 0.;
    }
    // Clear of the lips, and of the hollow at their corners.
    let lips = Vec2::new(x / 25., (y + 67.5) / 8.5).length();
    let clear = ramp((lips - 0.86) / 0.22);
    let front = ramp((z + 12.) / 16.);
    let lip = gauss((x - 9.) / 13., 0.)
        * ramp((y + 64.5) / 3.)
        // Under the wings of the nose there is none.
        * ramp((-47. - 0.44 * x - y) / 6.)
        * ramp((31. - x) / 17.)
        * front;
    // It goes on round the corners of the mouth to the chin.
    let round = gauss((x - 27. - 0.10 * (y + 60.).abs()) / 6.5, 0.)
        * ramp((-y - 53.) / 10.)
        * ramp((y + 97.) / 12.)
        * front;
    let chin = ramp((34. - x) / 17.)
        * ramp((-y - 77.) / 9.)
        * ramp((y + 122.) / 10.)
        * ramp((z + 34.) / 12.);
    let patch = gauss(x / 6.5, (y + 80.) / 5.) * front;
    // Its upper edge runs from the ear to the corner of the mouth, and the
    // lower one along the throat.
    let edge = if x < 58. {
        -73. + 34. * ramp((x - 24.) / 36.)
    } else {
        -39. + 40. * ramp((x - 58.) / 17.)
    };
    let cheeks = ramp((edge + 3. - y) / 17.)
        * ramp((y + 121.) / 12.)
        * ramp((x - 17.) / 9.)
        * ramp((z + 68.) / 9.)
        * ramp((80. - x) / 5.);
    let all = (b.lip * lip)
        .max(b.lip.min(b.chin) * round)
        .max(b.chin * chin.max(0.8 * patch))
        .max(b.cheeks * cheeks);
    all * clear
}

/// Where the skin of a shaven man is darker, 0 to 1.
pub(super) fn shadow(b: &Beard, v: Vec3, row: i16) -> f32 {
    if b.shade == 0. {
        return 0.;
    }
    let whole = Beard {
        cheeks: 0.85,
        chin: 1.,
        lip: 0.85,
        ..*b
    };
    b.shade * growth(&whole, v, row)
}

impl Face {
    /// Lays the layers over the face that was built first into `m`.
    pub(super) fn beard<const MOTION: bool>(&self, m: &mut Paint, c: &Palette) {
        let b = self.p.beard();
        if b.long <= 0. {
            return;
        }
        let thick: Vec<f32> = POINTS
            .iter()
            .enumerate()
            .map(|(i, q)| growth(&b, self.rest(i), q[10]))
            .collect();
        // One number for each point it stands on, in the order they come.
        let mut own = vec![u32::MAX; POINTS.len()];
        let mut roots = Vec::new();
        let mut quads = Vec::new();
        for q in anatomy::QUADS.iter() {
            let q = q.map(usize::from);
            if q.iter().filter(|&&i| thick[i] >= 0.02).count() < 2 {
                continue;
            }
            quads.push(q.map(|i| {
                if own[i] == u32::MAX {
                    own[i] = roots.len() as u32;
                    roots.push(i);
                }
                own[i]
            }));
        }
        let ink = c.hair * 0.86 + tone(0x2a1a12) * 0.16;
        let uv = Surface::Hair.uv(0.5, 0.5);
        for k in 1..=LAYERS {
            let first = m.xyz.len() as u32;
            let h = k as f32 / LAYERS as f32;
            for &i in &roots {
                let (p, n) = (Vec3::from(m.xyz[i]), Vec3::from(m.normals[i]));
                let at = self.rest(i);
                // Long hair hangs: more at the chin than on the cheeks.
                let low = ramp((-at.y - 60.) / 40.);
                let long = b.long * 0.001 * thick[i].powf(0.7) * (0.55 + 0.45 * low);
                let hang = 0.95 * low * h * ramp((b.long - 4.) / 12.);
                let way = n * (1. - 0.45 * hang) - Vec3::Y * hang;
                m.xyz.push((p + way * (long * h)).to_array());
                let turned = (n - Vec3::Y * (0.25 * hang)).normalize_or(n);
                m.normals.push(turned.to_array());
                if !MOTION {
                    m.uv.push(uv);
                    // The shader reads the layer, and how thick it stands.
                    m.colors.push(
                        ink.extend(1. + k as f32 + 0.9 * thick[i].min(1.))
                            .to_array(),
                    );
                }
            }
            if !MOTION {
                for &i in &roots {
                    // Unrolled round the jaw, in millimetres.
                    let v = self.rest(i);
                    let round = v.x.abs() + 0.9 * (10. - v.z).max(0.);
                    m.plain.push([round.copysign(v.x), v.y]);
                }
                for [a, b, c, d] in &quads {
                    m.indices.extend([a, b, c, a, c, d].map(|&i| first + i));
                }
            }
        }
    }
}

#[test]
fn a_beard_leaves_the_lips_free_and_goes_with_the_jaw() {
    let mut p = profile::generate(preview_engine(true).world(), profile::SEED)[&direct::actor(1)];
    p.broad = true;
    p.sliders[profile::BEARD] = 100;
    let b = p.beard();
    let skin = |open: f32| {
        let mut m = Paint::default();
        Face::new(p)
            .with(Expression { open, ..default() })
            .skin(&mut m, &Palette::new(p));
        m
    };
    let (shut, open) = (skin(0.), skin(1.));
    let hairs: Vec<_> = (0..shut.xyz.len())
        .filter(|&i| shut.colors[i][3] > 2.)
        .collect();
    assert!(hairs.len() > 1000 && hairs.len() < 9000, "{}", hairs.len());
    assert_eq!(shut.xyz.len(), open.xyz.len());
    assert_eq!(shut.plain.len(), shut.xyz.len());
    assert!(
        hairs
            .iter()
            .any(|&i| shut.xyz[i][1] - open.xyz[i][1] > 0.005)
    );
    for (i, q) in POINTS.iter().enumerate() {
        let v = Face::new(p).rest(i);
        let much = growth(&b, v, q[10]);
        assert!((0. ..=1.).contains(&much));
        assert!(q[10].abs() < 2 && v.y < 8. || much == 0.);
    }
    p.sliders[profile::BEARD] = 0;
    let mut bare = Paint::default();
    Face::new(p).skin(&mut bare, &Palette::new(p));
    assert!(bare.xyz.len() < shut.xyz.len());
}
