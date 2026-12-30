use std::collections::BTreeMap;

use super::{
    MeshResources, SavedPlate, invalid, placed_stl_model, project_settings::unsliced_stl_settings,
    saved_presets::assign_geometric, write_package, write_project_settings_raw,
};
use crate::profiles::entry::load_settings::with_load_settings_source;
use crate::project_slice::{
    ProjectInput, ProjectSource, load_and_place_export_models, load_and_place_with_arrange_options,
};
use crate::{
    ConfigOverrides, ImportedStl, LoadSettingsRequest, LoadSettingsSliceRequest, Placement,
    SliceError,
};

/// Export a single imported STL with the same preset composition used by direct slicing.
pub fn export_imported_stl_3mf(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    placement: Placement,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_orientation(model, presets, placement, None)
}

/// Export an imported STL, optionally applying object Auto Orient before placement.
pub fn export_imported_stl_3mf_with_orientation(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    placement: Placement,
    orient: Option<crate::OrientationDiagnostic<'_>>,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_refresh(model, presets, placement, orient, false)
}

/// Export an imported STL with the CLI refresh flag applied at composition.
pub fn export_imported_stl_3mf_with_refresh(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    placement: Placement,
    orient: Option<crate::OrientationDiagnostic<'_>>,
    uptodate: bool,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_overrides(
        model,
        presets,
        (placement, orient, uptodate),
        &Default::default(),
    )
}

/// Export an imported STL with CLI settings applied on top of the loaded presets.
pub fn export_imported_stl_3mf_with_overrides(
    model: &ImportedStl,
    presets: LoadSettingsRequest<'_>,
    (placement, orient, uptodate): (Placement, Option<crate::OrientationDiagnostic<'_>>, bool),
    overrides: &ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_3mf_with_arrange_options(
        model,
        (presets, overrides),
        (placement, orient, uptodate),
        (false, None, false, None),
        false,
    )
}

/// Runs the loaded-preset stages for raw direct STL exports without arranging.
pub fn validate_stl_preset_stages(
    inputs: &[(&[u8], &str)],
    presets: LoadSettingsRequest<'_>,
) -> Result<(), SliceError> {
    let overrides = presets.overrides;
    let (settings, raw, _) = crate::project_slice::option_stl::default_settings_with_overrides(
        &crate::SliceOptions::default(),
        overrides,
    )?;
    // OrcaSlicer.cpp:1724 leaves m_models empty for no inputs; the preset stages
    // at :2418-2434, :2922-3003, :3925-3934 and :4246-4262 still run.
    let base = if inputs.is_empty() {
        crate::Project::from_stl_objects("", Vec::new())
    } else {
        let mut models = Vec::with_capacity(inputs.len());
        for (input, filename) in inputs {
            models.push(ImportedStl::read(input, filename)?);
        }
        crate::Project::from_cli_stl_models(models)
    }
    .with_settings_raw(settings, raw);
    let filenames = inputs
        .iter()
        .map(|(_, filename)| (*filename).to_owned())
        .collect::<Vec<_>>()
        .join(";");
    let request = LoadSettingsSliceRequest {
        filename: &filenames,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate: false,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement: Placement::None,
        orient: false,
        sliced_plate: &mut Default::default(),
    };
    crate::profiles::entry::load_settings::compose_project_for_model(&base, request, |project| {
        project
            .settings()
            .validate_loaded_config(&project.documents().project_settings_raw, true)
    })
}

/// Export CLI STL models with placement, Auto Orient and arrangement options.
pub fn export_imported_stl_models_3mf_with_arrange_options(
    models: &[ImportedStl],
    filename: &str,
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (placement, orient, uptodate): (Placement, bool, bool),
    arrange: (bool, Option<bool>, bool, Option<bool>),
) -> Result<Vec<u8>, SliceError> {
    if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
        return Err(invalid(
            "export requires a source filename without a directory",
        ));
    }
    let has_presets = !presets.settings.is_empty() || !presets.filaments.is_empty();
    let request = LoadSettingsSliceRequest {
        filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement,
        orient,
        sliced_plate: &mut Default::default(),
    };
    let merged = crate::Project::from_cli_stl_models(models.to_vec());
    with_load_settings_source(
        (ProjectInput::Model(&merged, 1), &[], None),
        request,
        None,
        false,
        |source| {
            let profile = source.profile.expect("loaded settings profile");
            let project = load_and_place_with_arrange_options(&source, profile, arrange)?;
            let project = if placement == Placement::Arrange {
                crate::plater::arrange_cli_stl_with_options(
                    project,
                    crate::project::assembly::AssemblyArrangeOptions {
                        allow_rotations: arrange.0,
                        align_to_y_axis: arrange.1,
                        avoid_extrusion_cali_region: arrange.2,
                        allow_multicolor_oneplate: arrange.3,
                    },
                )?
                .0
            } else {
                project
            };
            if has_presets {
                crate::project_slice::run_preset_stages(
                    &project,
                    profile,
                    source.overrides,
                    source.input.has_embedded_3mf(),
                )?;
            }
            project
                .settings()
                .validate_loaded_config(&project.documents().project_settings_raw, true)?;
            let model = placed_stl_model(&project, None, placement != Placement::Center)?;
            let raw = unsliced_stl_settings(&project, uptodate, source.overrides)?;
            let settings = write_project_settings_raw(&raw)?;
            let saved_plates: Vec<SavedPlate> = if placement == Placement::None {
                Vec::new()
            } else {
                let mut plate = SavedPlate::plain(Vec::new());
                assign_geometric(&project, std::slice::from_mut(&mut plate));
                vec![plate]
            };
            let loaded_metadata = BTreeMap::new();
            write_package(
                &model.objects,
                (settings, &[]),
                None,
                (
                    &loaded_metadata,
                    saved_plates,
                    None,
                    &[],
                    Vec::new(),
                    None,
                    None,
                    None,
                    Vec::new(),
                    model.cut_information,
                ),
                (
                    None,
                    false,
                    true,
                    crate::project::export::ProjectExportMode::Project,
                ),
            )
        },
    )
}

