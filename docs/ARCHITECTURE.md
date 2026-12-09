# Architecture

## Crate Layout

The package has a library crate and a binary crate:

- `src/lib.rs` - The library crate (`word_gen`). Contains all the program logic, so it can be
  unit-tested and reused.
- `src/main.rs` - The binary crate (`word-gen`). A thin entry point that only calls into the
  library.
