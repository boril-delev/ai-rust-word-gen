# Architecture

## Crate Layout

The package has a library crate and a binary crate:

- `src/lib.rs` - The library crate (`word_gen`). Contains all the program logic, so it can be
  unit-tested and reused.
- `src/main.rs` - The binary crate (`word-gen`). A thin entry point that only calls into the
  library.

## Modules

| Module       | Responsibility                                                                |
|--------------|-------------------------------------------------------------------------------|
| `config`     | Constants: names, file format version, alphabet, JSON keys.                   |
| `symbol`     | The domain types `Letter`, `State` and `Symbol`, with dense indices and keys. |
| `model`      | `Model` (one `Table` per `State`) and `Table` (one weight per `Symbol`).      |
| `training`   | `Trainer`, which streams bytes into a model, and `train`, which reads a file. |
| `sampling`   | Weighted and uniform random choice, independent of the model.                 |
| `generation` | `generate`, which walks the model's tables to produce a word.                 |
| `format`     | Encodes and decodes a model as JSON.                                          |
| `storage`    | The default model path, and loading and saving model files.                   |
| `cli`        | Argument parsing (`clap`) and the `gen` and `train` commands.                 |
| `error`      | `Error` (what can go wrong when running) and `FormatError` (invalid JSON).    |

## Data Flow

```
train:  text file --(training)--> Model --(format)--> bytes --(storage)--> model file
gen:    model file --(storage)--> bytes --(format)--> Model --(generation)--> word
```

`cli` loads the model with `storage`, runs `training` or `generation` on it, and saves it again
after training.

## Design Decisions

- **Typed states and symbols.** `State` and `Symbol` are enums with a dense `index()`, so tables are
  fixed-size arrays and invalid states can't be represented. To use more context (for example,
  the last two characters), extend `State` and its `COUNT`; the model, sampling and storage stay
  the same.
- **Domain types own their keys.** `State` and `Symbol` implement `Display` and `FromStr` with the
  keys of the model file, so `format` only maps keys to tables.
- **Byte-level training.** `Trainer` reads bytes, not characters, so any ASCII-compatible encoding
  and invalid UTF-8 are accepted, and files are streamed instead of loaded into memory. An ASCII
  letter byte never appears inside a multi-byte UTF-8 character.
- **Exact integer sampling.** `sampling` draws an integer below the sum of the weights (as `u128`,
  so it can't overflow) and walks the running sum. Weights saturate at `u64::MAX` instead of
  overflowing.
- **Injected randomness and output.** `generate` takes any `rand::Rng`, and `cli::execute` takes any
  `io::Write`, so tests use seeded generators and in-memory buffers. `--seed` uses
  `rand::rngs::StdRng`.
- **Versioned, atomic model file.** `format` checks the `version` field before parsing the rest,
  so a future format fails with a clear error. `storage` writes a temporary file and renames it.