/// Export an STL with the CLI's placement, Auto Orient and arrangement options.
pub fn export_imported_stl_3mf_with_arrange_options(
    model: &ImportedStl,
    presets: (LoadSettingsRequest<'_>, &ConfigOverrides),
    modes: (Placement, Option<crate::OrientationDiagnostic<'_>>, bool),
    arrange: (bool, Option<bool>, bool, Option<bool>),
    min_save: bool,
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_models_3mf(
        std::slice::from_ref(model),
        presets,
        modes,
        arrange,
        (min_save, &[]),
    )
}

/// Merge several imported STL models into one project before placement,
/// matching the upstream merge loop (`OrcaSlicer.cpp:4039-4056`).
pub fn export_imported_stl_models_3mf(
    models: &[ImportedStl],
    presets: (LoadSettingsRequest<'_>, &ConfigOverrides),
    modes: (Placement, Option<crate::OrientationDiagnostic<'_>>, bool),
    arrange: (bool, Option<bool>, bool, Option<bool>),
    (min_save, model_metadata): (bool, &[(String, String)]),
) -> Result<Vec<u8>, SliceError> {
    export_imported_stl_models_3mf_with_custom_gcodes(
        models,
        presets,
        modes,
        arrange,
        (min_save, model_metadata, None),
    )
}

/// Merge imported STL models into an unsliced 3MF and embed loaded plate custom G-codes
/// (`OrcaSlicer.cpp:4102-4134`, `bbs_3mf.cpp:9079-9132`).
pub fn export_imported_stl_models_3mf_with_custom_gcodes(
    models: &[ImportedStl],
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (placement, orient, uptodate): (Placement, Option<crate::OrientationDiagnostic<'_>>, bool),
    arrange: (bool, Option<bool>, bool, Option<bool>),
    (min_save, model_metadata, custom_gcodes): (
        bool,
        &[(String, String)],
        Option<&crate::CustomGCodeInfo>,
    ),
) -> Result<Vec<u8>, SliceError> {
    let single = matches!(models, [model] if model.cli_clone_count() == 1);
    let filename = models.first().map_or("", |model| model.volume().name());
    if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
        return Err(invalid(
            "export requires a source filename without a directory",
        ));
    }
    let has_presets = !presets.settings.is_empty() || !presets.filaments.is_empty();
    let request = LoadSettingsSliceRequest {
        filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement,
        orient: orient.is_some(),
        sliced_plate: &mut Default::default(),
    };
    // Model.cpp:2793–2808 records the import centering offset separately from pose.
    let source_offset = single
        .then(|| {
            models[0]
                .cli_source_offset()
                .or_else(|| orient.map(|_| models[0].source_offset()))
        })
        .and_then(|offset| offset);
    let base = (!single).then(|| crate::Project::from_cli_stl_models(models.to_vec()));
    let input = if single {
        ProjectInput::ImportedStl(&models[0])
    } else {
        ProjectInput::Model(base.as_ref().unwrap(), 1)
    };
    with_load_settings_source((input, &[], None), request, None, false, |source| {
        let source = ProjectSource {
            orientation_diagnostic: orient,
            ..source
        };
        let profile = source.profile.expect("loaded settings profile");
        let mut project = if single {
            load_and_place_with_arrange_options(&source, profile, arrange)?
        } else {
            load_and_place_export_models(&source, profile, arrange)?
        };
        if models.iter().any(|model| model.cli_ensure_on_bed) {
            project.ensure_import_objects_on_bed();
        }
        if has_presets {
            crate::project_slice::run_preset_stages(
                &project,
                profile,
                source.overrides,
                source.input.has_embedded_3mf(),
            )?;
        }
        // OrcaSlicer.cpp:4277–4283 validates composed settings before exporting.
        project
            .settings()
            .validate_loaded_config(&project.documents().project_settings_raw, true)?;
        let model = placed_stl_model(&project, source_offset, placement != Placement::Center)?;
        let raw = unsliced_stl_settings(&project, uptodate, source.overrides)?;
        let settings = write_project_settings_raw(&raw)?;
        let saved_plates: Vec<SavedPlate> = if placement == Placement::None {
            Vec::new()
        } else {
            let mut plates = (0..project.plates().len().max(1))
                .map(|_| SavedPlate::plain(Vec::new()))
                .collect::<Vec<_>>();
            assign_geometric(&project, &mut plates);
            plates
        };
        let loaded_metadata: BTreeMap<String, String> = model_metadata.iter().cloned().collect();
        let custom_member = custom_gcodes.and_then(|info| {
            let plates = BTreeMap::from([(0, info.clone())]);
            let gcode = &project.settings().printer.gcode;
            super::sliced::custom_gcodes::write_for_archive(
                &plates,
                (&gcode.machine_pause_gcode.0, &gcode.template_custom_gcode.0),
                Some(&settings),
            )
            .map(|bytes| ("Metadata/custom_gcode_per_layer.xml".to_owned(), bytes))
        });
        write_package(
            &model.objects,
            (settings, model_metadata),
            None,
            (
                &loaded_metadata,
                saved_plates,
                None,
                &[],
                Vec::new(),
                MeshResources::for_clones(&model.objects),
                None,
                custom_member,
                Vec::new(),
                model.cut_information,
            ),
            (
                None,
                min_save,
                true,
                crate::project::export::ProjectExportMode::Project,
            ),
        )
    })
}
