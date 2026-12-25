use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::{CliModel, CliPresetProject, ImportedStl, Project, SliceError};

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    failure::{mixed_filament_load_failure, preset_stage_failure},
    native_refresh,
    preset_sources::{ExportPresets, as_load_settings_files},
};

pub(super) fn take_first_model(
    project: Option<CliPresetProject>,
    input: LoadedInput,
    args: &mut DirectSliceArgs,
    report: &Path,
    presets: Option<&ExportPresets>,
) -> Result<CliModel, CliFailure> {
    let opened = match project {
        Some(opened) => opened,
        None if input.model.is_none()
            && crate::input_extension(&input.path).as_deref() == Some("3mf") =>
        {
            CliPresetProject::open_3mf_named(
                Arc::clone(&input.bytes),
                args.allow_newer_file,
                &input.filename,
            )
            .map_err(|error| {
                open_3mf_failure(
                    error,
                    (&input.path, report, &input.filename),
                    (&input.bytes, false),
                )
            })?
        }
        None => return input.into_model(report),
    };
    let plain = opened.is_plain_3mf();
    let project = take_first_project(opened, &input.path, args, report, presets)?;
    Ok(if plain {
        CliModel::plain_from_project(project, &input.filename)
    } else {
        CliModel::Saved(Box::new(project))
    })
}

/// Compose or open the admitted first 3MF after preset files and optional
/// `--uptodate` refresh (`OrcaSlicer.cpp:2539-3005,4228-4242`).
pub(super) fn take_first_project(
    mut project: CliPresetProject,
    first_path: &Path,
    args: &mut DirectSliceArgs,
    report: &Path,
    presets: Option<&ExportPresets>,
) -> Result<Project, CliFailure> {
    if args.inputs.len() > 1 {
        project.followed_by_input();
    }
    let plain = project.is_plain_3mf();
    let refresh = if !plain && project.is_cli_bbl_3mf() {
        load_first_refresh(&mut project, args, report, presets)?
    } else {
        None
    };
    let upward = crate::compatible_machine::project_upward(&project, refresh.as_ref())?;
    let loaded = match presets.filter(|_| !plain) {
        Some(presets) => {
            let settings = as_load_settings_files(&presets.settings);
            let filaments = as_load_settings_files(&presets.filaments);
            let request = presets.request(&settings, &filaments, &args.print_overrides);
            project
                .into_refreshed_project(
                    &request,
                    refresh.as_ref(),
                    None,
                    (args.uptodate, args.enable_timelapse),
                )
                .map(Some)
        }
        None => {
            if let Err(error) = project.check_mixed_filament_load() {
                return Err(mixed_filament_load_failure(error, report, upward));
            }
            project.into_project()
        }
    };
    loaded
        .map_err(|error| match error {
            SliceError::MixedFilamentInvalid { .. } => {
                mixed_filament_load_failure(error, report, upward)
            }
            error => preset_stage_failure(error, &mut args.diagnostics, report),
        })?
        .ok_or_else(|| {
            CliFailure::invalid_model_input(
                first_path,
                #[cfg(target_os = "linux")]
                report,
            )
        })
}

fn load_first_refresh(
    project: &mut CliPresetProject,
    args: &mut DirectSliceArgs,
    report: &Path,
    presets: Option<&ExportPresets>,
) -> Result<Option<ares_core::NativeRefreshPresets>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    if let Some(presets) = presets {
        let settings = as_load_settings_files(&presets.settings);
        let filaments = as_load_settings_files(&presets.filaments);
        let refresh_settings = args
            .uptodate
            .then_some(args.uptodate_settings.as_deref().unwrap_or_default());
        let (refresh, _) = native_refresh::load_for_replacement(
            native_refresh::RefreshInputs {
                datadir: args.datadir.as_deref(),
                resources_dir: None,
                settings: refresh_settings,
                filaments: None,
                #[cfg(target_os = "linux")]
                output: report,
            },
            project,
            (&settings, &filaments, &presets.sources),
            Some(&mut args.diagnostics),
        )?;
        return Ok(refresh);
    }
    if !args.uptodate {
        return Ok(None);
    }
    let Some(source) = project.upward_source().map_err(std::io::Error::other)? else {
        return Ok(None);
    };
    native_refresh::load_for_project(
        native_refresh::RefreshInputs {
            datadir: args.datadir.as_deref(),
            resources_dir: None,
            settings: args.uptodate_settings.as_deref(),
            filaments: args.uptodate_filaments.as_deref(),
            #[cfg(target_os = "linux")]
            output: report,
        },
        source,
        Some(&mut args.diagnostics),
    )
    .map(Some)
}

