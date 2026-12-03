use super::MODEL;
use crate::Project;

pub(super) fn saved_source_offsets_from_mesh(project: &Project, full_cli_slice: bool) -> bool {
    let ([_], [object]) = (project.plates(), project.objects()) else {
        return false;
    };
    let ([_], volumes) = (object.instances(), object.volumes()) else {
        return false;
    };
    // bbs_3mf.cpp:5346,5357: seed only the split volumes that take the fresh-mesh path.
    if volumes
        .iter()
        .any(|volume| volume.source_model_path() == MODEL)
    {
        return false;
    }
    if matches!(volumes, [_]) {
        return true;
    }
    let [first, second] = volumes else {
        return false;
    };
    full_cli_slice
        && first.id() != second.id()
        && project
            .documents()
            .model_settings
            .objects
            .iter()
            .find(|settings| settings.id == object.id())
            .is_some_and(|settings| {
                settings.parts.iter().all(|part| {
                    !part.source_provenance.input_file.is_empty()
                        && part
                            .retained_metadata
                            .iter()
                            .all(|entry| entry.key != "mesh_shared")
                })
            })
}
