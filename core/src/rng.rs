//! A small generator (SplitMix64). Fine for dice, not for secrets.

pub struct Rng(u64);

impl Rng {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A whole number from `low` to `high`, both included, in either order.
    pub fn between(&mut self, low: i64, high: i64) -> i64 {
        let (low, high) = (low.min(high), low.max(high));
        let span = (i128::from(high) - i128::from(low) + 1) as u128;
        let offset = u128::from(self.next()) % span;
        (i128::from(low) + offset as i128) as i64
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let last = i64::try_from(items.len()).ok()?.checked_sub(1)?;
        (last >= 0).then(|| &items[self.between(0, last) as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_in_range_and_reaches_both_ends() {
        let mut rng = Rng::new(7);
        let rolls: Vec<i64> = (0..2000).map(|_| rng.between(6, 1)).collect();
        assert!(rolls.iter().all(|roll| (1..=6).contains(roll)));
        assert!((1..=6).all(|face| rolls.contains(&face)));
    }

    #[test]
    fn survives_extremes() {
        let mut rng = Rng::new(1);
        rng.between(i64::MIN, i64::MAX);
        assert_eq!(rng.between(5, 5), 5);
        assert_eq!(rng.pick::<u8>(&[]), None);
    }
}
