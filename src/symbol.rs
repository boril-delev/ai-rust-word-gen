use std::fmt;
use std::iter;
use std::str::FromStr;

use thiserror::Error;

use crate::config::{ALPHABET_SIZE, END_KEY, FIRST_LETTER, START_KEY};

#[derive(Debug, Error, PartialEq, Eq)]
#[error("unknown key {0:?}")]
pub struct ParseKeyError(pub String);

/// A lowercase letter of the alphabet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Letter(u8);

impl Letter {
    pub const COUNT: usize = ALPHABET_SIZE;

    /// Converts an ASCII letter, ignoring its case.
    pub fn from_ascii(byte: u8) -> Option<Self> {
        let offset = byte.to_ascii_lowercase().wrapping_sub(FIRST_LETTER);
        (usize::from(offset) < Self::COUNT).then_some(Self(offset))
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    pub fn to_char(self) -> char {
        char::from(FIRST_LETTER + self.0)
    }

    pub fn all() -> impl Iterator<Item = Self> + Clone {
        (0..Self::COUNT).map(|index| Self(index as u8))
    }
}

impl fmt::Display for Letter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_char())
    }
}

impl FromStr for Letter {
    type Err = ParseKeyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.as_bytes() {
            [byte] => {
                Self::from_ascii(*byte).filter(|letter| letter.to_char() == char::from(*byte))
            }
            _ => None,
        }
        .ok_or_else(|| ParseKeyError(s.to_owned()))
    }
}

/// What the next symbol depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Start,
    After(Letter),
}

impl State {
    pub const COUNT: usize = 1 + Letter::COUNT;

    pub fn index(self) -> usize {
        match self {
            Self::Start => 0,
            Self::After(letter) => 1 + letter.index(),
        }
    }

    pub fn all() -> impl Iterator<Item = Self> + Clone {
        iter::once(Self::Start).chain(Letter::all().map(Self::After))
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start => f.write_str(START_KEY),
            Self::After(letter) => letter.fmt(f),
        }
    }
}

impl FromStr for State {
    type Err = ParseKeyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == START_KEY {
            Ok(Self::Start)
        } else {
            s.parse().map(Self::After)
        }
    }
}

/// What can follow a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    Letter(Letter),
    End,
}

impl Symbol {
    pub const COUNT: usize = Letter::COUNT + 1;

    pub fn index(self) -> usize {
        match self {
            Self::Letter(letter) => letter.index(),
            Self::End => Letter::COUNT,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> + Clone {
        Letter::all().map(Self::Letter).chain(iter::once(Self::End))
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Letter(letter) => letter.fmt(f),
            Self::End => f.write_str(END_KEY),
        }
    }
}

impl FromStr for Symbol {
    type Err = ParseKeyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == END_KEY {
            Ok(Self::End)
        } else {
            s.parse().map(Self::Letter)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(c: char) -> Letter {
        Letter::from_ascii(c as u8).unwrap()
    }

    #[test]
    fn letters_fold_case() {
        assert_eq!(Letter::from_ascii(b'Q'), Letter::from_ascii(b'q'));
        assert_eq!(letter('a').index(), 0);
        assert_eq!(letter('Z').to_char(), 'z');
    }

    #[test]
    fn non_letters_are_rejected() {
        for byte in [b'0', b' ', b'\'', b'@', b'[', b'`', b'{', 0xC3, 0xFF] {
            assert_eq!(Letter::from_ascii(byte), None, "byte {byte:#x}");
        }
    }

    #[test]
    fn indices_are_dense_and_unique() {
        let states: Vec<usize> = State::all().map(State::index).collect();
        assert_eq!(states, (0..State::COUNT).collect::<Vec<_>>());
        let symbols: Vec<usize> = Symbol::all().map(Symbol::index).collect();
        assert_eq!(symbols, (0..Symbol::COUNT).collect::<Vec<_>>());
    }

    #[test]
    fn keys_round_trip() {
        for state in State::all() {
            assert_eq!(state.to_string().parse(), Ok(state));
        }
        for symbol in Symbol::all() {
            assert_eq!(symbol.to_string().parse(), Ok(symbol));
        }
        assert_eq!(State::Start.to_string(), "start");
        assert_eq!(Symbol::End.to_string(), "end");
        assert_eq!(State::After(letter('k')).to_string(), "k");
    }

    #[test]
    fn invalid_keys_are_rejected() {
        for key in ["", "A", "ab", "end", "1", "é"] {
            assert!(key.parse::<State>().is_err(), "state {key:?}");
        }
        for key in ["", "A", "ab", "start", "1"] {
            assert!(key.parse::<Symbol>().is_err(), "symbol {key:?}");
        }
    }
}
