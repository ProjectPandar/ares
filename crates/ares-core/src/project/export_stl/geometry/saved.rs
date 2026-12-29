use crate::project::ProjectVolumeType;

use super::super::{SavedStlExportOptions, invalid};
use super::{Face, Mesh, SliceError, Vertex};
use crate::project::{ArchiveLimits, ProjectArchive};

const EMPTY_MESSAGE: &str = "The supplied file couldn't be read because it's empty.";

pub(crate) fn is_saved_project(input: &[u8], filename: &str) -> bool {
    if !filename
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("3mf"))
    {
        return false;
    }
    crate::project::is_bbl_family_3mf_input(input)
        || ProjectArchive::open(input, ArchiveLimits::PROJECT).is_ok_and(|archive| {
            archive.paths().any(|path| {
                path.as_str()
                    .eq_ignore_ascii_case("Metadata/model_settings.config")
            })
        })
}

pub(crate) fn is_empty_saved_project(input: &[u8], filename: &str) -> bool {
    is_saved_project(input, filename)
        && crate::load_project(input).is_ok_and(|project| project.objects().is_empty())
}

pub(super) fn saved_project(
    input: &[u8],
    filename: &str,
    repair: bool,
    presets: Option<&crate::LoadSettingsRequest<'_>>,
) -> Result<Vec<Mesh>, SliceError> {
    let transforms = [crate::CliSavedProjectTransform::Repair];
    saved_export(
        input,
        presets,
        filename,
        SavedStlExportOptions::default(),
        if repair { &transforms } else { &[] },
    )
}

pub(crate) fn saved_export(
    input: &[u8],
    presets: Option<&crate::LoadSettingsRequest<'_>>,
    input_path: &str,
    options: SavedStlExportOptions<'_>,
    transforms: &[crate::CliSavedProjectTransform],
) -> Result<Vec<Mesh>, SliceError> {
    let project = load_project(input, presets, input_path, options.enable_timelapse)?;
    saved_export_from_project(project, input_path, options, transforms)
}

pub(crate) fn saved_export_from_project(
    mut project: crate::Project,
    input_path: &str,
    options: SavedStlExportOptions<'_>,
    transforms: &[crate::CliSavedProjectTransform],
) -> Result<Vec<Mesh>, SliceError> {
    project = project.recenter_cli_once(None, options.enable_timelapse)?;
    if project.objects().is_empty() {
        return Err(invalid(EMPTY_MESSAGE));
    }
    // OrcaSlicer.cpp:1967-1979 grounds the objects of a third-party file at load.
    if !project.documents().bbl_family_3mf {
        project.ensure_import_objects_on_bed();
    }
    // OrcaSlicer.cpp:4276–4284 validates before export transforms.
    project
        .settings()
        .validate_loaded_config(&project.documents().project_settings_raw, true)?;
    if !transforms.is_empty() {
        project.apply_cli_saved_transforms_checked(options.plate, transforms)?;
    }
    if !transforms
        .iter()
        .any(|transform| matches!(transform, crate::CliSavedProjectTransform::Repetitions(_)))
    {
        project.admit_cli_repetitions(options.repetitions as i32, options.plate)?;
    }
    if options.orient.is_some() {
        crate::plater::apply_cli_orientation(&mut project, None, options.orient)?;
    }
    let duplicate_count = options.repetitions.saturating_sub(1);
    if options.arrange || duplicate_count > 0 {
        let overrides = crate::ConfigOverrides::default();
        let preparation = crate::options::flush_matrix::PreparationContext::capture(
            &project.documents().project_settings_raw,
            &overrides,
            project.documents().bbl_family_3mf,
        )?;
        if let Some(plate) = options.plate.filter(|&plate| plate > 0) {
            (project, _) = crate::plater::arrange_cli_project_plate(
                project,
                plate,
                (
                    options.allow_rotations,
                    options.allow_multicolor_oneplate,
                    options.align_to_y_axis,
                ),
                (duplicate_count, options.skip_objects),
                (Some((&preparation, &overrides)), options.arrange_forced),
            )?;
        } else if options.arrange {
            project = crate::plater::arrange_cli_saved_project(
                project,
                (
                    options.allow_rotations,
                    options.allow_multicolor_oneplate,
                    options.align_to_y_axis,
                ),
                Some((&preparation, &overrides)),
            )?;
        }
    }
    if options.ensure_on_bed {
        project.ensure_import_objects_on_bed();
    }
    saved_meshes(&project, input_path)
}

fn load_project(
    input: &[u8],
    presets: Option<&crate::LoadSettingsRequest<'_>>,
    filename: &str,
    enable_timelapse: bool,
) -> Result<crate::Project, SliceError> {
    if let Some(presets) = presets {
        // Preset replacement translates instances to the new bed before export.
        let mut archive =
            ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
        let loaded = crate::project::LoadedProfileProject::open_for_export(&mut archive, filename)?;
        if loaded.project().objects().is_empty() {
            return Err(invalid(EMPTY_MESSAGE));
        }
        crate::profiles::project_for_3mf_export(
            (input, presets, presets.overrides),
            Box::new(loaded),
            None,
            (None, false, enable_timelapse),
        )
        .map(|(project, _)| project)
    } else {
        crate::project::load_project_with_preparation(
            input,
            &crate::ConfigOverrides::default(),
            filename,
        )
        .map(|(project, _)| project)
    }
}

pub(crate) fn saved_meshes(
    project: &crate::Project,
    input_path: &str,
) -> Result<Vec<Mesh>, SliceError> {
    let mut meshes = Vec::with_capacity(project.objects().len());
    for object in project.objects() {
        let name = object.name().to_owned();
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut faces: Vec<Face> = Vec::new();
        for instance in object.instances() {
            for volume in object.volumes() {
                append_volume(&mut vertices, &mut faces, instance, volume)?;
            }
        }
        meshes.push(Mesh {
            name,
            vertices,
            faces,
            center: [0.0; 3],
            offset: [0.0; 3],
            plain_instances: Vec::new(),
            format: None,
            input_file: input_path.to_owned(),
            from_saved_project: true,
            bbl_family: false,
            settings_parse_error: None,
        });
    }
    Ok(meshes)
}

pub(crate) fn saved_arranged_meshes(
    project: &crate::Project,
    input_path: &str,
) -> Result<Vec<Mesh>, SliceError> {
    let mut meshes = Vec::with_capacity(project.objects().len());
    for object in project.objects() {
        let name = object.name().to_owned();
        let volume = object.volumes().iter().find(|volume| {
            volume.volume_type() == ProjectVolumeType::ModelPart && volume.precise_seam().is_none()
        });
        let vertices: Vec<Vertex> = volume
            .map(|volume| {
                volume
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                    .collect()
            })
            .unwrap_or_default();
        let faces: Vec<Face> = volume
            .map(|volume| {
                volume
                    .mesh()
                    .triangles()
                    .iter()
                    .map(|triangle| triangle.map(|index| index as usize))
                    .collect()
            })
            .unwrap_or_default();
        meshes.push(Mesh {
            name,
            vertices,
            faces,
            center: [0.0; 3],
            offset: [0.0; 3],
            plain_instances: Vec::new(),
            format: Some(crate::project::export_stl::geometry::FormatMesh {
                volume: volume.map_or(crate::Transform3d::IDENTITY, |volume| volume.transform()),
                instances: Vec::new(),
            }),
            input_file: input_path.to_owned(),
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
    let part = Mesh {
        name: String::new(),
        vertices: part_vertices,
        faces: part_faces,
        center: [0.0; 3],
        offset: [0.0; 3],
        plain_instances: Vec::new(),
        format: None,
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
