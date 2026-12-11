mod v1;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::model::Model;

#[derive(Debug, Error)]
pub enum FormatError {
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported model file version {found} (supported: {supported})")]
    UnsupportedVersion { found: u32, supported: u32 },
}

#[derive(Debug, Error)]
pub enum ModelFileError {
    #[error("cannot read the model file {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write the model file {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("invalid model file {}: {source}", path.display())]
    Format { path: PathBuf, source: FormatError },
}

#[derive(Deserialize)]
struct VersionProbe {
    version: u32,
}

pub fn to_json(model: &Model) -> String {
    v1::to_json(model)
}

pub fn from_json(json: &str) -> Result<Model, FormatError> {
    let VersionProbe { version } = serde_json::from_str(json)?;
    match version {
        v1::VERSION => v1::from_json(json),
        found => Err(FormatError::UnsupportedVersion {
            found,
            supported: v1::VERSION,
        }),
    }
}

/// Loads the model file at `path`. A missing file is an untrained model.
pub fn load(path: &Path) -> Result<Model, ModelFileError> {
    let json = match fs::read_to_string(path) {
        Ok(json) => json,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Model::default()),
        Err(source) => {
            return Err(ModelFileError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    from_json(&json).map_err(|source| ModelFileError::Format {
        path: path.to_path_buf(),
        source,
    })
}

/// Saves the model file at `path`, creating its parent directories. The file is written to a
/// temporary file first and then renamed over `path`, so a failed save keeps the previous model.
pub fn save(path: &Path, model: &Model) -> Result<(), ModelFileError> {
    let write_error = |source: io::Error| ModelFileError::Write {
        path: path.to_path_buf(),
        source,
    };
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    fs::create_dir_all(directory).map_err(write_error)?;
    let mut file = NamedTempFile::new_in(directory).map_err(write_error)?;
    file.write_all(to_json(model).as_bytes())
        .map_err(write_error)?;
    file.as_file().sync_all().map_err(write_error)?;
    file.persist(path)
        .map_err(|error| write_error(error.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::config::SYMBOL_COUNT;
    use crate::symbol::Symbol;
    use crate::table::Table;

    fn trained_model() -> Model {
        Model::from_fn(|state| {
            let mut weights = [0; SYMBOL_COUNT];
            weights[Symbol::End.index()] = state.index() as u64 + 1;
            Table::from_weights(weights)
        })
    }

    fn files_in(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn version_is_checked_before_the_rest_of_the_file() {
        let json = r#"{"version": 2, "tables": [1, 2, 3], "new_field": true}"#;
        assert!(matches!(
            from_json(json),
            Err(FormatError::UnsupportedVersion {
                found: 2,
                supported: 1
            })
        ));
    }

    #[test]
    fn invalid_versions_are_rejected() {
        for json in [
            r#"{"tables": {}}"#,
            r#"{"version": "1", "tables": {}}"#,
            r#"{"version": -1, "tables": {}}"#,
            r#"{"version": 1.0, "tables": {}}"#,
            r#"{"version": 4294967296, "tables": {}}"#,
            "[]",
            "",
            "{",
        ] {
            assert!(
                matches!(from_json(json), Err(FormatError::Json(_))),
                "{json}"
            );
        }
    }

    #[test]
    fn unsupported_version_message_names_both_versions() {
        let error = from_json(r#"{"version": 7}"#).unwrap_err();
        assert_eq!(
            error.to_string(),
            "unsupported model file version 7 (supported: 1)"
        );
    }

    #[test]
    fn json_round_trips() {
        let model = trained_model();
        assert_eq!(from_json(&to_json(&model)).unwrap(), model);
    }

    #[test]
    fn loading_a_missing_file_gives_an_untrained_model() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("missing").join("model.json");
        assert_eq!(load(&path).unwrap(), Model::default());
        assert!(!path.parent().unwrap().exists());
    }

    #[test]
    fn saved_model_loads_back() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("model.json");
        save(&path, &trained_model()).unwrap();
        assert_eq!(load(&path).unwrap(), trained_model());
    }

    #[test]
    fn saving_creates_parent_directories() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("a").join("b").join("model.json");
        save(&path, &Model::default()).unwrap();
        assert_eq!(load(&path).unwrap(), Model::default());
    }

    #[test]
    fn saving_overwrites_the_previous_model() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("model.json");
        save(&path, &trained_model()).unwrap();
        save(&path, &Model::default()).unwrap();
        assert_eq!(load(&path).unwrap(), Model::default());
    }

    #[test]
    fn saving_leaves_no_temporary_files() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("model.json");
        save(&path, &trained_model()).unwrap();
        save(&path, &trained_model()).unwrap();
        assert_eq!(files_in(directory.path()), ["model.json"]);
    }

    #[test]
    fn saved_file_is_the_json_of_the_model() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("model.json");
        save(&path, &trained_model()).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            to_json(&trained_model())
        );
    }

    #[test]
    fn loading_an_invalid_file_names_the_path() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("model.json");
        fs::write(&path, "not json").unwrap();
        let error = load(&path).unwrap_err();
        assert!(matches!(error, ModelFileError::Format { .. }));
        assert!(error.to_string().contains(&path.display().to_string()));
    }

    #[test]
    fn loading_a_directory_is_a_read_error() {
        let directory = TempDir::new().unwrap();
        let error = load(directory.path()).unwrap_err();
        assert!(matches!(error, ModelFileError::Read { .. }));
        assert!(
            error
                .to_string()
                .contains(&directory.path().display().to_string())
        );
    }

    #[test]
    fn saving_under_a_file_is_a_write_error() {
        let directory = TempDir::new().unwrap();
        let blocker = directory.path().join("blocker");
        fs::write(&blocker, "").unwrap();
        let path = blocker.join("model.json");
        let error = save(&path, &Model::default()).unwrap_err();
        assert!(matches!(error, ModelFileError::Write { .. }));
        assert!(error.to_string().contains(&path.display().to_string()));
    }
}
