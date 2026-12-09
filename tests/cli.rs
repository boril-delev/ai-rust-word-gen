use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use tempfile::TempDir;

struct Fixture {
    dir: TempDir,
    model: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.json");
        Self { dir, model }
    }

    fn command(&self) -> Command {
        let mut command = cargo_bin_cmd!("word-gen");
        command.arg("--model").arg(&self.model);
        command
    }

    fn input(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn train(&self, text: &str) {
        let input = self.input("input.txt", text);
        self.command()
            .arg("train")
            .arg(input)
            .assert()
            .success()
            .stdout("");
    }

    fn gen_word(&self, args: &[&str]) -> String {
        let output = self.command().arg("gen").args(args).assert().success();
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    }

    fn model_json(&self) -> serde_json::Value {
        serde_json::from_slice(&fs::read(&self.model).unwrap()).unwrap()
    }
}

#[test]
fn trained_word_is_reproduced() {
    let fixture = Fixture::new();
    fixture.train("World");
    for seed in 0..10 {
        assert_eq!(fixture.gen_word(&["--seed", &seed.to_string()]), "world\n");
    }
    assert_eq!(fixture.gen_word(&[]), "world\n");
}

#[test]
fn max_length_truncates() {
    let fixture = Fixture::new();
    fixture.train("world");
    assert_eq!(fixture.gen_word(&["1"]), "w\n");
    assert_eq!(fixture.gen_word(&["4"]), "worl\n");
    assert_eq!(fixture.gen_word(&["100"]), "world\n");
}

#[test]
fn untrained_model_generates_lowercase_letters() {
    let fixture = Fixture::new();
    for seed in 0..20 {
        let word = fixture.gen_word(&["8", "--seed", &seed.to_string()]);
        let word = word.strip_suffix('\n').unwrap();
        assert!((1..=8).contains(&word.len()), "word {word:?}");
        assert!(
            word.bytes().all(|byte| byte.is_ascii_lowercase()),
            "word {word:?}"
        );
    }
    assert!(!fixture.model.exists());
}

#[test]
fn same_seed_gives_same_word() {
    let fixture = Fixture::new();
    fixture.train("the quick brown fox jumps over the lazy dog");
    let words: Vec<String> = (0..20)
        .map(|seed| fixture.gen_word(&["--seed", &seed.to_string()]))
        .collect();
    let again: Vec<String> = (0..20)
        .map(|seed| fixture.gen_word(&["--seed", &seed.to_string()]))
        .collect();
    assert_eq!(words, again);
}

#[test]
fn training_writes_the_model_file() {
    let fixture = Fixture::new();
    fixture.train("Don't STOP");
    assert_eq!(
        fixture.model_json(),
        serde_json::json!({
            "version": 1,
            "tables": {
                "start": { "d": 1, "t": 1, "s": 1 },
                "d": { "o": 1 },
                "o": { "n": 1, "p": 1 },
                "n": { "end": 1 },
                "t": { "end": 1, "o": 1 },
                "s": { "t": 1 },
                "p": { "end": 1 },
            },
        })
    );
}

#[test]
fn training_accumulates() {
    let fixture = Fixture::new();
    fixture.train("ab");
    fixture.train("ab");
    assert_eq!(
        fixture.model_json()["tables"],
        serde_json::json!({
            "start": { "a": 2 },
            "a": { "b": 2 },
            "b": { "end": 2 },
        })
    );
}

#[test]
fn training_creates_parent_directories() {
    let fixture = Fixture::new();
    let model = fixture.dir.path().join("a/b/c/model.json");
    let input = fixture.input("input.txt", "word");
    cargo_bin_cmd!("word-gen")
        .arg("train")
        .arg(&input)
        .arg("--model")
        .arg(&model)
        .assert()
        .success();
    assert!(model.is_file());
}

#[test]
fn invalid_max_length_fails() {
    let fixture = Fixture::new();
    for max_length in ["0", "-3", "six"] {
        fixture
            .command()
            .args(["gen", max_length])
            .assert()
            .failure()
            .stdout("");
    }
}

#[test]
fn invalid_seed_fails() {
    let fixture = Fixture::new();
    for seed in ["-1", "18446744073709551616", "x"] {
        fixture
            .command()
            .args(["gen", "--seed", seed])
            .assert()
            .failure()
            .stdout("");
    }
}

#[test]
fn missing_training_file_fails() {
    let fixture = Fixture::new();
    let missing = fixture.dir.path().join("missing.txt");
    let output = fixture
        .command()
        .arg("train")
        .arg(&missing)
        .assert()
        .failure();
    let stderr = String::from_utf8(output.get_output().stderr.clone()).unwrap();
    assert!(stderr.contains("missing.txt"), "stderr {stderr:?}");
    assert!(!fixture.model.exists());
}

#[test]
fn corrupt_model_file_fails() {
    let fixture = Fixture::new();
    fs::write(&fixture.model, "{ not json").unwrap();
    let output = fixture.command().arg("gen").assert().failure().stdout("");
    let stderr = String::from_utf8(output.get_output().stderr.clone()).unwrap();
    assert!(stderr.contains("invalid model file"), "stderr {stderr:?}");

    let input = fixture.input("input.txt", "word");
    fixture.command().arg("train").arg(input).assert().failure();
    assert_eq!(fs::read_to_string(&fixture.model).unwrap(), "{ not json");
}

#[test]
fn hand_edited_model_is_used() {
    let fixture = Fixture::new();
    let model = r#"{"version": 1, "tables": {"start": {"x": 5}, "x": {"y": 1}, "y": {"end": 1}}}"#;
    fs::write(&fixture.model, model).unwrap();
    assert_eq!(fixture.gen_word(&[]), "xy\n");
}

#[test]
fn help_lists_the_commands() {
    let output = cargo_bin_cmd!("word-gen").arg("--help").assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    for word in ["gen", "train", "--model"] {
        assert!(stdout.contains(word), "help {stdout:?}");
    }
}
