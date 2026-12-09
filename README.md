# word-gen

Generates random, realistic-sounding words.

## Behavior

The goal is to generate random words that sound realistic. Picking random characters from `a` to
`z` does not work well: the result has too many consecutive consonants.

### Model

The program stores lookup tables. Each table is keyed by a state and maps every possible next
symbol to a weight. The states are:

- **Start of word** - the word is still empty.
- **A character** `a`-`z` - the last character of the word.

The possible next symbols are the characters `a`-`z` and **end of word**.

All weights start at `0`. They are unsigned integers and are only updated during training.

### Training

The program trains on a text file:

1. It treats `[A-Z]` as `[a-z]`.
2. Every other character (digits, punctuation, whitespace, non-ASCII letters, ...) separates words.
   For example, `don't stop` contains the words `don`, `t` and `stop`.
3. For each word `c1 c2 ... cn`, it increments the weight of:
    - `c1` in the table of the start-of-word state,
    - `c(i+1)` in the table of `ci`, for every `i` from `1` to `n - 1`,
    - end of word in the table of `cn`.

Training adds to the existing weights, so training on several files accumulates their statistics.

### Generation

The program generates a word one character at a time, starting from the start-of-word state:

1. It looks up the table of the current state (the last character, or start of word if the word is
   empty).
2. It samples the next symbol from that table. A symbol with a higher weight is more likely to be
   chosen.
3. If the symbol is end of word, the word is finished. Otherwise, it appends the character and
   repeats.

Additional rules:

- **Dead ends:** If every weight in the table is `0` (the state never appeared in training), the
  next symbol is sampled uniformly instead.
- **Non-empty words:** End of word is never chosen while the word is empty, so a word always has at
  least one character.
- **Maximum length:** If a maximum length is given, the word is finished as soon as it reaches that
  length.

An untrained model therefore generates uniformly random letters.

### Model File

The lookup tables are saved to a model file in JSON format. By default, it is `model.json` in the
platform's data directory:

| Platform | Default model file                                    |
|----------|-------------------------------------------------------|
| Linux    | `~/.local/share/word-gen/model.json`                  |
| macOS    | `~/Library/Application Support/word-gen/model.json`   |
| Windows  | `%APPDATA%\word-gen\model.json`                       |

A missing model file is treated as an untrained model (all weights `0`). `train` creates the file,
and its parent directories, if they don't exist.

The file has a format version and a table for each state, keyed by `start` or the character. Each
table maps a next symbol, `a`-`z` or `end`, to its weight. Zero weights and tables with only zero
weights are left out. For example, after training on `hi`:

```json
{
  "version": 1,
  "tables": {
    "start": { "h": 1 },
    "h": { "i": 1 },
    "i": { "end": 1 }
  }
}
```

A model file with a different version, an unknown key or an invalid weight is rejected. `train`
replaces the file only after it has been written completely, so an interrupted `train` leaves the
previous model intact.

## Usage

```
word-gen [--model <path>] gen [<max-length>] [--seed <seed>]
word-gen [--model <path>] train <filename>
```

| Command                     | Description                                               |
|-----------------------------|-----------------------------------------------------------|
| `gen [<max-length>]`        | Generates a word, at most `<max-length>` characters long. |
| `train <filename>`          | Trains on a text file, updating the model file.           |

| Option            | Description                                                              |
|-------------------|--------------------------------------------------------------------------|
| `--model <path>`  | Uses the model file at `<path>` instead of the default one.              |
| `--seed <seed>`   | Seeds the random number generator, so the output is reproducible.        |

`<max-length>` must be at least `1`. `<seed>` is an unsigned 64-bit integer. The same seed and
model give the same word with the same build of the program.

`gen` prints the word followed by a newline. `train` prints nothing. On an error, the program
prints a message to stderr and exits with a nonzero status.

## Development

Requires a stable [Rust](https://www.rust-lang.org/tools/install) toolchain.

```sh
cargo build                                  # Build
cargo run -- gen 6                           # Run
cargo test                                   # Test
cargo clippy --all-targets -- -D warnings    # Lint
cargo fmt                                    # Format
```
