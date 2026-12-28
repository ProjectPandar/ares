use std::collections::BTreeMap;

use super::{graph, is_published_3mf_metadata};

pub(crate) fn add_split_plate_instances(
    plates: &mut [crate::project::domain::PlateMetadata],
    split: &[(u32, u32, u32)],
) {
    for plate in plates {
        let instances = plate.instances().to_vec();
        for [object_id, _, _] in instances {
            let added: Vec<_> = split
                .iter()
                .filter(|(source, _, _)| *source == object_id)
                .map(|&(_, new_id, label)| [new_id, 0, label])
                .collect();
            for instance in added {
                plate.add_instance(instance);
            }
        }
    }
}

pub(in crate::project::load) fn split_loaded_copies(
    graph: &graph::ModelGraph,
    models: &mut [crate::project::domain::ProjectModel],
    objects: &mut Vec<crate::project::domain::ProjectObject>,
    filename: &str,
    root_is_bbl_family: bool,
) -> Vec<(u32, u32, u32)> {
    if filename.is_empty() {
        return Vec::new();
    }
    let root_metadata = &graph.root().document.metadata;
    if root_is_bbl_family || is_published_3mf_metadata(root_metadata) {
        return Vec::new();
    }
    let xml_names: BTreeMap<u32, String> = graph
        .root()
        .document
        .resources
        .objects
        .iter()
        .map(|object| (object.id, object.name.clone()))
        .collect();
    let stem = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(filename)
        .strip_suffix(".3mf")
        .unwrap_or(filename);
    crate::project::domain::split_third_party_copies(models, objects, stem, &xml_names)
}
