use std::array;
use std::fmt;
use std::marker::PhantomData;
use std::mem;

use serde::de::{self, Deserializer, MapAccess, Unexpected, Visitor};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::ser::PrettyFormatter;

use super::FormatError;
use crate::config::{
    MODEL_FILE_END_KEY, MODEL_FILE_INDENT, MODEL_FILE_START_KEY, MODEL_FORMAT_VERSION, STATE_COUNT,
    SYMBOL_COUNT,
};
use crate::model::Model;
use crate::symbol::{Letter, State, Symbol};
use crate::table::Table;

pub const VERSION: u32 = MODEL_FORMAT_VERSION;

type TableEntries = Entries<Symbol, u64, SYMBOL_COUNT>;
type ModelEntries = Entries<State, TableEntries, STATE_COUNT>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelFile {
    version: u32,
    tables: ModelEntries,
}

pub fn to_json(model: &Model) -> String {
    let file = ModelFile {
        version: VERSION,
        tables: Entries::from_fn(|state| {
            Entries::from_fn(|symbol| model.table(state).weight(symbol))
        }),
    };
    let mut json = Vec::new();
    let formatter = PrettyFormatter::with_indent(MODEL_FILE_INDENT);
    let mut serializer = serde_json::Serializer::with_formatter(&mut json, formatter);
    file.serialize(&mut serializer)
        .expect("a model always serializes to JSON");
    let mut json = String::from_utf8(json).expect("serde_json writes UTF-8");
    json.push('\n');
    json
}

pub fn from_json(json: &str) -> Result<Model, FormatError> {
    let file: ModelFile = serde_json::from_str(json)?;
    if file.version != VERSION {
        return Err(FormatError::UnsupportedVersion {
            found: file.version,
            supported: VERSION,
        });
    }
    Ok(Model::from_fn(|state| {
        Table::from_weights(file.tables.get(state).values)
    }))
}

trait Key: Copy {
    fn all() -> impl Iterator<Item = Self>;
    fn index(self) -> usize;
    fn to_key(self) -> String;
    fn from_key(key: &str) -> Option<Self>;
    fn expected() -> String;
}

impl Key for State {
    fn all() -> impl Iterator<Item = Self> {
        State::all()
    }

    fn index(self) -> usize {
        self.index()
    }

    fn to_key(self) -> String {
        match self {
            Self::Start => MODEL_FILE_START_KEY.to_owned(),
            Self::Letter(letter) => letter_to_key(letter),
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        if key == MODEL_FILE_START_KEY {
            Some(Self::Start)
        } else {
            letter_from_key(key).map(Self::Letter)
        }
    }

    fn expected() -> String {
        format!("\"{MODEL_FILE_START_KEY}\" or a lowercase letter")
    }
}

impl Key for Symbol {
    fn all() -> impl Iterator<Item = Self> {
        Symbol::all()
    }

    fn index(self) -> usize {
        self.index()
    }

    fn to_key(self) -> String {
        match self {
            Self::Letter(letter) => letter_to_key(letter),
            Self::End => MODEL_FILE_END_KEY.to_owned(),
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        if key == MODEL_FILE_END_KEY {
            Some(Self::End)
        } else {
            letter_from_key(key).map(Self::Letter)
        }
    }

    fn expected() -> String {
        format!("a lowercase letter or \"{MODEL_FILE_END_KEY}\"")
    }
}

fn letter_to_key(letter: Letter) -> String {
    letter.to_char().to_string()
}

fn letter_from_key(key: &str) -> Option<Letter> {
    let mut chars = key.chars();
    let c = chars.next()?;
    let letter = Letter::from_char(c)?;
    (chars.next().is_none() && letter.to_char() == c).then_some(letter)
}

trait Omittable {
    fn is_omitted(&self) -> bool;
}

impl Omittable for u64 {
    fn is_omitted(&self) -> bool {
        *self == 0
    }
}

/// A fixed-size array indexed by `K`, written as a JSON object keyed by `K::to_key`. Omitted
/// values are left out of the object, and missing keys read back as `V::default()`.
struct Entries<K, V, const N: usize> {
    values: [V; N],
    key: PhantomData<K>,
}

impl<K: Key, V: Default, const N: usize> Default for Entries<K, V, N> {
    fn default() -> Self {
        Self {
            values: array::from_fn(|_| V::default()),
            key: PhantomData,
        }
    }
}

impl<K: Key, V: Default, const N: usize> Entries<K, V, N> {
    fn from_fn(mut value_of: impl FnMut(K) -> V) -> Self {
        let mut entries = Self::default();
        for key in K::all() {
            entries.values[key.index()] = value_of(key);
        }
        entries
    }

