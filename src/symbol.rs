use std::iter;

use crate::config::{ALPHABET_SIZE, FIRST_LETTER};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Letter(u8);

impl Letter {
    pub fn from_char(c: char) -> Option<Self> {
        let offset = u32::from(c.to_ascii_lowercase()).checked_sub(u32::from(FIRST_LETTER))?;
        Self::from_index(usize::try_from(offset).ok()?)
    }

    pub fn from_index(index: usize) -> Option<Self> {
        let index = u8::try_from(index).ok()?;
        (usize::from(index) < ALPHABET_SIZE).then_some(Self(index))
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    pub fn to_char(self) -> char {
        char::from(FIRST_LETTER + self.0)
    }

    pub fn all() -> impl Iterator<Item = Self> + Clone {
        (0..ALPHABET_SIZE).filter_map(Self::from_index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Symbol {
    Letter(Letter),
    End,
}

impl Symbol {
    const END_INDEX: usize = ALPHABET_SIZE;

    pub fn index(self) -> usize {
        match self {
            Self::Letter(letter) => letter.index(),
            Self::End => Self::END_INDEX,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> + Clone {
        Letter::all().map(Self::Letter).chain(iter::once(Self::End))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Start,
    Letter(Letter),
}

impl State {
    const START_INDEX: usize = 0;

    pub fn index(self) -> usize {
        match self {
            Self::Start => Self::START_INDEX,
            Self::Letter(letter) => Self::START_INDEX + 1 + letter.index(),
        }
    }

    pub fn all() -> impl Iterator<Item = Self> + Clone {
        iter::once(Self::Start).chain(Letter::all().map(Self::Letter))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{STATE_COUNT, SYMBOL_COUNT};

    #[test]
    fn from_char_accepts_lowercase_letters() {
        assert_eq!(Letter::from_char('a').map(Letter::index), Some(0));
        assert_eq!(Letter::from_char('z').map(Letter::index), Some(25));
    }

    #[test]
    fn from_char_folds_uppercase_letters() {
        assert_eq!(Letter::from_char('A'), Letter::from_char('a'));
        assert_eq!(Letter::from_char('Z'), Letter::from_char('z'));
    }

    #[test]
    fn from_char_rejects_other_characters() {
        for c in ['0', '\'', ' ', '-', '`', '{', '@', '[', 'é', 'ß', 'Ж', '\0'] {
            assert_eq!(Letter::from_char(c), None, "{c:?}");
        }
    }

    #[test]
    fn from_index_rejects_out_of_range() {
        assert_eq!(Letter::from_index(ALPHABET_SIZE), None);
        assert_eq!(Letter::from_index(usize::MAX), None);
    }

    #[test]
    fn to_char_round_trips() {
        for letter in Letter::all() {
            assert_eq!(Letter::from_char(letter.to_char()), Some(letter));
        }
    }

    #[test]
    fn all_letters_are_a_to_z() {
        let letters: String = Letter::all().map(Letter::to_char).collect();
        assert_eq!(letters, "abcdefghijklmnopqrstuvwxyz");
    }

    #[test]
    fn symbol_indices_are_dense_and_unique() {
        let indices: Vec<usize> = Symbol::all().map(Symbol::index).collect();
        assert_eq!(indices, (0..SYMBOL_COUNT).collect::<Vec<_>>());
    }

    #[test]
    fn end_is_the_last_symbol() {
        assert_eq!(Symbol::all().last(), Some(Symbol::End));
        assert_eq!(Symbol::End.index(), SYMBOL_COUNT - 1);
    }

    #[test]
    fn state_indices_are_dense_and_unique() {
        let indices: Vec<usize> = State::all().map(State::index).collect();
        assert_eq!(indices, (0..STATE_COUNT).collect::<Vec<_>>());
    }

    #[test]
    fn start_is_the_first_state() {
        assert_eq!(State::all().next(), Some(State::Start));
        assert_eq!(State::Start.index(), 0);
    }
}
