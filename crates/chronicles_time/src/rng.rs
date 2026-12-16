
#[derive(Debug, Clone)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);

        let mut z = self.state;

        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);

        z ^ (z >> 31)
    }

    pub fn next_f64(&mut self) -> f64 {
        let value = self.next_u64() >> 11;
        value as f64 / ((1_u64 << 53) as f64)
    }

    pub fn range_u32(&mut self, start: u32, end: u32) -> u32 {
        assert!(start < end, "Invalid random range");

        let range = (end - start) as u64;
        let threshold = range.wrapping_neg() % range;

        loop {
            let value = self.next_u64();

            if value >= threshold {
                return start + (value % range) as u32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_produces_same_sequence() {
        let mut first = DeterministicRng::new(12345);
        let mut second = DeterministicRng::new(12345);

        for _ in 0..100 {
            assert_eq!(first.next_u64(), second.next_u64());
        }
    }

    #[test]
    fn different_seeds_produce_different_sequences() {
        let mut first = DeterministicRng::new(12345);
        let mut second = DeterministicRng::new(54321);

        assert_ne!(first.next_u64(), second.next_u64());
    }

    #[test]
    fn random_range_respects_bounds() {
        let mut rng = DeterministicRng::new(42);

        for _ in 0..1000 {
            let value = rng.range_u32(10, 20);

            assert!((10..20).contains(&value));
        }
    }
}
