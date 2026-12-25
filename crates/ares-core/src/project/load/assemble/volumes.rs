use std::collections::{BTreeSet, VecDeque};

use super::super::{graph::ModelGraph, mesh_prepare, volume_metadata};
use super::ObjectIdentity;
use crate::{
    ConfigSubstitution, OrcaInt, SliceError,
    project::{ProjectVolume, model_settings::PartSettings, transform::Transform3d},
};

const MAX_COMPONENT_REFERENCES: usize = 100_000;

pub(super) fn collect_volumes(
    graph: &ModelGraph,
    root: &ObjectIdentity,
    parts: &[PartSettings],
    (object_name, saved_filament_limit): (&str, Option<i32>),
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<(Vec<ProjectVolume>, BTreeSet<String>), SliceError> {
    let mut pending = VecDeque::from([(
        graph.import_namespace(&root.0).to_owned(),
        root.1,
        Transform3d::IDENTITY,
    )]);
    let mut component_references = 0_usize;
    let mut output = Vec::new();
    let mut files = BTreeSet::new();
    let mut unnamed_count = 0_usize;

    while let Some((path, object_id, accumulated)) = pending.pop_front() {
        let Some((model, object)) = graph.imported_object(&path, object_id) else {
            // bbs_3mf.cpp:4867-4891: absent literal importer IDs do not expand.
            continue;
        };
        files.insert(model.path.as_str().to_owned());
        if let Some(components) = object
            .components
            .as_ref()
            .filter(|components| !components.components.is_empty())
        {
            // _generate_current_object_list (bbs_3mf.cpp:5171–5209) counts children before enqueueing.
            component_references = component_references.saturating_add(components.components.len());
            if component_references > MAX_COMPONENT_REFERENCES {
                return Err(SliceError::InvalidInput(
                    "invalid 3mf: cyclic or too many component references".to_owned(),
                ));
            }
            for component in &components.components {
                // Main components use their literal p:path; ObjectImporter
                // components use their own namespace (:3851-3872/5564-5584).
                let child_path = component
                    .path
                    .as_deref()
                    .filter(|_| path.is_empty())
                    .unwrap_or(&path)
                    .to_owned();
                pending.push_back((
                    child_path,
                    component.object_id,
                    accumulated.then(component.transform),
                ));
            }
            continue;
        }
        let Some(mesh) = &object.mesh else {
            continue;
        };
        if mesh.vertices.vertices.is_empty() || mesh.triangles.triangles.is_empty() {
            continue;
        }
        mesh.validate_indices()?;
        let mut selected = volume_metadata::select(parts, output.len(), object.id)?;
        substitutions.extend(std::mem::take(&mut selected.substitutions));
        // bbs_3mf.cpp:2386-2400 clamps multi-volume part extruders.
        if let Some(max_filament_id) = saved_filament_limit {
            normalize_loaded_extruder(&mut selected.region_overrides.extruder, max_filament_id);
        }
        selected.name = volume_name(selected.name, object_name, &mut unnamed_count);
        let prepared = mesh_prepare::prepare(
            mesh,
            model.document.unit,
            accumulated,
            selected.mesh_statistics,
        );
        let mut volume = ProjectVolume::new(
            model.path.as_str().to_owned(),
            object.id,
            prepared.mesh,
            prepared.transform,
            (
                selected.name,
                selected.volume_type,
                selected.region_overrides,
                selected.source_transform,
            ),
        );
        let key = selected
            .mesh_shared_id
            .filter(|key| *key != -1)
            .unwrap_or(object.id as i32);
        volume.set_mesh_preparation(prepared.init_shift, accumulated, key);
        volume.set_precise_seam(selected.precise_seam);
        volume.source_provenance = selected.source_provenance;
        volume.other_options = selected.other_options;
        volume.emboss_shape = selected.emboss_shape;
        volume.text_configuration = selected.text_configuration;
        output.push(volume);
    }
    // bbs_3mf.cpp:2386–2389 erases the sole loaded volume's extruder option.
    if let [volume] = output.as_mut_slice() {
        volume.clear_extruder();
    }
    Ok((output, files))
}

fn volume_name(name: String, object_name: &str, unnamed_count: &mut usize) -> String {
    if !name.is_empty() {
        return name;
    }
    *unnamed_count += 1;
    ProjectVolume::default_name(object_name, *unnamed_count)
}

fn normalize_loaded_extruder(extruder: &mut Option<OrcaInt>, max_filament_id: i32) {
    let Some(OrcaInt(value)) = *extruder else {
        return;
    };
    if value == 0 {
        *extruder = None;
    } else if value > max_filament_id {
        *extruder = Some(OrcaInt(1));
    }
}
