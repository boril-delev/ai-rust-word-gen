use std::num::NonZeroUsize;

use rand::Rng;

use crate::model::{Model, Table};
use crate::sampling::{choose_uniform, choose_weighted};
use crate::symbol::{State, Symbol};

/// Generates a word by walking the model's tables from the start-of-word state.
pub fn generate<R: Rng + ?Sized>(
    model: &Model,
    max_length: Option<NonZeroUsize>,
    rng: &mut R,
) -> String {
    let mut word = String::new();
    let mut state = State::Start;
    while max_length.is_none_or(|max| word.len() < max.get()) {
        match next_symbol(model.table(state), !word.is_empty(), rng) {
            Symbol::End => break,
            Symbol::Letter(letter) => {
                word.push(letter.to_char());
                state = State::After(letter);
            }
        }
    }
    word
}

fn next_symbol<R: Rng + ?Sized>(table: &Table, can_end: bool, rng: &mut R) -> Symbol {
    let allowed = Symbol::all().filter(move |&symbol| can_end || symbol != Symbol::End);
    choose_weighted(
        allowed.clone().map(|symbol| (symbol, table.weight(symbol))),
        rng,
    )
    .or_else(|| choose_uniform(allowed, rng))
    .expect("every letter is always allowed")
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;
    use crate::symbol::Letter;
    use crate::training::train;

    fn trained(text: &str) -> Model {
        let mut model = Model::new();
        train(&mut model, text.as_bytes()).unwrap();
        model
    }

    fn max(length: usize) -> Option<NonZeroUsize> {
        NonZeroUsize::new(length)
    }

    #[test]
    fn single_word_model_reproduces_the_word() {
        let model = trained("world");
        for seed in 0..50 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert_eq!(generate(&model, None, &mut rng), "world");
        }
    }

    #[test]
    fn stops_at_the_maximum_length() {
        let model = trained("world");
        let mut rng = StdRng::seed_from_u64(0);
        assert_eq!(generate(&model, max(3), &mut rng), "wor");
        assert_eq!(generate(&model, max(5), &mut rng), "world");
        assert_eq!(generate(&model, max(9), &mut rng), "world");
    }

    #[test]
    fn untrained_model_generates_random_letters() {
        let model = Model::new();
        let mut seen = [false; 26];
        for seed in 0..200 {
            let mut rng = StdRng::seed_from_u64(seed);
            let word = generate(&model, max(20), &mut rng);
            assert!((1..=20).contains(&word.len()), "word {word:?}");
            for byte in word.bytes() {
                assert!(byte.is_ascii_lowercase(), "word {word:?}");
                seen[usize::from(byte - b'a')] = true;
            }
        }
        assert_eq!(seen, [true; 26]);
    }

    #[test]
    fn never_ends_an_empty_word() {
        let mut model = Model::new();
        model.table_mut(State::Start).set_weight(Symbol::End, 100);
        for seed in 0..200 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!(!generate(&model, max(1), &mut rng).is_empty());
        }
    }

    #[test]
    fn dead_end_falls_back_to_uniform() {
        let mut model = Model::new();
        let q = Letter::from_ascii(b'q').unwrap();
        model
            .table_mut(State::Start)
            .set_weight(Symbol::Letter(q), 1);
        let mut lengths = Vec::new();
        for seed in 0..200 {
            let mut rng = StdRng::seed_from_u64(seed);
            let word = generate(&model, max(3), &mut rng);
            assert!(word.starts_with('q'), "word {word:?}");
            lengths.push(word.len());
        }
        assert!(lengths.contains(&1));
        assert!(lengths.contains(&3));
    }

    #[test]
    fn same_seed_gives_same_word() {
        let model = trained("the quick brown fox jumps over the lazy dog");
        for seed in 0..20 {
            let first = generate(&model, None, &mut StdRng::seed_from_u64(seed));
            let second = generate(&model, None, &mut StdRng::seed_from_u64(seed));
            assert_eq!(first, second);
        }
    }
}
