use crate::{
    CliModel, LoadSettingsSliceRequest, Project, ProjectObject, ProjectVolumeType, SliceError,
    profiles::entry::load_settings::with_load_settings_source,
    project_slice::{ProjectInput, ProjectSource, profile_entry},
};

/// One arranged direct-STL object: its name and all instances' final
/// geometry in plate coordinates, with each model-part volume matrix
/// applied before its instance matrix.
pub struct ArrangedInstancePlacement {
    pub source_index: usize,
    pub name: String,
    pub vertices: Vec<[f32; 3]>,
    pub faces: Vec<[usize; 3]>,
}

type PlacedGeometry = (Vec<[f32; 3]>, Vec<[usize; 3]>);

/// Arranged instance matrices for direct STL models, in arranged plate order,
/// paired with each object's model-part volume matrix (`OrcaSlicer.cpp:5964,5978-5981`).
pub fn arranged_instance_placements(
    models: Vec<CliModel>,
    request: LoadSettingsSliceRequest<'_>,
    arrange_options: (bool, Option<bool>),
    orientation_diagnostic: Option<crate::OrientationDiagnostic<'_>>,
    transforms: &[crate::CliSavedProjectTransform],
) -> Result<Vec<ArrangedInstancePlacement>, SliceError> {
    let saved_first = matches!(models.first(), Some(CliModel::Saved(_)));
    let mut model = Project::from_cli_models(models);
    crate::apply_cli_transforms(&mut model, transforms)?;
    let has_presets = !request.settings.is_empty() || !request.filaments.is_empty();
    let (input, embedded_raw) = if saved_first {
        (
            ProjectInput::SavedModel(&model),
            Some(&model.documents().project_settings_raw),
        )
    } else {
        (ProjectInput::Model(&model), None)
    };
    with_load_settings_source((input, &[], embedded_raw), request, None, true, |source| {
        let mut source = ProjectSource {
            orientation_diagnostic,
            ..source
        };
        let profile = source.profile.expect("loaded settings supply a profile");
        let loaded = profile_entry::load_profile_slice(
            &mut source,
            profile,
            None,
            (arrange_options.0, arrange_options.1, false),
            None,
            None,
        )?;
        if has_presets {
            crate::project_slice::run_preset_stages(
                &loaded.project,
                profile,
                source.overrides,
                source.input.has_embedded_3mf(),
            )?;
        }
        // CLI::export_models (`OrcaSlicer.cpp:8332-8370`) writes every model object.
        let mut placements = Vec::new();
        for object in loaded.project.objects() {
            if object.instances().is_empty() {
                continue;
            }
            let (vertices, faces) = placed_object_geometry(object)?;
            placements.push(ArrangedInstancePlacement {
                source_index: object.id() as usize - 1,
                name: object.name().to_owned(),
                vertices,
                faces,
            });
        }
        Ok(placements)
    })
}

fn placed_object_geometry(object: &ProjectObject) -> Result<PlacedGeometry, SliceError> {
    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    for instance in object.instances() {
        let instance_matrix = instance.transform();
        for volume in object
            .volumes()
            .iter()
            .filter(|v| v.volume_type() == ProjectVolumeType::ModelPart)
        {
            let (vm, base) = (volume.transform(), vertices.len());
            vertices.extend(volume.mesh().vertices().iter().map(|point| {
                let p = vm.transform_point(*point);
                let q = instance_matrix.transform_point(crate::Point3d::new(
                    f64::from(p.x as f32),
                    f64::from(p.y as f32),
                    f64::from(p.z as f32),
                ));
                [q.x as f32, q.y as f32, q.z as f32]
            }));
            faces.extend(
                volume
                    .mesh()
                    .triangles()
                    .iter()
                    .map(|tri| tri.map(|i| base + i as usize)),
            );
        }
    }
    if vertices.is_empty() || faces.is_empty() {
        return Err(SliceError::UnsupportedProjectFeature(
            "arranged STL export placement".to_owned(),
        ));
    }
    Ok((vertices, faces))
}
