use rand::{Rng, RngExt};

/// Picks a choice with a probability proportional to its weight, or `None` if every weight is `0`.
pub fn choose_weighted<T, I, R>(choices: I, rng: &mut R) -> Option<T>
where
    I: Iterator<Item = (T, u64)> + Clone,
    R: Rng + ?Sized,
{
    let total: u128 = choices.clone().map(|(_, weight)| u128::from(weight)).sum();
    if total == 0 {
        return None;
    }
    let mut target = rng.random_range(0..total);
    choices
        .filter(|&(_, weight)| weight > 0)
        .find(|&(_, weight)| {
            let weight = u128::from(weight);
            if target < weight {
                true
            } else {
                target -= weight;
                false
            }
        })
        .map(|(choice, _)| choice)
}

/// Picks a choice with equal probability, or `None` if there is none.
pub fn choose_uniform<T, I, R>(choices: I, rng: &mut R) -> Option<T>
where
    I: Iterator<Item = T> + Clone,
    R: Rng + ?Sized,
{
    choose_weighted(choices.map(|choice| (choice, 1)), rng)
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    #[test]
    fn empty_or_zero_weights_give_none() {
        let mut rng = StdRng::seed_from_u64(0);
        assert_eq!(
            choose_weighted(std::iter::empty::<(u8, u64)>(), &mut rng),
            None
        );
        assert_eq!(
            choose_weighted([('a', 0), ('b', 0)].into_iter(), &mut rng),
            None
        );
        assert_eq!(choose_uniform(std::iter::empty::<u8>(), &mut rng), None);
    }

    #[test]
    fn never_picks_a_zero_weight() {
        let mut rng = StdRng::seed_from_u64(1);
        for _ in 0..1000 {
            let choice = choose_weighted([('a', 0), ('b', 5), ('c', 0)].into_iter(), &mut rng);
            assert_eq!(choice, Some('b'));
        }
    }

    #[test]
    fn follows_the_weights() {
        let mut rng = StdRng::seed_from_u64(2);
        let mut counts = [0u32; 2];
        for _ in 0..10_000 {
            let index = choose_weighted([(0, 1), (1, 3)].into_iter(), &mut rng).unwrap();
            counts[index] += 1;
        }
        let ratio = f64::from(counts[1]) / f64::from(counts[0]);
        assert!((2.5..3.5).contains(&ratio), "ratio {ratio}");
    }

    #[test]
    fn handles_huge_weights() {
        let mut rng = StdRng::seed_from_u64(3);
        let choices = [('a', u64::MAX), ('b', u64::MAX), ('c', u64::MAX)];
        let mut seen = [false; 3];
        for _ in 0..1000 {
            let choice = choose_weighted(choices.into_iter(), &mut rng).unwrap();
            seen[usize::from(choice as u8 - b'a')] = true;
        }
        assert_eq!(seen, [true; 3]);
    }

    #[test]
    fn uniform_covers_every_choice() {
        let mut rng = StdRng::seed_from_u64(4);
        let mut seen = [false; 5];
        for _ in 0..1000 {
            seen[choose_uniform(0..5usize, &mut rng).unwrap()] = true;
        }
        assert_eq!(seen, [true; 5]);
    }
}
