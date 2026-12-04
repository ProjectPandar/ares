use std::collections::BTreeSet;

use super::MODEL;
use crate::{Project, ProjectVolume, project::model_settings::PartSettings};

pub(super) fn seeds(project: &Project, full_cli_slice: bool, seed_unsliced: bool) -> BTreeSet<u32> {
    if !full_cli_slice && !seed_unsliced {
        return BTreeSet::new();
    }
    let ([_], [object]) = (project.plates(), project.objects()) else {
        return BTreeSet::new();
    };
    let ([_], volumes) = (object.instances(), object.volumes()) else {
        return BTreeSet::new();
    };
    if volumes
        .iter()
        .any(|volume| volume.source_model_path() == MODEL)
    {
        return BTreeSet::new();
    }
    if let [volume] = volumes {
        return BTreeSet::from([volume.id()]);
    }
    if !full_cli_slice {
        return BTreeSet::new();
    }
    project
        .documents()
        .model_settings
        .objects
        .iter()
        .find(|settings| settings.id == object.id())
        .and_then(|settings| fresh_split_parts(volumes, &settings.parts))
        .unwrap_or_default()
}

fn fresh_split_parts(volumes: &[ProjectVolume], parts: &[PartSettings]) -> Option<BTreeSet<u32>> {
    if parts
        .iter()
        .any(|part| part.source_provenance.input_file.is_empty())
    {
        return None;
    }
    let mut sharing: BTreeSet<_> = parts
        .iter()
        .filter(|part| {
            part.retained_metadata
                .iter()
                .any(|entry| entry.key == "mesh_shared")
        })
        .map(|part| part.id)
        .collect();
    let mut seen = BTreeSet::new();
    let mut fresh = BTreeSet::new();
    for volume in volumes {
        let id = volume.id();
        if !seen.insert(id) {
            return None;
        }
        let key = volume.mesh_sharing_key();
        // bbs_3mf.cpp:5346–5374: only a fresh mesh seeds source offsets.
        let uses_sharing = sharing.remove(&id);
        if uses_sharing && fresh.contains(&key) {
            continue;
        }
        if uses_sharing || key != id {
            return None;
        }
        fresh.insert(id);
    }
    sharing.is_empty().then_some(fresh)
}
