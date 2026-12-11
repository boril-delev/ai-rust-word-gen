# Architecture

## Crate Layout

The package has a library crate and a binary crate:

- `src/lib.rs` - The library crate (`word_gen`). Contains all the program logic, so it can be
  unit-tested and reused.
- `src/main.rs` - The binary crate (`word-gen`). A thin entry point that only calls into the
  library.

## Modules

- `config` - Constants: the alphabet and the number of symbols.
- `symbol` - The vocabulary of the model:
    - `Letter` - A character `a`-`z`. Built from a `char` with `Letter::from_char`, which treats
      `A`-`Z` as `a`-`z` and rejects every other character.
    - `Symbol` - A possible next symbol: a `Letter` or `End` (end of word). Each symbol has a
      dense index in `0..SYMBOL_COUNT`, with `End` last, so tables can be fixed-size arrays.
- `table` - A lookup table:
    - `Table` - Maps every `Symbol` to an unsigned weight (`u64`). The default table has all
      weights `0`.
    - `Table::sample` - Samples the next symbol with probability proportional to its weight.
      `EndOfWord::Forbidden` removes `End` from the candidates (used while the word is empty).
      If every candidate has a weight of `0`, it samples uniformly among them instead. Weights
      are summed as `u128`, so even maximum weights cannot overflow.

Randomized code takes a generic `R: rand::Rng` so tests can pass a seeded generator
(`rand::rngs::ChaCha8Rng`, whose output is stable across platforms and versions).
