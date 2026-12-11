# Architecture

## Crate Layout

The package has a library crate and a binary crate:

- `src/lib.rs` - The library crate (`word_gen`). Contains all the program logic, so it can be
  unit-tested and reused.
- `src/main.rs` - The binary crate (`word-gen`). A thin entry point that only calls into the
  library.

## Modules

- `config` - Constants: the alphabet, the number of symbols and states, and the model file format.
- `symbol` - The vocabulary of the model:
    - `Letter` - A character `a`-`z`. Built from a `char` with `Letter::from_char`, which treats
      `A`-`Z` as `a`-`z` and rejects every other character.
    - `Symbol` - A possible next symbol: a `Letter` or `End` (end of word). Each symbol has a
      dense index in `0..SYMBOL_COUNT`, with `End` last, so tables can be fixed-size arrays.
    - `State` - A state of the model: `Start` (start of word) or a `Letter` (the last
      character). Each state has a dense index in `0..STATE_COUNT`, with `Start` first.
- `table` - A lookup table:
    - `Table` - Maps every `Symbol` to an unsigned weight (`u64`). The default table has all
      weights `0`.
    - `Table::sample` - Samples the next symbol with probability proportional to its weight.
      `EndOfWord::Forbidden` removes `End` from the candidates (used while the word is empty).
      If every candidate has a weight of `0`, it samples uniformly among them instead. Weights
      are summed as `u128`, so even maximum weights cannot overflow.
- `model` - The whole model:
    - `Model` - Holds one `Table` per `State`. The default model has all weights `0` (an
      untrained model). `Model::from_fn` builds a model from a function of the state.
- `model_file` - Reading and writing the model file:
    - `to_json` / `from_json` - Convert a `Model` to and from JSON. `from_json` first reads only
      the `version` field, then hands the whole document to the parser for that version, so a
      future version can change the shape of the rest of the file. `to_json` always writes the
      current version (`MODEL_FORMAT_VERSION`).
    - `v1` - Version 1 of the format. `Entries<K, V, N>` is a fixed-size array indexed by a `Key`
      (`State` or `Symbol`) that is written as a JSON object: zero values are left out, keys are
      written in index order, and reading rejects unknown and duplicate keys.
    - `load` / `save` - Read and write the file at a path. `load` treats a missing file as an
      untrained model. `save` creates the parent directories, writes to a temporary file in the
      same directory and renames it over the target, so a failed save keeps the previous file.
    - `FormatError` (bad JSON or an unsupported version) and `ModelFileError` (read, write or
      format errors, with the path).

To add a format version, add a `vN` module with `to_json` and `from_json`, dispatch to it in
`model_file::from_json`, and point `to_json` and `MODEL_FORMAT_VERSION` at it. Keep the older
modules so older files still load.

Randomized code takes a generic `R: rand::Rng` so tests can pass a seeded generator
(`rand::rngs::ChaCha8Rng`, whose output is stable across platforms and versions).
