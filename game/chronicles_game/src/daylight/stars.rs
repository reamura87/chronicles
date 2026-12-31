//! Procedural J2000 astronomical sky: real star catalog (64 bright stars across
//! 14 iconic constellations), sidereal rotation by `GameDate`, hour, latitude
//! and longitude, date-driven Moon phase & orbit, and an equirectangular
//! procedural Milky Way background. 100% code-generated, zero image files.
use super::*;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};
use std::f64::consts::{PI as PI64, TAU as TAU64};

// Encasing the GPU types also scopes the lint to ShaderType's generated checks.
#[allow(dead_code)]
mod uniforms {
    use super::*;

    /// GPU uniform describing the instantaneous orientation of the J2000 equatorial
    /// frame in world coordinates (`East = +X, Up = +Y, South = +Z, North = -Z`),
    /// twinkle clock, star visibility, and lunar position/phase.
    #[derive(Clone, Copy, Debug, Default, ShaderType)]
    pub(crate) struct CelestialUniform {
        /// `(eq_x.x, eq_x.y, eq_x.z, twinkle_time)`
        pub eq_x: Vec4,
        /// `(eq_y.x, eq_y.y, eq_y.z, star_visibility)`
        pub eq_y: Vec4,
        /// `(eq_z.x, eq_z.y, eq_z.z, moon_phase_0_1)`
        pub eq_z: Vec4,
        /// `(moon_dir.x, moon_dir.y, moon_dir.z, moon_illum_0_1)`
        pub moon: Vec4,
    }

    /// GPU uniform holding 64 real J2000 catalog stars in equatorial unit vectors
    /// with visual intensity and spectral linear RGB color.
    #[derive(Clone, Debug, ShaderType)]
    pub(crate) struct StarCatalog {
        pub pos_mag: [Vec4; 64],
        pub col_seed: [Vec4; 64],
    }
}
pub(crate) use uniforms::{CelestialUniform, StarCatalog};

/// Convert Gregorian calendar `date` and fractional UTC-like `hour` (`0..24`)
/// to astronomical Julian Day (J2000.0 = `2000-01-01 12:00` -> `2451545.0`).
pub fn julian_day(date: GameDate, hour: f32) -> f64 {
    let mut y = date.year;
    let mut m = i64::from(date.month);
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let a = y.div_euclid(100);
    let b = 2 - a + a.div_euclid(4);
    let d = f64::from(date.day) + f64::from(hour) / 24.0;
    (365.25 * (y + 4716) as f64).floor()
        + (30.6001 * (m + 1) as f64).floor()
        + d
        + b as f64
        - 1524.5
}

/// Local Apparent/Mean Sidereal Time in radians `[0, 2π)` for `date`, `hour`,
/// and east-positive longitude in degrees.
pub fn local_sidereal_rad(date: GameDate, hour: f32, lon_deg: f64) -> f32 {
    let jd = julian_day(date, hour);
    let d = jd - 2451545.0;
    let gmst_deg = (280.46061837 + 360.98564736629 * d).rem_euclid(360.0);
    let lst_deg = (gmst_deg + lon_deg).rem_euclid(360.0);
    (lst_deg * PI64 / 180.0) as f32
}

/// Orthonormal basis `(e_x, e_y, e_z)` transforming a J2000 equatorial unit
/// vector `(X_eq, Y_eq, Z_eq)` into world direction (`+X East, +Y Up, +Z South, -Z North`).
pub fn celestial_basis(lst: f32, lat_deg: f32) -> (Vec3, Vec3, Vec3) {
    let lat = lat_deg.to_radians();
    let (sin_lat, cos_lat) = lat.sin_cos();
    let (sin_lst, cos_lst) = lst.sin_cos();
    let p_north = Vec3::new(0., sin_lat, -cos_lat);
    let p_meridian = Vec3::new(0., cos_lat, sin_lat);
    let p_east = Vec3::X;
    let e_x = (cos_lst * p_meridian - sin_lst * p_east).normalize();
    let e_y = (sin_lst * p_meridian + cos_lst * p_east).normalize();
    let e_z = p_north.normalize();
    (e_x, e_y, e_z)
}