/// One positional input loaded once by admission.
pub(crate) struct LoadedInput {
    pub(crate) path: PathBuf,
    pub(crate) filename: String,
    pub(crate) bytes: Arc<Vec<u8>>,
    pub(crate) model: Option<CliModel>,
}

impl LoadedInput {
    pub(super) fn into_model(self, report: &Path) -> Result<CliModel, CliFailure> {
        Ok(match self.model {
            Some(model) => model,
            None => load_input_model((&self.path, &self.bytes), (false, None), report, None)?
                .ok_or_else(|| {
                    let ext = crate::input_extension(&self.path).unwrap_or_default();
                    match crate::unsupported_model_format(&ext) {
                        Some(error) => CliFailure::Legacy(Box::new(error)),
                        None => CliFailure::invalid_model_input(
                            &self.path,
                            #[cfg(target_os = "linux")]
                            report,
                        ),
                    }
                })?,
        })
    }
}

pub(super) fn refuse_unknown_format(
    path: &Path,
    slicing: bool,
    report: &Path,
) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let ext = crate::input_extension(path).unwrap_or_default();
    // The route itself slices STEP and names the formats Native reads but Ares does not.
    if crate::unsupported_model_format(&ext).is_some() || (slicing && crate::is_cad_extension(&ext))
    {
        return Ok(());
    }
    Err(CliFailure::invalid_model_input(
        path,
        #[cfg(target_os = "linux")]
        report,
    )
    .with_stderr(format!(
        "{}: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.\n",
        path.display()
    )))
}

pub(super) fn read_input(path: &Path, report: &Path) -> Result<Vec<u8>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    std::fs::read(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                report,
            )
        } else {
            CliFailure::invalid_model_input(
                path,
                #[cfg(target_os = "linux")]
                report,
            )
        }
    })
}

pub(super) fn input_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| "input".to_owned(), crate::inspect_load::source_string)
}

pub(crate) fn load_input_model(
    (path, bytes): (&Path, &[u8]),
    (first, selection): (bool, Option<u32>),
    report: &Path,
    diagnostics: Option<&mut crate::diagnostics::DiagnosticLog>,
) -> Result<Option<CliModel>, CliFailure> {
    let ext = crate::input_extension(path).unwrap_or_default();
    let filename = input_name(path);
    let filename = filename.as_str();
    if ext == "amf" {
        return match CliModel::amf_with_diagnostic(bytes, filename) {
            Ok((model, _)) => Ok(Some(model)),
            Err(error) => {
                if let Some(diagnostics) = diagnostics {
                    diagnostics.amf_load_error(&error);
                }
                Err(CliFailure::invalid_model_input(
                    path,
                    #[cfg(target_os = "linux")]
                    report,
                )
                .with_stderr(format!("{}: {error}\n", path.display())))
            }
        };
    }
    let model = match ext.as_str() {
        "3mf" => CliModel::plain_3mf_selected(bytes, filename, first, selection),
        "stl" | "oltp" => {
            ImportedStl::read(bytes, filename).map(|model| CliModel::Stl(Box::new(model)))
        }
        "obj" => CliModel::obj_with_mtl(bytes, filename, |_, mtl| {
            crate::preset_sources::resolve_obj_mtl(path, mtl)
        }),
        "drc" => CliModel::drc(bytes, filename),
        _ => return Ok(None),
    };
    match model {
        Ok(model) => Ok(Some(model)),
        Err(SliceError::FileListInvalidOrder) => Err(CliFailure::invalid_file_list_order(report)),
        Err(error @ SliceError::EmptySelectedPlate) => {
            Err(CliFailure::empty_selected_import(path, report, error))
        }
        Err(error) => {
            if ext == "obj"
                && let Some(diagnostics) = diagnostics
            {
                diagnostics.obj_load_error(path, &error);
            }
            Err(model_load_failure(path, &error, report, &ext))
        }
    }
}

