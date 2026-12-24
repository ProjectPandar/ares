use super::PlainLoadOptions;
use super::load::{PreparedPlain, finish_plain_load, prepare_plain};
use super::plain_labels::PlainLoad;
use crate::{ConfigOverrides, LoadSettingsRequest, SliceError};

/// Merge several plain CLI inputs into one model before placement
/// (`OrcaSlicer.cpp:4039-4056`), then run the single-input plain export path.
pub(crate) fn load_many_with_presets(
    inputs: &[(&[u8], &str)],
    options: PlainLoadOptions,
    presets: &LoadSettingsRequest<'_>,
    overrides: &ConfigOverrides,
) -> Result<PlainLoad, SliceError> {
    if inputs.is_empty() {
        return Err(super::super::deferred("expected one object"));
    }
    for (_, filename) in inputs {
        if !filename.to_ascii_lowercase().ends_with(".3mf") {
            return Err(super::super::deferred("expected an STL or a plain 3MF"));
        }
    }
    let first = prepare_plain(inputs[0].0, inputs[0].1)?;
    if first.has_model_settings {
        return Err(super::super::deferred("multiple saved projects"));
    }
    let first_count = first.project.objects().len();
    let mut origins: Vec<(String, i32)> = (0..first_count)
        .map(|index| (inputs[0].1.to_owned(), index as i32))
        .collect();
    let PreparedPlain {
        project: first_project,
        bbl_family,
        copy_count,
        embedded,
        ..
    } = first;
    let mut spans = vec![(first_count, copy_count)];
    let mut last_bbl_family = bbl_family;
    let mut input_keys: Vec<Vec<Vec<i32>>> = Vec::new();
    input_keys.push(
        first_project
            .objects()
            .iter()
            .map(|object| {
                object
                    .volumes()
                    .iter()
                    .map(|volume| volume.mesh_sharing_key_value())
                    .collect()
            })
            .collect(),
    );
    let mut models = Vec::with_capacity(inputs.len());
    models.push(crate::CliModel::Plain(first_project.objects().to_vec()));
    for (input, filename) in &inputs[1..] {
        let prepared = prepare_plain(input, filename)?;
        if prepared.has_model_settings {
            return Err(super::super::deferred("multiple saved projects"));
        }
        if prepared.bbl_family {
            return Err(crate::SliceError::FileListInvalidOrder);
        }
        last_bbl_family = prepared.bbl_family;
        spans.push((prepared.project.objects().len(), prepared.copy_count));
        input_keys.push(
            prepared
                .project
                .objects()
                .iter()
                .map(|object| {
                    object
                        .volumes()
                        .iter()
                        .map(|volume| volume.mesh_sharing_key_value())
                        .collect()
                })
                .collect(),
        );
        origins.extend(
            (0..prepared.project.objects().len())
                .map(|index| ((*filename).to_owned(), index as i32)),
        );
        models.push(crate::CliModel::Plain(prepared.project.objects().to_vec()));
    }
    let split_copies: u32 = spans.iter().map(|(_, copies)| *copies as u32).sum();
    let mut project = crate::Project::from_cli_models_with_splits(models, split_copies);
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
        fresh: Some(fresh),
        copy_count: 0,
        obj_offsets: false,
        source_origins: Some(&origins),
    })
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
