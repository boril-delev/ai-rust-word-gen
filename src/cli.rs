use std::fs::File;
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::config::APP_NAME;
use crate::error::Error;
use crate::generation::generate;
use crate::storage;
use crate::training::train;

#[derive(Debug, Parser)]
#[command(name = APP_NAME, version, about)]
pub struct Cli {
    /// Uses the model file at <PATH> instead of the default one.
    #[arg(long, global = true, value_name = "PATH")]
    pub model: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Generates a word.
    Gen {
        /// The maximum length of the word (at least 1).
        max_length: Option<NonZeroUsize>,

        /// Seeds the random number generator, so the output is reproducible.
        #[arg(long)]
        seed: Option<u64>,
    },

    /// Trains on a text file, updating the model file.
    Train { filename: PathBuf },
}

/// Runs the program with the process arguments, reporting errors on stderr.
pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match execute(&cli, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{APP_NAME}: error: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn execute<W: Write>(cli: &Cli, out: &mut W) -> Result<(), Error> {
    let model_path = match &cli.model {
        Some(path) => path.clone(),
        None => storage::default_model_path().ok_or(Error::NoDataDirectory)?,
    };
    match &cli.command {
        Command::Gen { max_length, seed } => gen_word(&model_path, *max_length, *seed, out),
        Command::Train { filename } => train_file(&model_path, filename),
    }
}

fn gen_word<W: Write>(
    model_path: &Path,
    max_length: Option<NonZeroUsize>,
    seed: Option<u64>,
    out: &mut W,
) -> Result<(), Error> {
    let model = storage::load(model_path)?;
    let mut rng = seed.map_or_else(rand::make_rng, StdRng::seed_from_u64);
    let word = generate(&model, max_length, &mut rng);
    writeln!(out, "{word}").map_err(Error::Output)
}

fn train_file(model_path: &Path, filename: &Path) -> Result<(), Error> {
    let mut model = storage::load(model_path)?;
    let read_error = |source| Error::Read {
        path: filename.to_owned(),
        source,
    };
    let file = File::open(filename).map_err(read_error)?;
    train(&mut model, file).map_err(read_error)?;
    storage::save(model_path, &model)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once(APP_NAME).chain(args.iter().copied()))
    }

    fn output(cli: &Cli) -> String {
        let mut out = Vec::new();
        execute(cli, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn parses_gen() {
        let cli = parse(&["--model", "m.json", "gen", "6", "--seed", "42"]).unwrap();
        assert_eq!(cli.model, Some(PathBuf::from("m.json")));
        assert!(matches!(
            cli.command,
            Command::Gen { max_length: Some(n), seed: Some(42) } if n.get() == 6
        ));

        let cli = parse(&["gen"]).unwrap();
        assert_eq!(cli.model, None);
        assert!(matches!(
            cli.command,
            Command::Gen {
                max_length: None,
                seed: None
            }
        ));
    }

    #[test]
    fn model_option_works_after_the_subcommand() {
        let cli = parse(&["train", "input.txt", "--model", "m.json"]).unwrap();
        assert_eq!(cli.model, Some(PathBuf::from("m.json")));
        assert!(
            matches!(cli.command, Command::Train { filename } if filename == Path::new("input.txt"))
        );
    }

    #[test]
    fn rejects_invalid_arguments() {
        for args in [
            &["gen", "0"][..],
            &["gen", "-1"],
            &["gen", "abc"],
            &["gen", "--seed", "-1"],
            &["gen", "--seed", "18446744073709551616"],
            &["train"],
            &[],
        ] {
            assert!(parse(args).is_err(), "args {args:?}");
        }
    }

    #[test]
    fn trains_then_generates() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.json");
        let input = dir.path().join("input.txt");
        std::fs::write(&input, "Zebra").unwrap();
        let model_arg = model.to_str().unwrap();

        execute(
            &parse(&["--model", model_arg, "train", input.to_str().unwrap()]).unwrap(),
            &mut Vec::new(),
        )
        .unwrap();

        assert_eq!(
            output(&parse(&["--model", model_arg, "gen"]).unwrap()),
            "zebra\n"
        );
        assert_eq!(
            output(&parse(&["--model", model_arg, "gen", "2"]).unwrap()),
            "ze\n"
        );
    }

    #[test]
    fn same_seed_gives_same_output() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.json");
        let args = [
            "--model",
            model.to_str().unwrap(),
            "gen",
            "10",
            "--seed",
            "7",
        ];
        let cli = parse(&args).unwrap();
        assert_eq!(output(&cli), output(&cli));
    }

    #[test]
    fn missing_training_file_leaves_the_model_alone() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.json");
        let input = dir.path().join("missing.txt");
        let cli = parse(&[
            "--model",
            model.to_str().unwrap(),
            "train",
            input.to_str().unwrap(),
        ]);

        let result = execute(&cli.unwrap(), &mut Vec::new());

        assert!(matches!(result, Err(Error::Read { path, .. }) if path == input));
        assert!(!model.exists());
    }
}
