//! A horse from the bones outwards. [`rig`] has its joints, [`flesh`] lays
//! the muscles over them and draws one skin round it all, [`coat`] gives it
//! its colour, [`hair`] its mane and tail and [`tack`] what people put on it.
//! [`gait`] moves it over real ground with its hooves planted, and [`voice`]
//! works out what it sounds like.
//!
//! Metres and seconds. A horse looks along +Z, +Y is up and +X its left.
pub mod coat;
pub mod flesh;
pub mod gait;
pub mod hair;
pub mod rig;
pub mod shape;
pub mod tack;
pub mod voice;

/// A number from 0 to 1 that is always the same for the same two.
pub fn unit(seed: u64, key: u64) -> f32 {
    let mut x = seed ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
}

/// The same from -1 to 1.
pub fn signed(seed: u64, key: u64) -> f32 {
    2. * unit(seed, key) - 1.
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// From 0 to 1 without a corner at either end.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Something that changes slowly with `t`, from -1 to 1.
pub fn wander(seed: u64, key: u64, t: f64) -> f32 {
    let i = t.floor();
    let at = |k: f64| {
        signed(
            seed ^ key.wrapping_mul(0x51_7cc1_b727),
            (i + k) as i64 as u64,
        )
    };
    lerp(at(0.), at(1.), smooth((t - i) as f32))
}
