use std::collections::{BTreeMap, BTreeSet};

use crate::{ConfigSubstitution, OrcaInt, SliceError};

use super::{colors, graph::ModelGraph, metadata::MetadataIndex};
use crate::options::{ObjectOptionOverrides, RegionOptionOverrides};
use crate::project::{
    PackagePath,
    domain::{
        ProjectInstance, ProjectModel, ProjectObject, ProjectVolume, object_id::ObjectIdCounter,
    },
    model_settings::{ModelSettings, ObjectSettings},
};

mod component_graph;
mod prusa;
pub(super) use prusa::prusa_domain;
mod split;
pub(super) use split::record_split_copies;
mod volumes;
use component_graph::{validate_bare_metadata_identity, validate_component_cycles};
use volumes::collect_volumes;

type ObjectIdentity = (PackagePath, u32);

struct ObjectBuilder {
    metadata: (String, String, ObjectOptionOverrides, RegionOptionOverrides),
    volumes: Vec<ProjectVolume>,
    component_files: BTreeSet<String>,
    instances: Vec<ProjectInstance>,
    allocated_labels: Vec<u32>,
}

pub(super) fn project_domain(
    graph: &ModelGraph,
    metadata: &mut MetadataIndex,
    settings: &ModelSettings,
    (filament_limit, filename): (i32, &str),
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<(Vec<ProjectModel>, Vec<ProjectObject>), SliceError> {
    let mut models: Vec<_> = graph
        .models
        .iter()
        .map(|model| {
            ProjectModel::new(
                model.path.as_str().to_owned(),
                model
                    .document
                    .resources
                    .objects
                    .iter()
                    .map(|object| object.id)
                    .collect(),
            )
        })
        .collect();

    let root = graph.root();
    let build_roots = validate_bare_metadata_identity(graph, root)?;
    validate_component_cycles(graph, &build_roots)?;
    let group_extruders = colors::group_extruders(graph);

    let mut object_ids = ObjectIdCounter::model_read();
    let mut builders = BTreeMap::<ObjectIdentity, ObjectBuilder>::new();
    let mut order = Vec::new();
    for item in &root.document.build.items {
        let target_path = graph.component_target(root, item.path.as_deref());
        let (_, source_object) = graph.object(&target_path, item.object_id)?;
        let identity = (target_path.clone(), item.object_id);
        let instance_id = builders
            .get(&identity)
            .map_or(0, |builder| builder.instances.len() as u32);
        let saved_label = metadata.saved_labels.get(&(item.object_id, instance_id));

        if let std::collections::btree_map::Entry::Vacant(entry) = builders.entry(identity.clone())
        {
            object_ids.add_object();
            let source_settings = metadata
                .object_settings
                .get(&item.object_id)
                .map(|index| &settings.objects[*index]);
            let object_ordinal = order.len() + 1;
            let object_metadata = object_metadata(
                source_settings,
                &source_object.name,
                source_object.pid,
                object_ordinal,
                (&group_extruders, filament_limit),
            );
            if let Some(settings) = source_settings {
                substitutions.extend(settings.substitutions.iter().cloned());
            }
            let (volumes, component_files) = collect_volumes(
                graph,
                &identity,
                source_settings.map_or(&[], |object| object.parts.as_slice()),
                (&object_metadata.0, filament_limit),
                substitutions,
            )?;
            entry.insert(ObjectBuilder {
                volumes,
                component_files,
                metadata: object_metadata,
                instances: Vec::new(),
                allocated_labels: Vec::new(),
            });
            order.push(identity.clone());
        }
        // bbs_3mf.cpp:4381–4448 creates build instances before deferred volumes (:5212).
        let allocated_label_id = object_ids.add_instance();
        // The object metadata `auto_drop` wins over the legacy build-item
        // attribute (`bbs_3mf.cpp:2263-2270`, metadata read at `:4502`;
        // a Native 2.5 save writes only the metadata carrier, `:8313`):
        // present metadata parses as a binary bool (atoi != 0), absent
        // metadata keeps the build item's flag.
        let auto_drop = metadata
            .object_settings
            .get(&item.object_id)
            .and_then(|index| settings.objects[*index].auto_drop.as_deref())
            .map_or(item.auto_drop, |text| {
                let digits = text.trim_ascii_start().trim_start_matches(['+', '-']);
                digits
                    .bytes()
                    .take_while(|b| b.is_ascii_digit())
                    .any(|b| b != b'0')
            });
        let instance = match saved_label {
            Some(label) if label.loaded => ProjectInstance::new(
                [item.object_id, instance_id, label.identify_id],
                item.printable,
                auto_drop,
                item.transform,
            ),
            _ => ProjectInstance::unassigned(
                [item.object_id, instance_id, allocated_label_id],
                item.printable,
                auto_drop,
                item.transform,
                saved_label.map(|label| label.identify_id),
            ),
        };
        let builder = builders.get_mut(&identity).unwrap();
        builder.instances.push(instance);
        builder.allocated_labels.push(allocated_label_id);
    }

    let mut used_labels = BTreeSet::new();
    let mut identify_ids = BTreeMap::new();
    for identity in &order {
        let builder = builders.get_mut(identity).unwrap();
        for (instance, &allocated) in builder.instances.iter_mut().zip(&builder.allocated_labels) {
            let current = instance.identify_id();
            if used_labels.insert(current) {
                identify_ids.insert(
                    (instance.object_id(), instance.instance_id()),
                    instance.identify_id(),
                );
                continue;
            }
            let mut fresh = allocated;
            while !used_labels.insert(fresh) {
                fresh = fresh.saturating_add(1);
            }
            instance.use_fresh_label(fresh);
            identify_ids.insert(
                (instance.object_id(), instance.instance_id()),
                instance.identify_id(),
            );
        }
    }
    for plate in &mut metadata.plates {
        for entry in plate.instances_mut() {
            if let Some(&identify) = identify_ids.get(&(entry[0], entry[1])) {
                entry[2] = identify;
            }
        }
    }

    if let Some(assemble) = settings
        .assemble
        .as_ref()
        .filter(|doc| !doc.items.is_empty())
    {
        let build_ids: BTreeMap<_, _> = build_roots.iter().map(|root| (root.1, root)).collect();
        for item in &assemble.items {
            let Some(identity) = u32::try_from(item.object_id)
                .ok()
                .and_then(|id| build_ids.get(&id))
            else {
                return Err(invalid(format!(
                    "can not find object for assemble item, id= {}",
                    item.object_id
                )));
            };
            // bbs_3mf.cpp:5025–5047: absent objects fail; absent instances are ignored.
            if let Ok(ordinal) = usize::try_from(item.instance_id)
                && let Some(instance) = builders
                    .get_mut(*identity)
                    .unwrap()
                    .instances
                    .get_mut(ordinal)
            {
                instance.set_assemble(item.state());
            }
        }
    }

    let copies = split::split_instances(
        graph,
        (settings, filename),
        &mut builders,
        &mut models,
        &mut object_ids,
    )?;
    let objects = order
        .into_iter()
        .map(|identity| {
            let builder = builders.remove(&identity).unwrap();
            let mut object = ProjectObject::new(
                identity.0.as_str().to_owned(),
                identity.1,
                builder.metadata,
                builder.volumes,
                builder.instances,
            );
            if identity.0 == root.path {
                object.backup_id = graph.root_backup_ids.get(&identity.1).copied();
            }
            object.component_model_files = builder.component_files;
            object
        })
        .chain(copies)
        .collect();
    Ok((models, objects))
}

fn object_metadata(
    saved: Option<&ObjectSettings>,
    xml_name: &str,
    pid: i32,
    ordinal: usize,
    (group_extruders, filament_limit): (&BTreeMap<i32, i32>, i32),
) -> (String, String, ObjectOptionOverrides, RegionOptionOverrides) {
    let (name, module, overrides, mut region) = if let Some(settings) = saved {
        (
            settings.name.clone(),
            settings.module.clone(),
            settings.overrides.clone(),
            settings.region_overrides.clone(),
        )
    } else {
        let name = if xml_name.is_empty() {
            format!("Object_{ordinal}")
        } else {
            xml_name.to_owned()
        };
        let region = RegionOptionOverrides {
            extruder: group_extruders.get(&pid).copied().map(OrcaInt),
            ..Default::default()
        };
        (name, String::new(), Default::default(), region)
    };
    // bbs_3mf.cpp:2376–2384 applies the object default before slicing.
    let selector = region.extruder.map_or(0, |selector| selector.0);
    if selector == 0 || selector > filament_limit {
        region.extruder = Some(OrcaInt(1));
    }
    (name, module, overrides, region)
}

fn invalid(reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project model graph: {reason}"))
}
