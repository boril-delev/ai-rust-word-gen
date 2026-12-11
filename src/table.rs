use rand::{Rng, RngExt};

use crate::config::SYMBOL_COUNT;
use crate::symbol::Symbol;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndOfWord {
    Allowed,
    Forbidden,
}

impl EndOfWord {
    fn allows(self, symbol: Symbol) -> bool {
        self == Self::Allowed || symbol != Symbol::End
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Table {
    weights: [u64; SYMBOL_COUNT],
}

impl Default for Table {
    fn default() -> Self {
        Self::from_weights([0; SYMBOL_COUNT])
    }
}

impl Table {
    pub fn from_weights(weights: [u64; SYMBOL_COUNT]) -> Self {
        Self { weights }
    }

    pub fn weight(&self, symbol: Symbol) -> u64 {
        self.weights[symbol.index()]
    }

    /// Samples a symbol with probability proportional to its weight, or uniformly if every
    /// candidate has a weight of `0`.
    pub fn sample<R: Rng + ?Sized>(&self, rng: &mut R, end_of_word: EndOfWord) -> Symbol {
        let candidates = Symbol::all().filter(move |&symbol| end_of_word.allows(symbol));
        if candidates.clone().any(|symbol| self.weight(symbol) > 0) {
            weighted_choice(rng, candidates, |symbol| u128::from(self.weight(symbol)))
        } else {
            weighted_choice(rng, candidates, |_| 1)
        }
    }
}

fn weighted_choice<R, I, W>(rng: &mut R, candidates: I, weight: W) -> Symbol
where
    R: Rng + ?Sized,
    I: Iterator<Item = Symbol> + Clone,
    W: Fn(Symbol) -> u128,
{
    let total: u128 = candidates.clone().map(&weight).sum();
    let mut draw = rng.random_range(0..total);
    for symbol in candidates {
        let symbol_weight = weight(symbol);
        if draw < symbol_weight {
            return symbol;
        }
        draw -= symbol_weight;
    }
    unreachable!("the draw is below the total weight of the candidates")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use rand::SeedableRng;
    use rand::rngs::ChaCha8Rng;

    use super::*;
    use crate::symbol::Letter;

    const SEED: u64 = 42;
    const DRAWS: usize = 27_000;

    fn letter(c: char) -> Symbol {
        Symbol::Letter(Letter::from_char(c).unwrap())
    }

    fn table(weights: &[(Symbol, u64)]) -> Table {
        let mut all = [0; SYMBOL_COUNT];
        for &(symbol, weight) in weights {
            all[symbol.index()] = weight;
        }
        Table::from_weights(all)
    }

    fn counts(table: &Table, end_of_word: EndOfWord) -> HashMap<Symbol, usize> {
        let mut rng = ChaCha8Rng::seed_from_u64(SEED);
        let mut counts = HashMap::new();
        for _ in 0..DRAWS {
            *counts
                .entry(table.sample(&mut rng, end_of_word))
                .or_default() += 1;
        }
        counts
    }

    fn fraction(counts: &HashMap<Symbol, usize>, symbol: Symbol) -> f64 {
        counts.get(&symbol).copied().unwrap_or(0) as f64 / DRAWS as f64
    }

    fn assert_uniform(counts: &HashMap<Symbol, usize>, symbols: impl Iterator<Item = Symbol>) {
        let symbols: Vec<Symbol> = symbols.collect();
        let expected = 1.0 / symbols.len() as f64;
        for symbol in symbols {
            let actual = fraction(counts, symbol);
            assert!(
                (actual - expected).abs() < expected * 0.2,
                "{symbol:?}: {actual}"
            );
        }
    }

    #[test]
    fn default_table_has_zero_weights() {
        let table = Table::default();
        assert!(Symbol::all().all(|symbol| table.weight(symbol) == 0));
    }

    #[test]
    fn weight_reads_the_symbol_weight() {
        let table = table(&[(letter('c'), 7), (Symbol::End, 3)]);
        assert_eq!(table.weight(letter('c')), 7);
        assert_eq!(table.weight(Symbol::End), 3);
        assert_eq!(table.weight(letter('d')), 0);
    }

    #[test]
    fn only_weighted_symbol_is_always_chosen() {
        let table = table(&[(letter('q'), 5)]);
        let counts = counts(&table, EndOfWord::Allowed);
        assert_eq!(counts.get(&letter('q')), Some(&DRAWS));
    }

    #[test]
    fn end_is_chosen_when_allowed() {
        let table = table(&[(Symbol::End, 1)]);
        let counts = counts(&table, EndOfWord::Allowed);
        assert_eq!(counts.get(&Symbol::End), Some(&DRAWS));
    }

    #[test]
    fn end_is_never_chosen_when_forbidden() {
        let table = table(&[(letter('a'), 1), (Symbol::End, 100)]);
        let counts = counts(&table, EndOfWord::Forbidden);
        assert_eq!(counts.get(&letter('a')), Some(&DRAWS));
    }

    #[test]
    fn symbols_are_chosen_proportionally_to_weight() {
        let table = table(&[(letter('a'), 3), (letter('b'), 1)]);
        let counts = counts(&table, EndOfWord::Allowed);
        assert!((fraction(&counts, letter('a')) - 0.75).abs() < 0.02);
        assert!((fraction(&counts, letter('b')) - 0.25).abs() < 0.02);
    }

    #[test]
    fn zero_weights_are_sampled_uniformly() {
        let counts = counts(&Table::default(), EndOfWord::Allowed);
        assert_uniform(&counts, Symbol::all());
    }

    #[test]
    fn zero_weights_are_sampled_uniformly_without_end() {
        let counts = counts(&Table::default(), EndOfWord::Forbidden);
        assert_eq!(counts.get(&Symbol::End), None);
        assert_uniform(&counts, Letter::all().map(Symbol::Letter));
    }

    #[test]
    fn only_end_weighted_and_forbidden_is_sampled_uniformly() {
        let counts = counts(&table(&[(Symbol::End, 10)]), EndOfWord::Forbidden);
        assert_eq!(counts.get(&Symbol::End), None);
        assert_uniform(&counts, Letter::all().map(Symbol::Letter));
    }

    #[test]
    fn maximum_weights_do_not_overflow() {
        let table = Table::from_weights([u64::MAX; SYMBOL_COUNT]);
        let counts = counts(&table, EndOfWord::Allowed);
        assert_uniform(&counts, Symbol::all());
    }

    #[test]
    fn same_seed_gives_same_samples() {
        let table = table(&[(letter('a'), 2), (letter('b'), 3), (Symbol::End, 5)]);
        let sample = |seed| {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            (0..100)
                .map(|_| table.sample(&mut rng, EndOfWord::Allowed))
                .collect::<Vec<_>>()
        };
        assert_eq!(sample(SEED), sample(SEED));
        assert_ne!(sample(SEED), sample(SEED + 1));
    }
}