/// Approximate lunar world direction, synodic phase (`0..1`, `0` = New, `0.5` = Full),
/// and illuminated fraction (`0..1`) from `date` and `hour`.
pub fn moon_state(date: GameDate, hour: f32, eq_x: Vec3, eq_y: Vec3, eq_z: Vec3) -> (Vec3, f32, f32) {
    const SYNODIC_MONTH: f64 = 29.530_588_853;
    const NEW_MOON_EPOCH_JD: f64 = 2_451_550.097_65;
    const DRACONIC_MONTH: f64 = 27.212_220;
    const SIDEREAL_MONTH: f64 = 27.321_661;
    const INCLINATION_RAD: f64 = 5.145 * PI64 / 180.0;
    const OBLIQUITY_RAD: f64 = 23.439_3 * PI64 / 180.0;

    let jd = julian_day(date, hour);
    let d = jd - 2451545.0;
    let phase = ((jd - NEW_MOON_EPOCH_JD) / SYNODIC_MONTH).rem_euclid(1.0);
    let illum = 0.5 * (1.0 - (TAU64 * phase).cos());

    // Ecliptic longitude & latitude of the Moon.
    let lon_ecl = (218.316 * PI64 / 180.0) + TAU64 * (d / SIDEREAL_MONTH);
    let arg_lat = (93.272 * PI64 / 180.0) + TAU64 * (d / DRACONIC_MONTH);
    let lat_ecl = INCLINATION_RAD * arg_lat.sin();

    let (sin_l, cos_l) = lon_ecl.sin_cos();
    let (sin_b, cos_b) = lat_ecl.sin_cos();
    let (sin_e, cos_e) = OBLIQUITY_RAD.sin_cos();

    let x_ecl = cos_b * cos_l;
    let y_ecl = cos_b * sin_l;
    let z_ecl = sin_b;

    let x_eq = x_ecl as f32;
    let y_eq = (y_ecl * cos_e - z_ecl * sin_e) as f32;
    let z_eq = (y_ecl * sin_e + z_ecl * cos_e) as f32;

    let world = (eq_x * x_eq + eq_y * y_eq + eq_z * z_eq).normalize_or(Vec3::Y);
    (world, phase as f32, illum as f32)
}

/// Build the per-frame `CelestialUniform` for the current calendar date, hour,
/// observer coordinates, solar altitude `sun_y`, cloud cover, and twinkle clock.
pub fn celestial_uniform(
    date: GameDate,
    hour: f32,
    lat_deg: f32,
    lon_deg: f64,
    sun_y: f32,
    cloud: f32,
    twinkle_time: f32,
) -> CelestialUniform {
    let lst = local_sidereal_rad(date, hour, lon_deg);
    let (e_x, e_y, e_z) = celestial_basis(lst, lat_deg);
    let (moon_dir, moon_phase, moon_illum) = moon_state(date, hour, e_x, e_y, e_z);
    let star_vis = (1.0 - smooth((sun_y + 0.04) / 0.16)) * (1.0 - 0.65 * cloud.clamp(0., 1.));
    CelestialUniform {
        eq_x: e_x.extend(twinkle_time),
        eq_y: e_y.extend(star_vis),
        eq_z: e_z.extend(moon_phase),
        moon: moon_dir.extend(moon_illum),
    }
}

/// Convert right ascension (`hours`), declination (`degrees`) to J2000 unit vector.
fn eq_dir(ra_hours: f32, dec_deg: f32) -> Vec3 {
    let ra = ra_hours * (TAU / 24.0);
    let dec = dec_deg.to_radians();
    let (sin_d, cos_d) = dec.sin_cos();
    let (sin_r, cos_r) = ra.sin_cos();
    Vec3::new(cos_d * cos_r, cos_d * sin_r, sin_d).normalize()
}

