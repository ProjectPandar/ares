use super::PlainLoadOptions;
use super::load::{PreparedPlain, finish_plain_load, prepare_plain};
use super::plain_labels::PlainLoad;
use crate::{ConfigOverrides, ImportedStl, LoadSettingsRequest, SliceError};

/// Merge several CLI `.3mf`/`.stl` inputs into one model before placement
/// (`OrcaSlicer.cpp:1728-1990,4039-4056`), then run the plain export path.
pub(crate) fn load_many_with_presets(
    inputs: &[(&[u8], &str)],
    options: PlainLoadOptions<'_>,
    presets: &LoadSettingsRequest<'_>,
    overrides: &ConfigOverrides,
) -> Result<PlainLoad, SliceError> {
    if inputs.is_empty() {
        return Err(super::super::deferred("expected one object"));
    }
    for (_, filename) in inputs {
        let lower = filename.to_ascii_lowercase();
        if !lower.ends_with(".3mf")
            && !lower.ends_with(".stl")
            && !lower.ends_with(".obj")
            && !lower.ends_with(".amf")
            && !lower.ends_with(".drc")
        {
            return Err(super::unsupported_cli_format());
        }
    }
    let mut origins: Vec<(String, i32)> = Vec::new();
    let mut spans: Vec<usize> = Vec::new();
    let mut input_keys: Vec<Vec<Vec<i32>>> = Vec::new();
    let mut models: Vec<crate::CliModel> = Vec::with_capacity(inputs.len());
    let mut embedded = None;
    let mut saved_count = 0_usize;
    let mut saved_spans = Vec::new();
    let mut first_bbl_family = false;
    let mut last_bbl_family = false;

    for (index, &(input, filename)) in inputs.iter().enumerate() {
        let lower = filename.to_ascii_lowercase();
        if lower.ends_with(".stl") {
            let stl = ImportedStl::read(input, filename).map_err(SliceError::model_read)?;
            let offset = stl.source_offset();
            let stl = stl.with_cli_source_offset(offset);
            last_bbl_family = false;
            spans.push(1);
            input_keys.push(vec![vec![0]]);
            origins.push((filename.to_owned(), 0));
            models.push(crate::CliModel::Stl(Box::new(stl)));
            continue;
        }
        if lower.ends_with(".obj") {
            let model = crate::CliModel::obj(input, filename)?;
            last_bbl_family = false;
            spans.push(1);
            input_keys.push(vec![vec![0]]);
            origins.push((filename.to_owned(), 0));
            models.push(model);
            continue;
        }
        if lower.ends_with(".amf") {
            let (model, _) = crate::CliModel::amf(input, filename)?;
            let crate::CliModel::Amf(ref amf_objects, _, _) = model else {
                unreachable!();
            };
            let count = amf_objects.len();
            last_bbl_family = false;
            spans.push(count);
            input_keys.push(object_sharing_keys(amf_objects));
            origins.extend((0..count).map(|offset| (filename.to_owned(), offset as i32)));
            models.push(model);
            continue;
        }
        if lower.ends_with(".drc") {
            let model = crate::CliModel::drc(input, filename)?;
            last_bbl_family = false;
            spans.push(1);
            input_keys.push(vec![vec![0]]);
            origins.push((filename.to_owned(), 0));
            models.push(model);
            continue;
        }
        let PreparedPlain {
            project,
            bbl_family,
            embedded: item_embedded,
            has_model_settings,
            ..
        } = prepare_plain(input, filename, options.plate)?;
        if index > 0 && bbl_family {
            return Err(SliceError::FileListInvalidOrder);
        }
        let count = project.objects().len();
        if index == 0 {
            first_bbl_family = bbl_family;
            embedded = item_embedded;
            if inputs.len() > 1
                && let Some(entry) = embedded.as_mut()
            {
                // OrcaSlicer.cpp:4043-4054 merges `m_models` into a fresh `Model m;`
                // without copying `m_models[0]`'s root `<metadata>` entries.
                entry.metadata.clear();
            }
            if has_model_settings {
                saved_count = count;
            }
        }
        if index > 0 && has_model_settings {
            let start: usize = spans.iter().sum();
            saved_spans.push(start..start + count);
        }
        last_bbl_family = bbl_family;
        spans.push(count);
        input_keys.push(object_sharing_keys(project.objects()));
        origins.extend((0..count).map(|offset| (filename.to_owned(), offset as i32)));
        models.push(if has_model_settings {
            crate::CliModel::Saved(Box::new(project))
        } else {
            crate::CliModel::Plain(Box::new(project), None)
        });
    }

    let split_allocations = models.iter().map(crate::CliModel::split_allocations).sum();
    let mut project = crate::Project::from_cli_models_with_splits(models, split_allocations);
    if saved_count > 0 {
        for (position, object) in project
            .objects_mut()
            .iter_mut()
            .enumerate()
            .skip(saved_count)
        {
            if saved_spans.iter().any(|span| span.contains(&position)) {
                continue;
            }
            let (source_file, source_object) = origins
                .get(position)
                .cloned()
                .unwrap_or_else(|| (inputs[0].1.to_owned(), position as i32));
            seed_trailing_object(object, (&source_file, source_object));
        }
    }
    let mut next_key = 0_i32;
    let mut object_index = 0_usize;
    for keys_in_input in &input_keys {
        let mut remap = std::collections::BTreeMap::new();
        for keys_in_object in keys_in_input {
            let object = &mut project.objects_mut()[object_index];
            object_index += 1;
            for (volume, &old_key) in object.volumes_mut().iter_mut().zip(keys_in_object) {
                let key = remap_sharing_key(&mut remap, &mut next_key, old_key);
                volume.set_mesh_sharing_key(key);
            }
        }
    }
    let fresh = super::plain_labels::fresh_volumes_many(project.objects(), &spans);
    finish_plain_load(super::load::FinishPlainLoad {
        project,
        filename: inputs[0].1,
        options,
        presets,
        overrides,
        embedded,
        ground: !last_bbl_family,
        published: false,
        fresh: Some(fresh),
        obj_offsets: false,
        source_origins: Some(&origins),
        saved_count,
        ground_from: if first_bbl_family && inputs.len() > 1 && saved_count == 0 {
            spans[0]
        } else {
            0
        },
    })
}

fn object_sharing_keys(objects: &[crate::ProjectObject]) -> Vec<Vec<i32>> {
    objects
        .iter()
        .map(|object| {
            object
                .volumes()
                .iter()
                .map(|volume| volume.mesh_sharing_key_value())
                .collect()
        })
        .collect()
}

fn remap_sharing_key(
    remap: &mut std::collections::BTreeMap<i32, i32>,
    next_key: &mut i32,
    old_key: i32,
) -> i32 {
    if let Some(&key) = remap.get(&old_key) {
        return key;
    }
    let key = *next_key;
    *next_key += 1;
    remap.insert(old_key, key);
    key
}

fn seed_trailing_object(
    object: &mut crate::ProjectObject,
    (source_file, source_object): (&str, i32),
) {
    for (volume_index, volume) in object.volumes_mut().iter_mut().enumerate() {
        seed_trailing_source(volume, source_file, source_object, volume_index);
    }
}

fn seed_trailing_source(
    volume: &mut crate::ProjectVolume,
    source_file: &str,
    source_object: i32,
    volume_index: usize,
) {
    let source = &mut volume.source_provenance;
    if source.input_file.is_empty() {
        source.input_file = source_file.to_owned();
    }
    if source.object_index < 0 {
        source.object_index = source_object;
    }
    if source.volume_index < 0 {
        source.volume_index = volume_index as i32;
    }
}
