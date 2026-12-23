use crate::project::ProjectVolumeType;

use super::super::invalid;
use super::{Face, Mesh, SliceError, StlUnit, Vertex, leaf_name, unsupported};
use crate::project::{ArchiveLimits, ProjectArchive};

const MODEL_SETTINGS: &str = "Metadata/model_settings.config";

pub(crate) fn is_saved_project(input: &[u8], filename: &str) -> bool {
    if !filename
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("3mf"))
    {
        return false;
    }
    let Ok(archive) = ProjectArchive::open(input, ArchiveLimits::PROJECT) else {
        return false;
    };
    archive
        .paths()
        .any(|path| path.as_str().eq_ignore_ascii_case(MODEL_SETTINGS))
}

pub(super) fn saved_project(
    input: &[u8],
    unit: Option<StlUnit>,
    repair: bool,
    presets: Option<&crate::LoadSettingsRequest<'_>>,
    validate_post_process: bool,
) -> Result<Vec<Mesh>, SliceError> {
    if unit.is_some() {
        return Err(unsupported(
            "saved STL export does not support unit conversion",
        ));
    }
    let mut project = if let Some(presets) = presets {
        // OrcaSlicer.cpp:4414–4443,4602–4690 translates instances to the new bed
        // before either the 3MF or the STL writer visits the model.
        let mut archive =
            ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
        let loaded = crate::project::LoadedProfileProject::open_for_export(&mut archive)?;
        if validate_post_process {
            loaded.validate_post_process()?;
        }
        crate::profiles::project_for_3mf_export(
            (input, presets, &crate::ConfigOverrides::default()),
            Box::new(loaded),
            None,
            None,
            validate_post_process,
        )?
        .0
    } else {
        crate::load_project(input)?
    };
    if project.objects().is_empty() {
        return Err(unsupported("saved STL export requires at least one object"));
    }
    if project.unsupported_cut_information {
        return Err(unsupported(
            "saved STL export does not support cut information",
        ));
    }
    // OrcaSlicer.cpp:5246–5259 repairs each volume before Model.cpp:1675–1702
    // merges parts and instances, so shell selection stays local to each volume.
    if repair {
        project.repair_volumes()?;
    }
    let mut meshes = Vec::with_capacity(project.objects().len());
    for object in project.objects() {
        let name = object.name().to_owned();
        if !leaf_name(&name) {
            return Err(unsupported("saved STL export requires a named object"));
        }
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut faces: Vec<Face> = Vec::new();
        for instance in object.instances() {
            for volume in object.volumes() {
                append_volume(&mut vertices, &mut faces, instance, volume)?;
            }
        }
        if vertices.is_empty() || faces.is_empty() {
            return Err(invalid("empty saved STL export mesh"));
        }
        meshes.push(Mesh {
            name,
            vertices,
            faces,
            center: [0.0; 3],
            offset: [0.0; 3],
            unit_converted: false,
            plain_instances: Vec::new(),
            input_file: String::new(),
            from_saved_project: true,
            bbl_family: false,
            settings_parse_error: None,
        });
    }
    Ok(meshes)
}

fn append_volume(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    instance: &crate::project::ProjectInstance,
    volume: &crate::project::ProjectVolume,
) -> Result<(), SliceError> {
    if volume.volume_type() != ProjectVolumeType::ModelPart || volume.precise_seam().is_some() {
        return Ok(());
    }
    if volume.cut_connector.is_some() {
        return Err(unsupported(
            "saved STL export does not support cut information",
        ));
    }
    let mesh_data = volume.mesh();
    let part_vertices: Vec<Vertex> = mesh_data
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let part_faces: Vec<Face> = mesh_data
        .triangles()
        .iter()
        .map(|triangle| triangle.map(|index| index as usize))
        .collect();
    if part_vertices.is_empty() || part_faces.is_empty() {
        return Err(invalid("empty saved STL export mesh"));
    }
    let part = Mesh {
        name: String::new(),
        vertices: part_vertices,
        faces: part_faces,
        center: [0.0; 3],
        offset: [0.0; 3],
        unit_converted: false,
        plain_instances: Vec::new(),
        input_file: String::new(),
        from_saved_project: true,
        bbl_family: false,
        settings_parse_error: None,
    };
    let base = vertices.len();
    vertices.extend(part.oriented_vertices(
        instance.transform().to_column_major(),
        volume.transform().to_column_major(),
    ));
    faces.extend(part.faces.iter().map(|face| face.map(|index| index + base)));
    Ok(())
}