/// Approximate blackbody linear RGB tint from stellar B-V color index (`-0.3` blue .. `+1.8` red).
fn bv_to_linear_rgb(bv: f32) -> Vec3 {
    let t = (bv.clamp(-0.35, 1.85) + 0.35) / 2.20;
    let blue = Vec3::new(0.62, 0.78, 1.00);
    let white = Vec3::new(0.98, 0.99, 1.00);
    let gold = Vec3::new(1.00, 0.86, 0.64);
    let red = Vec3::new(1.00, 0.56, 0.34);
    let c = if t < 0.30 {
        blue.lerp(white, t / 0.30)
    } else if t < 0.65 {
        white.lerp(gold, (t - 0.30) / 0.35)
    } else {
        gold.lerp(red, (t - 0.65) / 0.35)
    };
    c.clamp(Vec3::ZERO, Vec3::ONE)
}

/// Apparent visual magnitude -> shader linear brightness.
fn mag_intensity(mag: f32) -> f32 {
    // Sirius (-1.46) ~ 2.4, Vega (0.03) ~ 1.35, Polaris (1.98) ~ 0.68, mag 3.2 ~ 0.44
    (1.38 * 10.0_f32.powf(-0.18 * mag)).clamp(0.32, 2.6)
}

/// 64 real J2000 catalog stars forming 14 recognizable constellations:
/// `(RA hours, Dec deg, apparent mag, B-V index)`.
const CATALOG_STARS: [(f32, f32, f32, f32); 64] = [
    // Orion (7): Betelgeuse, Rigel, Bellatrix, Mintaka, Alnilam, Alnitak, Saiph
    (5.9195, 7.4071, 0.45, 1.85),
    (5.2423, -8.2016, 0.18, -0.03),
    (5.4189, 6.3497, 1.64, -0.22),
    (5.5334, -0.2991, 2.25, -0.22),
    (5.6036, -1.2019, 1.69, -0.19),
    (5.6793, -1.9426, 1.74, -0.21),
    (5.7959, -9.6696, 2.07, -0.18),
    // Crux & Centaurus (6): Acrux, Mimosa, Gacrux, Imai, Alpha Centauri, Hadar
    (12.4433, -63.0991, 0.77, -0.24),
    (12.7953, -59.6888, 1.25, -0.23),
    (12.5194, -57.1132, 1.59, 1.59),
    (12.2524, -58.7489, 2.79, -0.19),
    (14.6601, -60.8340, -0.01, 0.71),
    (14.0637, -60.3730, 0.61, -0.23),
    // Ursa Major / Big Dipper (7): Dubhe, Merak, Phecda, Megrez, Alioth, Mizar, Alkaid
    (11.0621, 61.7510, 1.81, 1.07),
    (11.0307, 56.3824, 2.34, -0.02),
    (11.8972, 53.6948, 2.41, 0.00),
    (12.2571, 57.0326, 3.32, 0.08),
    (12.9005, 55.9598, 1.76, -0.02),
    (13.3988, 54.9254, 2.23, 0.02),
    (13.7923, 49.3133, 1.85, -0.19),
    // Ursa Minor (2): Polaris, Kochab
    (2.5303, 89.2641, 1.98, 0.60),
    (14.8451, 74.1555, 2.07, 1.47),
    // Cassiopeia (5): Schedar, Caph, Gamma Cas, Ruchbah, Segin
    (0.6751, 56.5373, 2.24, 1.17),
    (0.1529, 59.1498, 2.28, 0.34),
    (0.9451, 60.7167, 2.15, -0.15),
    (1.4303, 60.2353, 2.66, 0.13),
    (1.9066, 63.6701, 3.35, -0.15),
    // Scorpius (7): Antares, Graffias, Dschubba, Epsilon Sco, Sargas, Shaula, Kappa Sco
    (16.4901, -26.4320, 1.06, 1.83),
    (16.0906, -19.8055, 2.56, -0.07),
    (16.0056, -22.6217, 2.29, -0.12),
    (16.8361, -34.2932, 2.29, 1.15),
    (17.6219, -42.9978, 1.86, 0.40),
    (17.5601, -37.1038, 1.62, -0.22),
    (17.7081, -39.0299, 2.39, -0.22),
    // Cygnus / Northern Cross (5): Deneb, Sadr, Gienah Cyg, Delta Cyg, Albireo
    (20.6905, 45.2803, 1.25, 0.09),
    (20.3705, 40.2567, 2.23, 0.67),
    (20.7702, 33.9703, 2.48, 1.03),
    (19.7496, 45.1308, 2.86, -0.03),
    (19.5120, 27.9597, 3.05, 1.13),
    // Summer Triangle (2): Vega, Altair
    (18.6156, 38.7837, 0.03, 0.00),
    (19.8464, 8.8683, 0.76, 0.22),
    // Canis Major & Minor (4): Sirius, Adhara, Wezen, Procyon
    (6.7525, -16.7161, -1.46, 0.00),
    (6.9771, -28.9721, 1.50, -0.21),
    (7.1399, -26.3932, 1.83, 0.67),
    (7.6550, 5.2250, 0.40, 0.42),
    // Taurus & Pleiades (3): Aldebaran, Elnath, Alcyone
    (4.5987, 16.5093, 0.87, 1.54),
    (5.4382, 28.6075, 1.65, -0.13),
    (3.7914, 24.1051, 2.85, -0.09),
    // Gemini (3): Pollux, Castor, Alhena
    (7.7553, 28.0262, 1.16, 1.00),
    (7.5767, 31.8883, 1.58, 0.03),
    (6.6285, 16.3993, 1.93, 0.00),
    // Leo (4): Regulus, Denebola, Algieba, Zosma
    (10.1395, 11.9672, 1.36, -0.11),
    (11.8177, 14.5721, 2.14, 0.09),
    (10.3329, 19.8415, 2.01, 1.15),
    (11.2351, 20.5237, 2.56, 0.12),
    // Pegasus Square (4): Markab, Scheat, Algenib, Alpheratz
    (23.0793, 15.2053, 2.49, -0.04),
    (23.0629, 28.0828, 2.44, 1.67),
    (0.2206, 15.1836, 2.83, -0.23),
    (0.1398, 29.0904, 2.07, -0.11),
    // Bright Navigation Anchors (5): Canopus, Arcturus, Capella, Spica, Fomalhaut
    (6.3992, -52.6957, -0.62, 0.15),
    (14.2610, 19.1824, -0.05, 1.23),
    (5.2782, 45.9980, 0.08, 0.80),
    (13.4199, -11.1613, 0.98, -0.23),
    (22.9608, -29.6222, 1.17, 0.09),
];

