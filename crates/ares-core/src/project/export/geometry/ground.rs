use super::{Object, SavedModel};
use crate::SliceError;

pub(crate) fn placed_plain_model(project: &crate::Project) -> Result<SavedModel, SliceError> {
    let mut model = placed_stl_model(project, None, true)?;
    model.metadata = project.documents().model_metadata.clone();
    for (index, (object, placed)) in model.objects.iter_mut().zip(project.objects()).enumerate() {
        let part = &mut object.parts[0];
        let volume = &placed.volumes()[0];
        // bbs_3mf.cpp:2362-2374,8382 keeps load-order source_object_id across arrangement.
        part.source_object = if volume.source_provenance.object_index >= 0 {
            volume.source_provenance.object_index
        } else {
            index as i32
        };
        part.mesh.source_offset = volume.local_mesh_center_shift();
        part.mesh.paint_supports = volume.mesh().supported_facets.clone();
        part.mesh.paint_seam = volume.mesh().seam_facets.clone();
        part.mesh.paint_fuzzy_skin = volume.mesh().fuzzy_skin_facets.clone();
    }
    Ok(model)
}

pub(crate) fn placed_stl_model(
    project: &crate::Project,
    source_offset: Option<[f32; 3]>,
    keep_instance_pose: bool,
) -> Result<SavedModel, SliceError> {
    Ok(SavedModel {
        objects: project
            .objects()
            .iter()
            .map(|object| Object::from_placed_stl_object(object, source_offset, keep_instance_pose))
            .collect::<Result<_, _>>()?,
        metadata: std::collections::BTreeMap::new(),
        thumbnails: Vec::new(),
        cut_information: crate::project::cut_information::write(project.objects())?,
        cli_loaded_object_id: project.cli_loaded_object_id,
        cli_repair_id_offset: project.cli_repair_id_offset,
        saved_plate_count: if project.documents().bbl_family_3mf {
            project.documents().model_settings.plates.len() as u32
        } else {
            0
        },
    })
}
