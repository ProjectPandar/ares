use std::collections::{BTreeMap, BTreeSet};

use crate::SliceError;
use crate::project::{PackagePath, ProjectArchive, model_settings::ModelSettings};

use super::MODEL_SETTINGS_PATH;
use crate::project::model_settings::plate_id;

pub(super) fn load(archive: &mut ProjectArchive<'_>) -> Result<Option<ModelSettings>, SliceError> {
    let indices = archive.matching_entries(MODEL_SETTINGS_PATH);
    if indices.is_empty() {
        return Ok(None);
    }
    let svg_paths: Vec<(usize, PackagePath)> = archive
        .visible_entries()
        .filter(|(_, path)| is_svg_shape_file(path.as_str()))
        .map(|(index, path)| (index, path.clone()))
        .collect();
    let mut merged = ModelSettings::default();
    let mut object_ids = BTreeSet::new();
    let mut plate_ids = BTreeSet::new();
    for index in indices {
        let bytes = archive.read_index(index)?;
        let svg_files: BTreeMap<String, Vec<u8>> = svg_paths
            .iter()
            .filter(|(svg_index, _)| *svg_index < index)
            .filter_map(|(svg_index, path)| {
                archive
                    .read_index(*svg_index)
                    .ok()
                    .map(|bytes| (path.as_str().to_owned(), bytes))
            })
            .collect();
        let parsed = ModelSettings::parse(&bytes, &svg_files)?;
        for object in parsed.objects {
            if !object_ids.insert(object.id) {
                return Err(SliceError::InvalidInput(
                    "Duplicated object id in model_settings.config".to_owned(),
                ));
            }
            merged.objects.push(object);
        }
        for plate in parsed.plates {
            if plate_ids.insert(plate_id(&plate)) {
                merged.plates.push(plate);
            }
        }
        if let Some(assemble) = parsed.assemble {
            match &mut merged.assemble {
                Some(existing) => existing.items.extend(assemble.items),
                None => merged.assemble = Some(assemble),
            }
        }
    }
    merged.plates.sort_by_key(plate_id);
    Ok(Some(merged))
}

fn is_svg_shape_file(path: &str) -> bool {
    path.starts_with("3D/") && path.ends_with(".svg")
}
