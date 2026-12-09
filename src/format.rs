use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, Serializer};

use crate::config::MODEL_FORMAT_VERSION;
use crate::error::FormatError;
use crate::model::{Model, Table};
use crate::symbol::{State, Symbol};

/// Encodes a model as JSON, leaving out zero weights and untrained tables.
pub fn encode(model: &Model) -> Result<Vec<u8>, FormatError> {
    let file = ModelFileRef {
        version: MODEL_FORMAT_VERSION,
        tables: TablesRef(model),
    };
    let mut bytes = serde_json::to_vec_pretty(&file)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn decode(bytes: &[u8]) -> Result<Model, FormatError> {
    let header: Header = serde_json::from_slice(bytes)?;
    if header.version != MODEL_FORMAT_VERSION {
        return Err(FormatError::UnsupportedVersion {
            found: header.version,
            expected: MODEL_FORMAT_VERSION,
        });
    }

    let file: ModelFile = serde_json::from_slice(bytes)?;
    let mut model = Model::new();
    for (state_key, weights) in file.tables {
        let state: State = state_key
            .parse()
            .map_err(|_| FormatError::UnknownState(state_key.clone()))?;
        let table = model.table_mut(state);
        for (symbol_key, weight) in weights {
            let symbol: Symbol = symbol_key.parse().map_err(|_| FormatError::UnknownSymbol {
                state: state_key.clone(),
                symbol: symbol_key.clone(),
            })?;
            table.set_weight(symbol, weight);
        }
    }
    Ok(model)
}

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelFile {
    #[allow(dead_code)]
    version: u32,
    tables: BTreeMap<String, BTreeMap<String, u64>>,
}

#[derive(Serialize)]
struct ModelFileRef<'a> {
    version: u32,
    tables: TablesRef<'a>,
}

struct TablesRef<'a>(&'a Model);

impl Serialize for TablesRef<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            self.0
                .tables()
                .filter(|(_, table)| !table.is_untrained())
                .map(|(state, table)| (state.to_string(), TableRef(table))),
        )
    }
}

struct TableRef<'a>(&'a Table);

impl Serialize for TableRef<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            self.0
                .weights()
                .filter(|&(_, weight)| weight > 0)
                .map(|(symbol, weight)| (symbol.to_string(), weight)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol::Letter;

    fn letter(c: char) -> Symbol {
        Symbol::Letter(Letter::from_ascii(c as u8).unwrap())
    }

    fn after(c: char) -> State {
        State::After(Letter::from_ascii(c as u8).unwrap())
    }

    fn sample_model() -> Model {
        let mut model = Model::new();
        model.table_mut(State::Start).set_weight(letter('h'), 3);
        model.table_mut(after('h')).set_weight(letter('i'), 2);
        model
            .table_mut(after('i'))
            .set_weight(Symbol::End, u64::MAX);
        model
    }

    #[test]
    fn round_trips() {
        let model = sample_model();
        assert_eq!(decode(&encode(&model).unwrap()).unwrap(), model);
    }

    #[test]
    fn untrained_model_round_trips() {
        let model = Model::new();
        assert_eq!(decode(&encode(&model).unwrap()).unwrap(), model);
    }

    #[test]
    fn encoding_is_sparse_and_ordered() {
        let json = String::from_utf8(encode(&sample_model()).unwrap()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "version": 1,
                "tables": {
                    "start": { "h": 3 },
                    "h": { "i": 2 },
                    "i": { "end": u64::MAX },
                },
            })
        );
        let start = json.find("\"start\"").unwrap();
        let h = json.find("\"h\":").unwrap();
        assert!(start < h);
        assert!(json.ends_with("}\n"));
    }

    #[test]
    fn rejects_other_versions() {
        let error = decode(br#"{"version": 2, "tables": []}"#).unwrap_err();
        assert!(matches!(
            error,
            FormatError::UnsupportedVersion {
                found: 2,
                expected: 1
            }
        ));
    }

    #[test]
    fn rejects_unknown_keys() {
        let error = decode(br#"{"version": 1, "tables": {"A": {}}}"#).unwrap_err();
        assert!(matches!(error, FormatError::UnknownState(key) if key == "A"));

        let error = decode(br#"{"version": 1, "tables": {"a": {"start": 1}}}"#).unwrap_err();
        assert!(matches!(
            error,
            FormatError::UnknownSymbol { state, symbol } if state == "a" && symbol == "start"
        ));

        let error = decode(br#"{"version": 1, "tables": {}, "extra": 0}"#).unwrap_err();
        assert!(matches!(error, FormatError::Json(_)));
    }

    #[test]
    fn rejects_invalid_json() {
        for input in [&b""[..], b"{", b"[]", br#"{"tables": {}}"#] {
            assert!(decode(input).is_err());
        }
        let negative = br#"{"version": 1, "tables": {"a": {"b": -1}}}"#;
        assert!(matches!(decode(negative), Err(FormatError::Json(_))));
    }
}