/// Populate the GPU `StarCatalog` uniform from `CATALOG_STARS`.
pub(crate) fn catalog() -> StarCatalog {
    let mut pos_mag = [Vec4::ZERO; 64];
    let mut col_seed = [Vec4::ZERO; 64];
    for (i, &(ra_h, dec_deg, mag, bv)) in CATALOG_STARS.iter().enumerate() {
        let dir = eq_dir(ra_h, dec_deg);
        let col = bv_to_linear_rgb(bv);
        let phase = (i as f32 * 2.399_963_2).rem_euclid(TAU);
        pos_mag[i] = dir.extend(mag_intensity(mag));
        col_seed[i] = col.extend(phase);
    }
    StarCatalog { pos_mag, col_seed }
}

fn hash3(ix: i32, iy: i32, iz: i32, seed: u32) -> f32 {
    let mut h = (ix as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((iy as u32).wrapping_mul(668_265_263))
        .wrapping_add((iz as u32).wrapping_mul(2_147_483_647))
        .wrapping_add(seed.wrapping_mul(1_274_126_177));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

fn noise3(p: Vec3, seed: u32) -> f32 {
    let i = p.floor().as_ivec3();
    let f = p - p.floor();
    let u = f * f * (Vec3::splat(3.) - 2. * f);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c000 = hash3(i.x, i.y, i.z, seed);
    let c100 = hash3(i.x + 1, i.y, i.z, seed);
    let c010 = hash3(i.x, i.y + 1, i.z, seed);
    let c110 = hash3(i.x + 1, i.y + 1, i.z, seed);
    let c001 = hash3(i.x, i.y, i.z + 1, seed);
    let c101 = hash3(i.x + 1, i.y, i.z + 1, seed);
    let c011 = hash3(i.x, i.y + 1, i.z + 1, seed);
    let c111 = hash3(i.x + 1, i.y + 1, i.z + 1, seed);
    let x00 = mix(c000, c100, u.x);
    let x10 = mix(c010, c110, u.x);
    let x01 = mix(c001, c101, u.x);
    let x11 = mix(c011, c111, u.x);
    mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z)
}

fn fbm3(p: Vec3, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.52;
    let mut freq = 1.0;
    for k in 0..4u32 {
        sum += amp * noise3(p * freq, seed + k * 37);
        freq *= 2.03;
        amp *= 0.48;
    }
    sum
}

/// Generate a procedural `1024 × 512` `Rgba8Unorm` equirectangular J2000 Milky Way
/// sky map once at startup. RGB holds linear skyglow; A holds faint-star density boost.
pub(crate) fn generate_milky_way() -> Image {
    const W: usize = 1024;
    const H: usize = 512;

    // North Galactic Pole: RA 192.8595°, Dec +27.1283°
    let ngp = eq_dir(192.8595 / 15.0, 27.1283);
    // Galactic Center: RA 266.405°, Dec -28.936°
    let gc = eq_dir(266.405 / 15.0, -28.936);
    let lmc = eq_dir(5.39, -69.76);
    let smc = eq_dir(0.88, -72.80);
    let m31 = eq_dir(0.712, 41.269);
    let m42 = eq_dir(5.588, -5.391);
    let m45 = eq_dir(3.791, 24.105);

    let rows: Vec<usize> = (0..H).collect();
    let pixels = crate::landscape::parallel(&rows, |&y| {
        let mut row = Vec::with_capacity(W * 4);
        let v = (y as f32 + 0.5) / H as f32;
        let dec = (0.5 - v) * std::f32::consts::PI;
        let (sin_d, cos_d) = dec.sin_cos();

        for x in 0..W {
            let u = (x as f32 + 0.5) / W as f32;
            let ra = u * TAU;
            let (sin_r, cos_r) = ra.sin_cos();
            let dir = Vec3::new(cos_d * cos_r, cos_d * sin_r, sin_d);

            let gal_lat = dir.dot(ngp);
            let gc_dot = (dir.dot(gc) * 0.5 + 0.5).clamp(0., 1.);
            let bulge = gc_dot.powf(4.8);

            let warp = (fbm3(dir * 2.6, 11) - 0.5) * 0.055;
            let lat_w = (gal_lat + warp).abs();

            // Thin disk + broader warm Sagittarius core bulge.
            let disk = (-(lat_w / (0.105 + 0.075 * bulge)).powi(2)).exp();
            let outer = (-(lat_w / 0.28).powi(2)).exp() * 0.34;
            let structure = fbm3(dir * 5.8 + Vec3::splat(1.7), 53);
            let fine_cloud = fbm3(dir * 13.5 + Vec3::new(3.1, -1.4, 2.2), 97);

            // Dark Great Rift dust lanes running along the inner galactic equator.
            let rift_band = (-(gal_lat / 0.055).powi(2)).exp();
            let rift_n = smooth((fbm3(dir * 8.4 + Vec3::new(-2.3, 4.1, 0.7), 149) - 0.43) / 0.28);
            let dust = rift_band * rift_n * (0.48 + 0.42 * gc_dot.powf(1.8));

            let core_glow = (-(lat_w / 0.19).powi(2)).exp() * bulge * 1.45;
            let lum = ((disk * (0.42 + 0.85 * structure) + outer * (0.55 + 0.45 * fine_cloud) + core_glow)
                * (1.0 - 0.72 * dust))
                .clamp(0., 1.8);

            let cool_arm = Vec3::new(0.24, 0.33, 0.56);
            let warm_core = Vec3::new(0.86, 0.68, 0.48);
            let mut col = cool_arm.lerp(warm_core, (bulge * 1.15 + 0.12 * structure).clamp(0., 1.)) * lum * 0.46;

            // Deep-sky objects: LMC, SMC, Andromeda, Orion Nebula, Pleiades.
            let lmc_g = smooth((dir.dot(lmc) - 0.9945) / 0.0055);
            let smc_g = smooth((dir.dot(smc) - 0.9970) / 0.0030);
            let m31_g = smooth((dir.dot(m31) - 0.9985) / 0.0015);
            let m42_g = smooth((dir.dot(m42) - 0.9990) / 0.0010);
            let m45_g = smooth((dir.dot(m45) - 0.9982) / 0.0018);

            col += Vec3::new(0.45, 0.54, 0.78) * (lmc_g * (0.28 + 0.20 * fine_cloud) + smc_g * 0.18);
            col += Vec3::new(0.72, 0.66, 0.56) * m31_g * 0.22;
            col += Vec3::new(0.82, 0.42, 0.62) * m42_g * 0.24;
            col += Vec3::new(0.38, 0.60, 0.96) * m45_g * 0.22;

            let star_boost = ((disk * (0.7 + 0.5 * structure) + outer * 0.6 + core_glow * 0.45)
                * (1.0 - 0.55 * dust))
                .clamp(0., 1.);

            row.extend_from_slice(&[
                (col.x.clamp(0., 1.) * 255.) as u8,
                (col.y.clamp(0., 1.) * 255.) as u8,
                (col.z.clamp(0., 1.) * 255.) as u8,
                (star_boost * 255.) as u8,
            ]);
        }
        row
    })
    .concat();

    let mut img = Image::new(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn julian_day_matches_j2000_epoch() {
        let j2000 = GameDate::new(2000, 1, 1).unwrap();
        let jd = julian_day(j2000, 12.0);
        assert!((jd - 2_451_545.0).abs() < 1e-4, "expected 2451545.0, got {jd}");
    }

    #[test]
    fn sidereal_time_shifts_by_hour_day_and_season() {
        let d0 = GameDate::new(2026, 3, 21).unwrap();
        let d1 = GameDate::new(2026, 3, 22).unwrap();
        let d6m = GameDate::new(2026, 9, 21).unwrap();
        let wrap_deg = |a: f32, b: f32| {
            ((b - a).to_degrees() + 540.0).rem_euclid(360.0) - 180.0
        };

        let s0 = local_sidereal_rad(d0, 22.0, 0.0);
        let s1h = local_sidereal_rad(d0, 23.0, 0.0);
        let s1d = local_sidereal_rad(d1, 22.0, 0.0);
        let s6m = local_sidereal_rad(d6m, 22.0, 0.0);

        assert!((wrap_deg(s0, s1h) - 15.041).abs() < 0.05);
        assert!((wrap_deg(s0, s1d) - 0.986).abs() < 0.05);
        assert!((wrap_deg(s0, s6m).abs() - 180.0).abs() < 6.0);
    }

    #[test]
    fn celestial_basis_is_orthonormal_and_anchors_polaris() {
        let lat = 35.0_f32;
        let (ex, ey, ez) = celestial_basis(1.2, lat);
        assert!((ex.length() - 1.0).abs() < 1e-5);
        assert!((ey.length() - 1.0).abs() < 1e-5);
        assert!((ez.length() - 1.0).abs() < 1e-5);
        assert!(ex.dot(ey).abs() < 1e-5);
        assert!(ex.dot(ez).abs() < 1e-5);
        assert!(ey.dot(ez).abs() < 1e-5);

        // Star rises in East (+X), peaks on south meridian, sets in West (-X).
        let (e_rise, _, _) = celestial_basis(-std::f32::consts::FRAC_PI_2, 0.0);
        let (e_peak, _, _) = celestial_basis(0.0, 0.0);
        let (e_set, _, _) = celestial_basis(std::f32::consts::FRAC_PI_2, 0.0);
        assert!(e_rise.x > 0.99 && e_peak.y > 0.99 && e_set.x < -0.99);

        // Polaris stays fixed at the North Celestial Pole with altitude matching latitude.
        let polaris = eq_dir(2.5303, 89.2641);
        let alt_a = (ex * polaris.x + ey * polaris.y + ez * polaris.z).y.asin().to_degrees();
        let (ex2, ey2, ez2) = celestial_basis(3.9, lat);
        let alt_b = (ex2 * polaris.x + ey2 * polaris.y + ez2 * polaris.z).y.asin().to_degrees();
        assert!((alt_a - lat).abs() < 1.0);
        assert!((alt_b - lat).abs() < 1.0);
    }

    #[test]
    fn moon_phase_cycles_from_new_to_full() {
        let (ex, ey, ez) = celestial_basis(0.0, 0.0);
        let new_m = GameDate::new(2000, 1, 6).unwrap();
        let full_m = GameDate::new(2000, 1, 21).unwrap();
        let (_, _, illum_new) = moon_state(new_m, 18.0, ex, ey, ez);
        let (_, _, illum_full) = moon_state(full_m, 6.0, ex, ey, ez);
        assert!(illum_new < 0.05, "expected near new moon, got {illum_new}");
        assert!(illum_full > 0.95, "expected near full moon, got {illum_full}");
    }

    #[test]
    fn catalog_has_unit_vectors_and_orion_belt_alignment() {
        let cat = catalog();
        for star in cat.pos_mag.iter().take(64) {
            assert!((star.xyz().length() - 1.0).abs() < 1e-4);
            assert!(star.w > 0.0);
        }
        // Mintaka (3), Alnilam (4), Alnitak (5) align within ~8° (real J2000 bend ~7.6°).
        let a = cat.pos_mag[3].xyz();
        let b = cat.pos_mag[4].xyz();
        let c = cat.pos_mag[5].xyz();
        let dot = (b - a).normalize().dot((c - b).normalize());
        assert!(dot > 0.99, "Orion's belt should align tightly: dot={dot}");
    }

    #[test]
    fn milky_way_texture_is_brighter_at_galactic_center_than_pole() {
        let img = generate_milky_way();
        assert_eq!(img.texture_descriptor.size.width, 1024);
        assert_eq!(img.texture_descriptor.size.height, 512);
        let data = img.data.as_ref().expect("image has pixel data");
        let sample_luma = |ra_h: f32, dec_deg: f32| -> f32 {
            let u = (ra_h / 24.0).rem_euclid(1.0);
            let v = (0.5 - dec_deg.to_radians() / std::f32::consts::PI).clamp(0.0, 0.999);
            let x = (u * 1024.0) as usize;
            let y = (v * 512.0) as usize;
            let idx = (y * 1024 + x) * 4;
            data[idx] as f32 + data[idx + 1] as f32 + data[idx + 2] as f32
        };
        let gc = sample_luma(266.405 / 15.0, -28.936);
        let ngp = sample_luma(192.8595 / 15.0, 27.1283);
        assert!(gc > ngp + 10.0, "expected GC ({gc}) brighter than NGP ({ngp})");
    }
}
