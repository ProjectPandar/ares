use std::collections::BTreeMap;

use crate::SliceError;
use crate::project::{PackagePath, ProjectArchive, model_settings::ModelSettings};

use super::MODEL_SETTINGS_PATH;

pub(super) fn load(archive: &mut ProjectArchive<'_>) -> Result<Option<ModelSettings>, SliceError> {
    let requested = PackagePath::entry(MODEL_SETTINGS_PATH.as_bytes())?;
    let Some(settings_path) = archive.locate(&requested).cloned() else {
        return Ok(None);
    };
    let bytes = archive.read(&settings_path)?;
    let settings_index = archive.entry_index(&settings_path);
    let svg_paths = archive
        .paths()
        .filter(|path| {
            is_svg_shape_file(path.as_str()) && archive.entry_index(path) < settings_index
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut svg_files = BTreeMap::new();
    for path in svg_paths {
        let bytes = archive.read(&path)?;
        svg_files.insert(path.as_str().to_owned(), bytes);
    }
    ModelSettings::parse(&bytes, &svg_files).map(Some)
}

fn is_svg_shape_file(path: &str) -> bool {
    path.starts_with("3D/") && path.ends_with(".svg")
}
