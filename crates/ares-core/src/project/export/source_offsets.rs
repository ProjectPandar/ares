use std::collections::BTreeSet;

use super::MODEL;
use crate::Project;

pub(super) fn seeds(
    project: &Project,
    full_cli_slice: bool,
    seed_unsliced: bool,
) -> BTreeSet<(u32, u32)> {
    if !full_cli_slice && !seed_unsliced {
        return BTreeSet::new();
    }
    let objects = project.objects();
    let mut order: Vec<usize> = (0..objects.len()).collect();
    // Mirror `shared_mesh::materialize_meshes` (`bbs_3mf.cpp:2177,5346-5374`):
    // split copies run first, then objects in `(source_model_path, id)` order.
    let sort_key = |index: usize| {
        let object = &objects[index];
        (!object.is_split_copy()).then(|| (object.source_model_path(), object.id()))
    };
    order.sort_by(|&a, &b| sort_key(a).cmp(&sort_key(b)));

    let mut seen_keys = BTreeSet::new();
    let mut seeded = BTreeSet::new();
    for index in order {
        let object = &objects[index];
        if object.instances().is_empty() {
            continue;
        }
        for volume in object.volumes() {
            if full_cli_slice && volume.source_model_path() == MODEL {
                continue;
            }
            // bbs_3mf.cpp:5346-5374: the first loaded volume for each mesh
            // sharing key runs `add_volume` and seeds `source.mesh_offset`;
            // subsequent volumes reuse that mesh via `add_volume_with_shared_mesh`.
            if seen_keys.insert(volume.mesh_sharing_key()) {
                seeded.insert((object.id(), volume.id()));
            }
        }
    }
    seeded
}
