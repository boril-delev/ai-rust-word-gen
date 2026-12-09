# Agent Guide

This file explains the rules and the workflow for agents working on this project. Read the program
behavior and the architecture first:

@README.md

@docs/ARCHITECTURE.md

## Project Structure

- `README.md` - Describes the program behavior.
- `CLAUDE.md` - Imports `AGENTS.md`.
- `AGENTS.md` - Imports `README.md` and `docs/ARCHITECTURE.md`. Explains the rules and the
  workflow.
- `docs/ARCHITECTURE.md` - Describes the architecture. Keep it up to date as changes are made.
- `src/` - Contains the source files.
- `tests/` - Contains the integration tests.
- `worktrees/` - Contains the worktrees. Ignored by git.

## Workflow

1. If the user asks for a plan:
    - Make the plan.
    - Modify the plan until the user is satisfied.
2. Use a worktree, since there might be multiple agents working at the same time. Create it with a
   separate branch, based on an up-to-date `main`:
    ```sh
    git worktree add worktrees/<branch> -b <branch> main
    ```
   Do all work inside `worktrees/<branch>`.
3. Until the user is satisfied:
    1. Write code.
    2. Lint and test the code until it passes. Do not modify previous tests.
        ```sh
        cargo clippy --all-targets -- -D warnings
        cargo test
        ```
    3. Update the documentation (`README.md` for behavior, `docs/ARCHITECTURE.md` for
       architecture).
    4. Run the formatter:
        ```sh
        cargo fmt
        ```
    5. Commit, push your branch, and open a pull request:
        ```sh
        git push -u origin <branch>
        gh pr create
        ```
4. The user is responsible for reviewing your pull request and merging it.

## Always

- Use American English.
- Feel free to make suggestions or give feedback on the user's request.
- Feel free to ask if anything is unclear or you need more specific details.

## Code Quality

- **Most importantly:** Keep the architecture maintainable and easy to extend, with good
  abstractions, even if that makes it more complex.
- Avoid hard coding values in random files. Declare constants in a separate config module
  (`src/config.rs`).
- Do not comment unless it's necessary.
- Put the logic in the library crate (`src/lib.rs` and its modules). Keep `src/main.rs` a thin
  entry point.

## Testing

- Put unit tests in a `#[cfg(test)] mod tests` at the bottom of the module they test.
- Put tests that run the program end to end in `tests/`.
- Make randomized behavior testable by passing a seeded random number generator (see `--seed` in
  `README.md`).
- Never read or write the default model file in tests. Use a temporary path.

## Formatting

- No trailing whitespace.
- A line is up to 100 columns.
- A file ends with a newline.
- A level of indentation is 4 spaces.

`cargo fmt` enforces these for Rust code (see `rustfmt.toml`). `.editorconfig` covers the other
files.
