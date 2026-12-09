use std::io::{self, Read, Write};

use crate::model::Model;
use crate::symbol::{Letter, State, Symbol};

/// Trains a model on a byte stream, which can be fed in chunks.
///
/// Works on bytes rather than characters, so any ASCII-compatible encoding (and even invalid
/// UTF-8) is accepted: an ASCII letter byte never appears inside a multi-byte UTF-8 character.
pub struct Trainer<'a> {
    model: &'a mut Model,
    state: State,
}

impl<'a> Trainer<'a> {
    pub fn new(model: &'a mut Model) -> Self {
        Self {
            model,
            state: State::Start,
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match Letter::from_ascii(byte) {
                Some(letter) => {
                    self.model.record(self.state, Symbol::Letter(letter));
                    self.state = State::After(letter);
                }
                None => self.end_word(),
            }
        }
    }

    /// Ends the last word, if the stream did not end with a separator.
    pub fn finish(mut self) {
        self.end_word();
    }

    fn end_word(&mut self) {
        if self.state != State::Start {
            self.model.record(self.state, Symbol::End);
            self.state = State::Start;
        }
    }
}

impl Write for Trainer<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.feed(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn train<R: Read>(model: &mut Model, mut reader: R) -> io::Result<()> {
    let mut trainer = Trainer::new(model);
    io::copy(&mut reader, &mut trainer)?;
    trainer.finish();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format;

    fn trained(text: &[u8]) -> Model {
        let mut model = Model::new();
        train(&mut model, text).unwrap();
        model
    }

    fn json(model: &Model) -> serde_json::Value {
        serde_json::from_slice(&format::encode(model).unwrap()).unwrap()
    }

    #[test]
    fn counts_transitions() {
        let model = trained(b"abb ba");
        assert_eq!(
            json(&model)["tables"],
            serde_json::json!({
                "start": { "a": 1, "b": 1 },
                "a": { "b": 1, "end": 1 },
                "b": { "a": 1, "b": 1, "end": 1 },
            })
        );
    }

    #[test]
    fn folds_case() {
        assert_eq!(trained(b"AbC"), trained(b"abc"));
    }

    #[test]
    fn non_letters_separate_words() {
        assert_eq!(trained(b"don't stop"), trained(b"don t stop"));
        assert_eq!(trained("caf\u{e9}s1x".as_bytes()), trained(b"caf s x"));
        assert_eq!(trained(b"a\xFF\xFEb"), trained(b"a b"));
        assert_eq!(trained(b"  ,,a--\n"), trained(b"a"));
    }

    #[test]
    fn empty_input_trains_nothing() {
        assert_eq!(trained(b""), Model::new());
        assert_eq!(trained(b" 123 ... "), Model::new());
    }

    #[test]
    fn chunks_do_not_split_words() {
        let mut model = Model::new();
        let mut trainer = Trainer::new(&mut model);
        trainer.feed(b"he");
        trainer.feed(b"llo wo");
        trainer.feed(b"rld");
        trainer.finish();
        assert_eq!(model, trained(b"hello world"));
    }

    #[test]
    fn training_accumulates() {
        let mut model = trained(b"ab");
        train(&mut model, &b"ab"[..]).unwrap();
        let expected = serde_json::json!({
            "start": { "a": 2 },
            "a": { "b": 2 },
            "b": { "end": 2 },
        });
        assert_eq!(json(&model)["tables"], expected);
    }
}
