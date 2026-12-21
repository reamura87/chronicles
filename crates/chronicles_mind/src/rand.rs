//! Keyed randomness. Every draw is a pure function of the world seed and a
//! stable key, so outcomes never depend on iteration or thread order.
use chronicles_time::DeterministicRng;

/// FNV-1a over a string, stable across platforms and releases.
pub fn hash_str(text: &str) -> u64 {
    let mut state = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        state ^= u64::from(byte);
        state = state.wrapping_mul(0x0100_0000_01b3);
    }
    state
}

fn stream(seed: u64, parts: &[u64]) -> DeterministicRng {
    let bytes: Vec<u8> = parts.iter().flat_map(|part| part.to_le_bytes()).collect();
    DeterministicRng::from_key(seed, &bytes)
}

/// 64 random bits.
pub fn bits(seed: u64, parts: &[u64]) -> u64 {
    stream(seed, parts).next_u64()
}

/// Uniform value in `[0, 1)`.
pub fn roll(seed: u64, parts: &[u64]) -> f32 {
    stream(seed, parts).next_f64() as f32
}

/// Uniform value in `[-1, 1)`.
pub fn signed(seed: u64, parts: &[u64]) -> f32 {
    roll(seed, parts) * 2.0 - 1.0
}

/// Index in `0..len`. `len` must be positive.
pub fn index(seed: u64, parts: &[u64], len: usize) -> usize {
    debug_assert!(len > 0);
    (stream(seed, parts).next_u64() % len as u64) as usize
}

pub fn pick<'a, T>(seed: u64, parts: &[u64], items: &'a [T]) -> &'a T {
    &items[index(seed, parts, items.len())]
}

/// Bell-shaped value in `[0, 1]` centred on `mean`, built from three draws.
pub fn around(seed: u64, parts: &[u64], mean: f32, spread: f32) -> f32 {
    let mut rng = stream(seed, parts);
    let noise = (0..3).map(|_| rng.next_f64() as f32).sum::<f32>() / 3.0 - 0.5;
    (mean + noise * 2.0 * spread).clamp(0.0, 1.0)
}

pub fn clamp01(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_are_keyed_and_repeatable() {
        assert_eq!(roll(7, &[1, 2]), roll(7, &[1, 2]));
        assert_ne!(roll(7, &[1, 2]), roll(7, &[2, 1]));
        assert_ne!(roll(7, &[1]), roll(8, &[1]));
        for k in 0..200 {
            let value = around(3, &[k], 0.5, 0.3);
            assert!((0.0..=1.0).contains(&value));
        }
        assert_eq!(hash_str("abc"), hash_str("abc"));
    }
}
