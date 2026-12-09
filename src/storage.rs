use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::{APP_NAME, MODEL_FILE_NAME, TEMP_FILE_SUFFIX};
use crate::error::Error;
use crate::format;
use crate::model::Model;

pub fn default_model_path() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join(APP_NAME).join(MODEL_FILE_NAME))
}

/// Loads a model file, treating a missing file as an untrained model.
pub fn load(path: &Path) -> Result<Model, Error> {
    match fs::read(path) {
        Ok(bytes) => format::decode(&bytes).map_err(|source| Error::Model {
            path: path.to_owned(),
            source,
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Model::new()),
        Err(source) => Err(Error::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

/// Saves a model file, creating its parent directories.
///
/// Writes a temporary file and renames it, so an interrupted save leaves the old file intact.
pub fn save(path: &Path, model: &Model) -> Result<(), Error> {
    let bytes = format::encode(model).map_err(|source| Error::Model {
        path: path.to_owned(),
        source,
    })?;
    let write_error = |source| Error::Write {
        path: path.to_owned(),
        source,
    };

    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(write_error)?;
    }
    let temp_path = temp_path(path);
    fs::write(&temp_path, bytes)
        .and_then(|()| fs::rename(&temp_path, path))
        .map_err(|source| {
            let _ = fs::remove_file(&temp_path);
            write_error(source)
        })
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(TEMP_FILE_SUFFIX);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::training::train;

    #[test]
    fn default_path_is_in_the_data_directory() {
        if let Some(path) = default_model_path() {
            assert!(path.ends_with(Path::new(APP_NAME).join(MODEL_FILE_NAME)));
        }
    }

    #[test]
    fn missing_file_is_untrained() {
        let dir = tempfile::tempdir().unwrap();
        let model = load(&dir.path().join("missing.json")).unwrap();
        assert_eq!(model, Model::new());
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/dirs/model.json");
        let mut model = Model::new();
        train(&mut model, &b"round trip"[..]).unwrap();

        save(&path, &model).unwrap();

        assert_eq!(load(&path).unwrap(), model);
        assert!(!temp_path(&path).exists());
    }

    #[test]
    fn save_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("model.json");
        let mut model = Model::new();
        save(&path, &model).unwrap();
        train(&mut model, &b"more"[..]).unwrap();

        save(&path, &model).unwrap();

        assert_eq!(load(&path).unwrap(), model);
    }

    #[test]
    fn invalid_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("model.json");
        fs::write(&path, "not json").unwrap();
        assert!(matches!(load(&path), Err(Error::Model { .. })));
    }

    #[test]
    fn unreadable_path_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(load(dir.path()), Err(Error::Read { .. })));
    }

    #[test]
    fn unwritable_path_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("file");
        fs::write(&blocker, "").unwrap();
        let result = save(&blocker.join("model.json"), &Model::new());
        assert!(matches!(result, Err(Error::Write { .. })));
    }
}