    fn get(&self, key: K) -> &V {
        &self.values[key.index()]
    }
}

impl<K, V: Omittable, const N: usize> Omittable for Entries<K, V, N> {
    fn is_omitted(&self) -> bool {
        self.values.iter().all(Omittable::is_omitted)
    }
}

impl<K, V, const N: usize> Serialize for Entries<K, V, N>
where
    K: Key,
    V: Default + Omittable + Serialize,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let present: Vec<K> = K::all()
            .filter(|&key| !self.get(key).is_omitted())
            .collect();
        let mut map = serializer.serialize_map(Some(present.len()))?;
        for key in present {
            map.serialize_entry(&key.to_key(), self.get(key))?;
        }
        map.end()
    }
}

impl<'de, K, V, const N: usize> Deserialize<'de> for Entries<K, V, N>
where
    K: Key,
    V: Default + Deserialize<'de>,
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(EntriesVisitor(PhantomData))
    }
}

struct EntriesVisitor<K, V, const N: usize>(PhantomData<(K, V)>);

impl<'de, K, V, const N: usize> Visitor<'de> for EntriesVisitor<K, V, N>
where
    K: Key,
    V: Default + Deserialize<'de>,
{
    type Value = Entries<K, V, N>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "an object whose keys are {}", K::expected())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Entries::default();
        let mut seen = [false; N];
        while let Some(raw_key) = map.next_key::<String>()? {
            let key = K::from_key(&raw_key).ok_or_else(|| {
                de::Error::invalid_value(Unexpected::Str(&raw_key), &K::expected().as_str())
            })?;
            if mem::replace(&mut seen[key.index()], true) {
                return Err(de::Error::custom(format_args!(
                    "duplicate key \"{raw_key}\""
                )));
            }
            entries.values[key.index()] = map.next_value()?;
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(c: char) -> Letter {
        Letter::from_char(c).unwrap()
    }

    fn model(weights: &[(State, Symbol, u64)]) -> Model {
        Model::from_fn(|state| {
            let mut table = [0; SYMBOL_COUNT];
            for &(_, symbol, weight) in weights.iter().filter(|(s, _, _)| *s == state) {
                table[symbol.index()] = weight;
            }
            Table::from_weights(table)
        })
    }

    fn error_message(json: &str) -> String {
        match from_json(json) {
            Err(FormatError::Json(error)) => error.to_string(),
            other => panic!("expected a JSON error, got {other:?}"),
        }
    }

    fn assert_rejected(json: &str, message_part: &str) {
        let message = error_message(json);
        assert!(message.contains(message_part), "{json}: {message}");
    }

    #[test]
    fn empty_model_is_written_without_tables() {
        let expected = "{\n    \"version\": 1,\n    \"tables\": {}\n}\n";
        assert_eq!(to_json(&Model::default()), expected);
    }

    #[test]
    fn model_is_written_in_key_order_without_zeros() {
        let model = model(&[
            (State::Letter(letter('b')), Symbol::End, 4),
            (State::Letter(letter('b')), Symbol::Letter(letter('a')), 3),
            (State::Start, Symbol::Letter(letter('b')), 2),
            (State::Start, Symbol::Letter(letter('a')), 1),
        ]);
        let expected = r#"{
    "version": 1,
    "tables": {
        "start": {
            "a": 1,
            "b": 2
        },
        "b": {
            "a": 3,
            "end": 4
        }
    }
}
"#;
        assert_eq!(to_json(&model), expected);
    }

    #[test]
    fn model_round_trips() {
        let model = model(&[
            (State::Start, Symbol::Letter(letter('z')), u64::MAX),
            (State::Letter(letter('a')), Symbol::End, 1),
            (
                State::Letter(letter('z')),
                Symbol::Letter(letter('q')),
                12_345,
            ),
        ]);
        assert_eq!(from_json(&to_json(&model)).unwrap(), model);
    }

    #[test]
    fn full_model_round_trips() {
        let model = Model::from_fn(|state| {
            let mut weights = [0; SYMBOL_COUNT];
            for symbol in Symbol::all() {
                weights[symbol.index()] = (state.index() * SYMBOL_COUNT + symbol.index()) as u64;
            }
            Table::from_weights(weights)
        });
        assert_eq!(from_json(&to_json(&model)).unwrap(), model);
    }

    #[test]
    fn missing_tables_and_symbols_are_zero() {
        let json = r#"{"version": 1, "tables": {"a": {}, "start": {"b": 5}}}"#;
        let expected = model(&[(State::Start, Symbol::Letter(letter('b')), 5)]);
        assert_eq!(from_json(json).unwrap(), expected);
    }

    #[test]
    fn explicit_zeros_are_accepted() {
        let json = r#"{"version": 1, "tables": {"start": {"a": 0, "end": 0}}}"#;
        assert_eq!(from_json(json).unwrap(), Model::default());
    }

    #[test]
    fn keys_may_appear_in_any_order() {
        let json = r#"{"tables": {"z": {"end": 1, "a": 2}}, "version": 1}"#;
        let expected = model(&[
            (State::Letter(letter('z')), Symbol::End, 1),
            (State::Letter(letter('z')), Symbol::Letter(letter('a')), 2),
        ]);
        assert_eq!(from_json(json).unwrap(), expected);
    }

    #[test]
    fn other_versions_are_unsupported() {
        let json = r#"{"version": 2, "tables": {}}"#;
        assert!(matches!(
            from_json(json),
            Err(FormatError::UnsupportedVersion {
                found: 2,
                supported: 1
            })
        ));
    }

    #[test]
    fn missing_fields_are_rejected() {
        assert_rejected(r#"{"tables": {}}"#, "version");
        assert_rejected(r#"{"version": 1}"#, "tables");
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert_rejected(r#"{"version": 1, "tables": {}, "extra": 0}"#, "extra");
    }

    #[test]
    fn invalid_state_keys_are_rejected() {
        for key in ["end", "A", "ab", "", "é", "?", "START"] {
            let json = format!(r#"{{"version": 1, "tables": {{"{key}": {{}}}}}}"#);
            assert_rejected(&json, &format!("\"{key}\""));
        }
    }

    #[test]
    fn invalid_symbol_keys_are_rejected() {
        for key in ["start", "Z", "aa", "", "1", "END"] {
            let json = format!(r#"{{"version": 1, "tables": {{"a": {{"{key}": 1}}}}}}"#);
            assert_rejected(&json, &format!("\"{key}\""));
        }
    }

    #[test]
    fn duplicate_keys_are_rejected() {
        assert_rejected(
            r#"{"version": 1, "tables": {"a": {}, "a": {}}}"#,
            "duplicate key \"a\"",
        );
        assert_rejected(
            r#"{"version": 1, "tables": {"a": {"end": 1, "end": 2}}}"#,
            "duplicate key \"end\"",
        );
    }

    #[test]
    fn invalid_weights_are_rejected() {
        for weight in ["-1", "1.5", "\"3\"", "null", "18446744073709551616"] {
            let json = format!(r#"{{"version": 1, "tables": {{"a": {{"b": {weight}}}}}}}"#);
            assert!(from_json(&json).is_err(), "{json}");
        }
    }

    #[test]
    fn non_object_tables_are_rejected() {
        assert!(from_json(r#"{"version": 1, "tables": []}"#).is_err());
        assert!(from_json(r#"{"version": 1, "tables": {"a": [1]}}"#).is_err());
    }

    #[test]
    fn maximum_weight_is_accepted() {
        let json = r#"{"version": 1, "tables": {"a": {"b": 18446744073709551615}}}"#;
        let expected = model(&[(
            State::Letter(letter('a')),
            Symbol::Letter(letter('b')),
            u64::MAX,
        )]);
        assert_eq!(from_json(json).unwrap(), expected);
    }
}
