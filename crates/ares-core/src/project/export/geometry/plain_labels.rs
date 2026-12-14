use super::load::PlainEmbedded;
use super::{Build, ModelDocument, Object, build_transform::PlainBuildTransform};

/// Per-object sharing keys and plate `identify_id`s, aligned with the
/// objects returned by `load` in their final (arranged) order.
pub(crate) struct PlainSharing {
    pub keys: Vec<u32>,
    pub identifies: Vec<u32>,
}

pub(crate) struct PlainLoad {
    pub objects: Vec<Object>,
    pub embedded: Option<PlainEmbedded>,
    pub sharing: Option<PlainSharing>,
}

pub(super) type InstanceLabels = std::collections::BTreeMap<(u32, usize), u32>;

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
