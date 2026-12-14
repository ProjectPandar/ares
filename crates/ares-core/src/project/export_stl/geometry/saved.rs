use crate::project::ProjectVolumeType;

use super::{
    ArchiveLimits, Face, Mesh, ProjectArchive, SliceError, StlUnit, Transform3d, Vertex, invalid,
    leaf_name, unsupported,
};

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

pub(super) fn saved_project(input: &[u8], unit: Option<StlUnit>) -> Result<Vec<Mesh>, SliceError> {
    if unit.is_some() {
        return Err(unsupported(
            "saved STL export does not support unit conversion",
        ));
    }
    let project = crate::load_project(input)?;
    if project.plates().len() > 1 {
        return Err(unsupported("saved STL export requires at most one plate"));
    }
    if project.objects().is_empty() {
        return Err(unsupported("saved STL export requires at least one object"));
    }
    if project.unsupported_cut_information {
        return Err(unsupported(
            "saved STL export does not support cut information",
        ));
    }
    let mut meshes = Vec::with_capacity(project.objects().len());
    for object in project.objects() {
        if object.volumes().is_empty() {
            return Err(unsupported(
                "saved STL export requires at least one volume per object",
            ));
        }
        let [instance] = object.instances() else {
            return Err(unsupported(
                "saved STL export requires one instance per object",
            ));
        };
        if instance.transform().without_translation() != Transform3d::IDENTITY {
            return Err(unsupported(
                "saved STL export requires translation-only transforms",
            ));
        }
        let name = object.name().to_owned();
        if !leaf_name(&name) {
            return Err(unsupported("saved STL export requires a named object"));
        }
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut faces: Vec<Face> = Vec::new();
        for volume in object.volumes() {
            if volume.volume_type() != ProjectVolumeType::ModelPart
                || volume.precise_seam().is_some()
            {
                return Err(unsupported("saved STL export requires a model part volume"));
            }
            if volume.transform().without_translation() != Transform3d::IDENTITY {
                return Err(unsupported(
                    "saved STL export requires translation-only transforms",
                ));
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
                from_plain_3mf: false,
                from_saved_project: true,
            };
            let base = vertices.len();
            vertices.extend(part.oriented_vertices(
                instance.transform().to_column_major(),
                volume.transform().to_column_major(),
            ));
            faces.extend(part.faces.iter().map(|face| face.map(|index| index + base)));
        }
        meshes.push(Mesh {
            name,
            vertices,
            faces,
            center: [0.0; 3],
            offset: [0.0; 3],
            unit_converted: false,
            from_plain_3mf: false,
            from_saved_project: true,
        });
    }
    Ok(meshes)
}