fn model_load_failure(path: &Path, error: &SliceError, report: &Path, ext: &str) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let detail = if matches!(ext, "stl" | "oltp") {
        "Loading of a model file failed.".to_owned()
    } else {
        match error {
            SliceError::ModelRead(inner) => model_detail(inner, ext),
            SliceError::EmptyInput => {
                "The supplied file couldn't be read because it's empty.".to_owned()
            }
            SliceError::InvalidInput(message) if matches!(ext, "obj" | "amf" | "drc") => {
                message.clone()
            }
            _ => "Loading of a model file failed.".to_owned(),
        }
    };
    CliFailure::invalid_model_input(
        path,
        #[cfg(target_os = "linux")]
        report,
    )
    .with_stderr(format!("{}: {detail}\n", path.display()))
}

fn model_detail(error: &SliceError, ext: &str) -> String {
    match error {
        SliceError::EmptyInput if ext != "stl" => {
            "The supplied file couldn't be read because it's empty.".to_owned()
        }
        SliceError::InvalidInput(message) if matches!(ext, "obj" | "amf" | "drc") => {
            message.clone()
        }
        _ => "Loading of a model file failed.".to_owned(),
    }
}

pub(super) fn open_3mf_failure(
    error: SliceError,
    (first, path, filename): (&Path, &Path, &str),
    (bytes, legacy_model_read): (&[u8], bool),
) -> CliFailure {
    match error {
        SliceError::ModelRead(_) if !legacy_model_read => CliFailure::invalid_model_input(
            first,
            #[cfg(target_os = "linux")]
            path,
        ),
        SliceError::EmbeddedPresetIni(detail) => CliFailure::invalid_model_input_detail(
            first,
            #[cfg(target_os = "linux")]
            path,
            detail,
        ),
        error if CliFailure::custom_gcode_xml_detail(&error).is_some() => {
            let detail = CliFailure::custom_gcode_xml_detail(&error)
                .unwrap()
                .to_owned();
            CliFailure::invalid_model_input_detail(
                first,
                #[cfg(target_os = "linux")]
                path,
                detail,
            )
        }
        SliceError::FileVersionNotSupported
            if ares_core::saved_project_is_empty(bytes, filename) =>
        {
            CliFailure::empty_selected_import(first, path, SliceError::EmptySelectedPlate)
        }
        error => crate::failure::slice_error_to_failure(
            error,
            path,
            #[cfg(target_os = "linux")]
            0,
        ),
    }
}

pub(super) fn is_unopenable_3mf(error: &SliceError) -> bool {
    let SliceError::ModelRead(inner) = error else {
        return false;
    };
    matches!(inner.as_ref(), SliceError::EmptyInput)
        || matches!(
            inner.as_ref(),
            SliceError::InvalidInput(message)
                if message.starts_with("invalid project archive:")
                    && !message.starts_with("invalid project archive: entry ")
        )
}

pub(super) fn log_loaded_diagnostics(
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
    loaded: &ares_core::Project,
) {
    if let Some(reason) = loaded.embedded_settings_parse_error() {
        diagnostics.embedded_settings_parse_error(reason);
    }
    for _ in 0..loaded.failed_convex_hull_count() {
        diagnostics.convex_hull_failed();
    }
}

pub(super) fn report_failure(
    failure: CliFailure,
    report: Option<&Path>,
) -> Result<super::Admission, CliFailure> {
    match report {
        Some(_) => Err(failure),
        None => failure.report_without_result(),
    }
}
