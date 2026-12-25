use super::super::{MeshResources, SavedPlate};
use super::load::PlainEmbedded;
use super::{Build, ModelDocument, Object, build_transform::PlainBuildTransform};

pub(crate) struct PlainLoad {
    pub objects: Vec<Object>,
    pub embedded: Option<PlainEmbedded>,
    /// Settings composed from preset files, for an input without its own.
    pub settings: Option<Vec<u8>>,
    pub(in crate::project::export) mesh_resources: Option<MeshResources>,
    pub(in crate::project::export) plates: Vec<SavedPlate>,
    pub(in crate::project::export) project_presets: Vec<crate::project::ProjectPreset>,
}

// PartPlate.cpp:8374-8385,8450-8455 stores the rebuilt plate membership.
// Virtual-bed items stay in the model but have no physical plate entry.
pub(super) fn arranged_plates(
    project: &crate::Project,
    indices: &std::collections::HashMap<u32, usize>,
) -> Vec<SavedPlate> {
    project
        .plates()
        .iter()
        .map(|plate| {
            let mut instances: Vec<_> = plate
                .instances()
                .iter()
                .map(|&[object, instance, label]| (indices[&object], instance, label))
                .collect();
            instances.sort_unstable();
            SavedPlate::plain(instances)
        })
        .collect()
}

pub(super) type InstanceLabels = std::collections::BTreeMap<(u32, usize), u32>;

/// Fresh volumes by object and volume index in upstream generation order
/// (`bbs_3mf.cpp:2140-2185` split copies first, then originals at
/// `:2257-2317`): the first volume per sharing key is fresh
/// (`center_geometry_after_creation`, `Model.cpp:2793-2808`); later
/// volumes reuse the shared mesh (`:5346-5374`) and keep zero offset.
pub(super) fn fresh_volumes(
    objects: &[crate::ProjectObject],
    copy_count: usize,
) -> std::collections::BTreeSet<(u32, usize)> {
    let (originals, copies) = objects.split_at(objects.len() - copy_count);
    let mut roots: Vec<_> = originals.iter().collect();
    roots.sort_by_key(|object| object.id());
    let mut seen = std::collections::HashSet::new();
    let mut fresh = std::collections::BTreeSet::new();
    for object in copies.iter().chain(roots) {
        for (index, volume) in object.volumes().iter().enumerate() {
            if seen.insert(volume.mesh_sharing_key()) {
                fresh.insert((object.id(), index));
            }
        }
    }
    fresh
}

pub(super) fn fresh_volumes_many(
    objects: &[crate::ProjectObject],
    inputs: &[(usize, usize)],
) -> std::collections::BTreeSet<(u32, usize)> {
    let mut seen = std::collections::HashSet::new();
    let mut fresh = std::collections::BTreeSet::new();
    let mut start = 0;
    for &(len, copy_count) in inputs {
        let span = &objects[start..start + len];
        let split = len - copy_count;
        for object in span[split..].iter().chain(span[..split].iter()) {
            mark_fresh_object(object, &mut seen, &mut fresh);
        }
        start += len;
    }
    fresh
}

fn mark_fresh_object(
    object: &crate::ProjectObject,
    seen: &mut std::collections::HashSet<u32>,
    fresh: &mut std::collections::BTreeSet<(u32, usize)>,
) {
    for (index, volume) in object.volumes().iter().enumerate() {
        if seen.insert(volume.mesh_sharing_key()) {
            fresh.insert((object.id(), index));
        }
    }
}

pub(super) fn filename_stem(filename: &str) -> String {
    let end = if filename.to_ascii_lowercase().ends_with(".3mf") {
        filename.len() - 4
    } else {
        filename
            .rfind('.')
            .filter(|index| *index > 0)
            .unwrap_or(filename.len())
    };
    filename[..end].to_owned()
}

/// Plate `identify_id` allocation in upstream construction order
/// (`_create_object_instance` `bbs_3mf.cpp:4361`, the split at
/// `:2170-2185`, clone construction `Model.cpp:649-671`): per build
/// item a new object contributes +3 and each instance +1; per split
/// copy the clone contributes its object (+3), one allocation per
/// cloned instance plus the layer-height profile, the copy's own
/// instance (+1, its label), then its volumes (+14 each).
pub(super) fn identify_labels(
    doc: &ModelDocument<Build<PlainBuildTransform>>,
    loaded: &[&crate::ProjectObject],
    ground: bool,
) -> InstanceLabels {
    let mut counter = crate::project::domain::object_id::ObjectIdCounter::model_read();
    let mut seen = std::collections::HashSet::new();
    let mut ordinals: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
    let mut labels = InstanceLabels::new();
    for item in &doc.build.items {
        if seen.insert(item.object_id) {
            counter.add_object();
        }
        let ordinal = ordinals.entry(item.object_id).or_insert(0);
        let label = counter.add_instance();
        labels.insert((item.object_id, *ordinal), label);
        *ordinal += 1;
    }
    if ground {
        add_split_labels(&mut counter, loaded, &mut labels);
    }
    labels
}

fn add_split_labels(
    counter: &mut crate::project::domain::object_id::ObjectIdCounter,
    loaded: &[&crate::ProjectObject],
    labels: &mut InstanceLabels,
) {
    for loaded_object in loaded {
        let mut remaining = loaded_object.instances().len();
        while remaining > 1 {
            counter.add_object();
            for _ in 0..remaining {
                counter.add_instance();
            }
            counter.add_layer_height_profile();
            let label = counter.add_instance();
            labels.insert((loaded_object.id(), remaining - 1), label);
            for _ in loaded_object.volumes() {
                counter.add_volume();
            }
            remaining -= 1;
        }
    }
}
