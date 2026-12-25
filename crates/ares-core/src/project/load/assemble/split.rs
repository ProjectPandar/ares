//! The other-vendor instance split (`bbs_3mf.cpp:2140-2185`): it runs on the
//! parsed objects, before saved names, settings and side files reach them.

use super::{
    ModelGraph, ObjectBuilder, ObjectIdCounter, ObjectIdentity, SliceError, collect_volumes,
};
use crate::{
    OrcaInt,
    options::RegionOptionOverrides,
    project::{
        domain::{ProjectInstance, ProjectModel, ProjectObject},
        load::{is_bbl_family_metadata, is_published_3mf_metadata},
        model_settings::{ModelSettings, ObjectSettings},
    },
};
use std::collections::BTreeMap;

/// Keep the first instance on each object and return one object for every
/// extra instance, in Native's append order.
pub(super) fn split_instances(
    graph: &ModelGraph,
    (settings, filename): (&ModelSettings, &str),
    builders: &mut BTreeMap<ObjectIdentity, ObjectBuilder>,
    models: &mut [ProjectModel],
    ids: &mut ObjectIdCounter,
) -> Result<Vec<ProjectObject>, SliceError> {
    let metadata = &graph.root().document.metadata;
    if is_bbl_family_metadata(metadata) || is_published_3mf_metadata(metadata) {
        return Ok(Vec::new());
    }
    let mut next_id = models
        .iter()
        .flat_map(ProjectModel::object_ids)
        .copied()
        .chain(settings.objects.iter().map(|object| object.id))
        .max()
        .map_or(1, |id| id + 1);
    // Only a sole object already has its name, the file's (:3758-3762).
    let name = if builders.len() == 1 {
        filename_stem(filename)
    } else {
        ""
    };
    // `m_objects` is ordered by the importer's (path, object ID) pair.
    let mut roots: Vec<_> = builders.iter_mut().collect();
    roots.sort_by_key(|(identity, _)| (graph.import_namespace(&identity.0), identity.1));
    let mut copies = Vec::new();
    for (identity, builder) in roots {
        if builder.instances.len() < 2 {
            continue;
        }
        // One "off" build item turns the original's auto-drop off (:2257).
        let auto_drop = builder.instances.iter().all(ProjectInstance::auto_drop);
        while builder.instances.len() > 1 {
            // `Model::add_object(const ModelObject&)` copies every instance
            // before the importer clears them (:2173-2175).
            let remaining = builder.instances.len();
            ids.add_object();
            for _ in 0..remaining {
                ids.add_instance();
            }
            ids.add_layer_height_profile();
            let popped = builder.instances.pop().unwrap();
            let instance = popped.into_split_copy([next_id, 0, ids.add_instance()]);
            let (volumes, component_files) =
                collect_volumes(graph, identity, &[], (name, i32::MAX), &mut Vec::new())?;
            for _ in &volumes {
                ids.add_volume();
            }
            let region = RegionOptionOverrides {
                extruder: Some(OrcaInt(1)),
                ..Default::default()
            };
            let mut copy = ProjectObject::new(
                identity.0.as_str().to_owned(),
                next_id,
                (name.to_owned(), String::new(), Default::default(), region),
                volumes,
                vec![instance],
            );
            copy.component_model_files = component_files;
            copy.split_allocation = Some(remaining as u32 + 2);
            for model in &mut *models {
                model.insert_object_after(identity.1, next_id);
            }
            copies.push(copy);
            next_id += 1;
        }
        builder.instances[0].set_auto_drop(auto_drop);
    }
    Ok(copies)
}

/// Saved-project exports look up settings by object; a copy has only the
/// importer's default extruder (:2381-2384).
pub(in crate::project::load) fn record_split_copies(
    objects: &[ProjectObject],
    settings: &mut ModelSettings,
) {
    let copies = objects.iter().filter(|object| object.is_split_copy());
    settings.objects.extend(copies.map(|object| ObjectSettings {
        id: object.id(),
        auto_drop: None,
        name: object.name().to_owned(),
        module: String::new(),
        overrides: Default::default(),
        region_overrides: object.region_overrides().clone(),
        options: Vec::new(),
        parts: Vec::new(),
        substitutions: Vec::new(),
    }));
}

fn filename_stem(filename: &str) -> &str {
    let basename = filename.rsplit('/').next().unwrap_or(filename);
    basename
        .rfind('.')
        .filter(|&index| index > 0)
        .map_or(basename, |index| &basename[..index])
}
