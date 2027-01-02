use crate::{ConfigOverrides, Project, SliceError, SliceOptions};

/// CLI inspect and paint-summary load options (`OrcaSlicer.cpp:4830-5619`).
#[derive(Default)]
pub struct CliInspectOptions<'a> {
    pub loaded_sources: Option<&'a crate::LoadedPresetSources>,
    pub transforms: &'a [crate::CliSavedProjectTransform],
    pub arrange: Option<crate::CliArrangeMode>,
    pub allow_rotations: bool,
    pub align_to_y_axis: Option<bool>,
    /// Orients every object and reports its tested orientations.
    pub orient: Option<crate::OrientationDiagnostic<'a>>,
    pub ensure_on_bed: bool,
    pub enable_timelapse: bool,
    pub saved_refreshed: bool,
    pub preloaded: Option<Project>,
    pub clone_objects: &'a [i32],
    pub load_filament_ids: &'a [i32],
    pub repetitions: i32,
    pub plate: Option<u32>,
}

/// Loads one or more direct inputs for CLI inspection without slicing them:
/// merges them into one model (`OrcaSlicer.cpp:4040–4055`), composes the
/// settings through the loaded presets when supplied
/// (`OrcaSlicer.cpp:2277–2480`), and arranges the merged model through the
/// existing arrange path so the bed comes from the composed config.
pub fn load_cli_inspect_project(
    inputs: &[(&[u8], &str)],
    loaded_sources: Option<&crate::LoadedPresetSources>,
    preset_settings: &[crate::LoadSettingsFile<'_>],
    preset_filaments: &[crate::LoadSettingsFile<'_>],
) -> Result<Project, SliceError> {
    load_cli_inspect_project_with_overrides(
        inputs,
        loaded_sources,
        preset_settings,
        preset_filaments,
        &ConfigOverrides::default(),
    )
}

pub fn load_cli_inspect_project_with_overrides(
    inputs: &[(&[u8], &str)],
    loaded_sources: Option<&crate::LoadedPresetSources>,
    preset_settings: &[crate::LoadSettingsFile<'_>],
    preset_filaments: &[crate::LoadSettingsFile<'_>],
    overrides: &ConfigOverrides,
) -> Result<Project, SliceError> {
    let options = CliInspectOptions {
        loaded_sources,
        ..CliInspectOptions::default()
    };
    load_cli_inspect_project_with_options(
        inputs,
        preset_settings,
        preset_filaments,
        overrides,
        options,
    )
}

/// Shared multi-format CLI inspection loader (`OrcaSlicer.cpp:3950-4080,
/// 4830-5619,6346,6370`). Geometry is merged first, transformed in argv
/// order, composed with loaded presets when supplied, then placed.
pub fn load_cli_inspect_project_with_options(
    inputs: &[(&[u8], &str)],
    preset_settings: &[crate::LoadSettingsFile<'_>],
    preset_filaments: &[crate::LoadSettingsFile<'_>],
    overrides: &ConfigOverrides,
    mut options: CliInspectOptions<'_>,
) -> Result<Project, SliceError> {
    let mut preloaded = options.preloaded.take();
    if inputs.is_empty() {
        return Err(SliceError::EmptyInput);
    }
    let mut models = Vec::with_capacity(inputs.len());
    for (index, (input, filename)) in inputs.iter().enumerate() {
        let extension = std::path::Path::new(filename)
            .extension()
            .and_then(|ext| ext.to_str());
        let model = match extension {
            Some(ext) if ext.eq_ignore_ascii_case("3mf") => {
                if index == 0
                    && let Some(project) = preloaded.take()
                {
                    crate::CliModel::first_open_project(project, filename)
                } else {
                    crate::CliModel::plain_3mf_selected(input, filename, index == 0, None)?
                }
            }
            Some(ext) if ext.eq_ignore_ascii_case("obj") => crate::CliModel::obj(input, filename)?,
            Some(ext) if ext.eq_ignore_ascii_case("amf") => {
                crate::CliModel::amf(input, filename)?.0
            }
            Some(ext) if ext.eq_ignore_ascii_case("drc") => crate::CliModel::drc(input, filename)?,
            _ => {
                let mut stl = crate::ImportedStl::read(input, filename)?;
                if let Some(&slot) = options.load_filament_ids.get(index).filter(|&&id| id > 0) {
                    stl = stl.with_cli_filament_slot(Some(slot));
                }
                if let Some(&count) = options.clone_objects.get(index).filter(|&&count| count > 1) {
                    stl = stl.with_cli_clone_count(count as u16);
                }
                stl.into()
            }
        };
        models.push(model);
    }
    let filenames: Vec<&str> = inputs.iter().map(|(_, filename)| *filename).collect();
    build_inspect_project(
        models,
        &filenames,
        (preset_settings, preset_filaments),
        overrides,
        options,
    )
}

/// Inspect loader from models the caller already parsed, avoiding a second
/// STL parse when inputs must all be read before presets load.
pub fn load_cli_inspect_project_from_models(
    models: Vec<crate::CliModel>,
    filenames: &[&str],
    (preset_settings, preset_filaments): (
        &[crate::LoadSettingsFile<'_>],
        &[crate::LoadSettingsFile<'_>],
    ),
    overrides: &ConfigOverrides,
    options: CliInspectOptions<'_>,
) -> Result<Project, SliceError> {
    if models.is_empty() {
        return Err(SliceError::EmptyInput);
    }
    let models = models
        .into_iter()
        .enumerate()
        .map(|(index, model)| match model {
            crate::CliModel::Stl(stl_model) => {
                let mut stl = *stl_model;
                if let Some(&slot) = options.load_filament_ids.get(index).filter(|&&id| id > 0) {
                    stl = stl.with_cli_filament_slot(Some(slot));
                }
                if let Some(&count) = options.clone_objects.get(index).filter(|&&count| count > 1) {
                    stl = stl.with_cli_clone_count(count as u16);
                }
                crate::CliModel::Stl(Box::new(stl))
            }
            model => model,
        })
        .collect();
    build_inspect_project(
        models,
        filenames,
        (preset_settings, preset_filaments),
        overrides,
        options,
    )
}

fn build_inspect_project(
    models: Vec<crate::CliModel>,
    filenames: &[&str],
    (preset_settings, preset_filaments): (
        &[crate::LoadSettingsFile<'_>],
        &[crate::LoadSettingsFile<'_>],
    ),
    overrides: &ConfigOverrides,
    options: CliInspectOptions<'_>,
) -> Result<Project, SliceError> {
    let loaded_sources = options.loaded_sources;
    let merged = Project::from_cli_models(models);
    let saved_first = merged.merged_saved_first || merged.documents().bbl_family_3mf;
    let keep_loaded = saved_first || options.saved_refreshed;
    let saved_bed = saved_first
        .then(|| merged.capture_cli_refresh_bed(&merged.documents().project_settings_raw))
        .flatten();
    // The caller has merged the loaded presets into a saved first project.
    let mut project = if keep_loaded {
        merged
    } else {
        let (settings, raw, _) = super::option_stl::default_settings_with_overrides(
            &SliceOptions::default(),
            overrides,
        )?;
        let unarranged = merged.with_settings_raw(settings, raw);
        let filename = filenames.join(";");
        let preset_request = crate::LoadSettingsSliceRequest {
            filename: &filename,
            catalog_json: None,
            loaded_sources,
            uptodate: false,
            settings: preset_settings,
            filaments: preset_filaments,
            plate: None,
            overrides,
            placement: crate::profiles::Placement::None,
            orient: false,
            sliced_plate: &mut Default::default(),
        };
        crate::profiles::entry::load_settings::compose_project_for_model(
            &unarranged,
            preset_request,
            Ok,
        )?
    };
    project.cli_enable_timelapse = options.enable_timelapse;
    if project.cli_saved_bed.is_none() {
        project.cli_saved_bed = saved_bed;
    }
    // OrcaSlicer.cpp:1924-1979 grounds every object of a non-BBL input while loading.
    if !project.documents().bbl_family_3mf {
        project.ensure_import_objects_on_bed();
    }
    if !options.saved_refreshed {
        project = project.recenter_cli_once(None, options.enable_timelapse)?;
    }
    crate::ProjectSettings::validate_loaded_config(
        project.settings(),
        &project.documents().project_settings_raw,
        true,
    )?;
    let plate = options.plate.filter(|_| project.documents().bbl_family_3mf);
    if !options.transforms.is_empty() {
        project.apply_cli_saved_transforms_checked(plate, options.transforms)?;
    }
    if !options
        .transforms
        .iter()
        .any(|transform| matches!(transform, crate::CliSavedProjectTransform::Repetitions(_)))
    {
        project.admit_cli_repetitions(options.repetitions, plate)?;
    }
    if options.orient.is_some() {
        crate::plater::apply_cli_orientation(&mut project, None, options.orient)?;
    }
    let preparation = crate::options::flush_matrix::PreparationContext::capture(
        &project.documents().project_settings_raw,
        overrides,
        project.documents().bbl_family_3mf,
    )?;
    let bbl_family = project.documents().bbl_family_3mf;
    let disable = matches!(options.arrange, Some(crate::CliArrangeMode::Disable));
    let auto =
        options.arrange.is_none() || matches!(options.arrange, Some(crate::CliArrangeMode::Auto));
    if !disable && (!(saved_first && bbl_family && filenames.len() == 1) || !auto) {
        if saved_first {
            project = crate::plater::arrange_cli_saved_project(
                project,
                (options.allow_rotations, None, options.align_to_y_axis),
                Some((&preparation, overrides)),
            )?;
        } else {
            let (arranged, _) = crate::plater::arrange_cli_stl(
                project,
                options.allow_rotations,
                options.align_to_y_axis,
            )?;
            project = arranged;
        }
    }
    if options.ensure_on_bed {
        project.ensure_import_objects_on_bed();
    }
    Ok(project)
}
