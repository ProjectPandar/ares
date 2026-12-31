use std::path::{Path, PathBuf};

use ares_core::{CliPresetProject, ConfigOverrides, UpwardMachineInput, UpwardMachineSource};

use crate::preset_sources::PresetReadContext;

const UNKNOWN_FORMAT: &str =
    "Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.";
const LOAD_FAILED: &str = "Loading of a model file failed.";

pub(crate) fn reject_unloadable_inputs(
    inputs: &[PathBuf],
    outputdir: &Path,
) -> Result<(), CliFailure> {
    for input in inputs {
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let extension = crate::input_extension(input).unwrap_or_default();
        if name.ends_with(".amf.xml") {
            return Err(unloadable(input, outputdir, UNKNOWN_FORMAT));
        }
        match extension.as_str() {
            "stl" | "3mf" | "obj" | "amf" | "drc" => continue,
            "oltp" => {
                let Ok(bytes) = std::fs::read(input) else {
                    continue;
                };
                if !ares_core::validate_oltp_stl(&bytes) {
                    return Err(unloadable(input, outputdir, LOAD_FAILED));
                }
            }
            "svg" | "glb" | "gltf" | "fbx" => {
                let error = crate::unsupported_model_format(&extension)
                    .expect("unported format mapping covers matched extensions");
                return Err(stl_failure(
                    &outputdir.join("result.stl"),
                    StlExportFailure::Unsupported,
                    error.to_string(),
                ));
            }
            _ => return Err(unloadable(input, outputdir, UNKNOWN_FORMAT)),
        }
    }
    Ok(())
}

fn unloadable(input: &Path, outputdir: &Path, message: &str) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = outputdir;
    let resolved = crate::positional_warnings::resolve_input(input);
    CliFailure::export_failure(
        #[cfg(target_os = "linux")]
        &outputdir.join("result.stl"),
        (-6, "The input model file to the slicer can not be parsed."),
        format!("{}: {message}\n", resolved.display()),
    )
}

use crate::{
    CliFailure,
    diagnostics::DiagnosticLog,
    failure::StlExportFailure,
    preset_sources::{ExportPresets, as_load_settings_files},
};

pub(super) struct ExportRequest<'a> {
    pub(super) diagnostics: &'a mut DiagnosticLog,
    pub(super) warnings: &'a mut crate::PositionalWarnings,
    pub(super) actions: &'a crate::args::ProjectActionArgs,
    pub(super) inputs: &'a [PathBuf],
    pub(super) outputdir: &'a Path,
    pub(super) selection: Option<i32>,
    pub(super) datadir: Option<&'a Path>,
    pub(super) export_stls: Option<&'a Path>,
    pub(super) convert_unit: bool,
    pub(super) orient: Option<ares_core::OrientationDiagnostic<'static>>,
    pub(super) ensure_on_bed: bool,
    pub(super) arrange: ares_core::CliArrangeMode,
    pub(super) arrange_options: (bool, Option<bool>),
    pub(super) allow_multicolor_oneplate: Option<bool>,
    pub(super) clone_objects: Vec<i32>,
    pub(super) load_filament_ids: Vec<i32>,
    pub(super) repetitions: i32,
    pub(super) skip_objects: Vec<i32>,
    pub(super) allow_newer_file: bool,
    pub(super) enable_timelapse: bool,
    pub(super) skip_modified_gcodes: bool,
    pub(super) load_settings: Vec<String>,
    pub(super) load_filaments: Vec<String>,
    pub(super) uptodate: bool,
    pub(super) uptodate_settings: Option<&'a str>,
    pub(super) uptodate_filaments: Option<&'a str>,
    /// `OrcaSlicer.cpp:4254-4262`, due once the input files are read.
    pub(super) technology: Result<(), CliFailure>,
    pub(super) overrides: ConfigOverrides,
    pub(super) adopt_stl: bool,
    pub(super) transforms: Vec<ares_core::CliSavedProjectTransform>,
    pub(super) write_report: bool,
    pub(super) strict_mode: bool,
}

impl ExportPresets {
    pub(super) fn saved_diagnostics(
        &self,
        input: &[u8],
        followed: bool,
        diagnostics: &mut DiagnosticLog,
    ) -> Result<Vec<String>, CliFailure> {
        let Some(source) =
            UpwardMachineSource::from_project(input).map_err(std::io::Error::other)?
        else {
            return Ok(Vec::new());
        };
        diagnostics.startup_version();
        if followed {
            // OrcaSlicer.cpp:1740,2820: a later input leaves the archive's own list.
            return Ok(source
                .select(UpwardMachineInput::Embedded)
                .map_err(std::io::Error::other)?);
        }
        let resources = crate::installed_resources::resolve(None)?;
        diagnostics.project_vendors(
            Some(&source),
            (
                &as_load_settings_files(&self.settings),
                // Vendor lookup indexes the original slots, including empty labels.
                &as_load_settings_files(&self.filaments),
                Some(&self.sources),
            ),
            (None, None, false),
            Some(&resources),
        );
        let machine = crate::compatible_machine::read_machine_full(Some(&source), &resources)?;
        Ok(source
            .select(UpwardMachineInput::FetchOriginal(machine.as_deref()))
            .map_err(std::io::Error::other)?)
    }
}

pub(super) fn load_presets(
    datadir: Option<&Path>,
    (settings, filaments): (&[impl AsRef<str>], &[impl AsRef<str>]),
    (overrides, adopt_stl): (&mut ConfigOverrides, bool),
    report: &Path,
    (diagnostics, warnings): (&mut DiagnosticLog, &mut crate::PositionalWarnings),
) -> Result<ExportPresets, CliFailure> {
    let mut ctx = PresetReadContext::new(datadir, report, Some(diagnostics), Some(warnings));
    let presets = if adopt_stl {
        ExportPresets::load_stl_files(datadir, settings, filaments, overrides, &mut ctx)?
    } else {
        ExportPresets::load(datadir, settings, filaments, &mut ctx)?
    };
    presets.validate(report)?;
    Ok(presets)
}

#[cfg(target_os = "linux")]
pub(super) fn write_success(
    report_path: &Path,
    upward_machines: &[String],
    downward_machines: &[String],
    strict_mode: bool,
    warnings: &[crate::result_json::CliWarning],
) {
    let _ = crate::result_json::ResultJson {
        strict_mode,
        return_code: 0,
        error_string: "Success.",
        plate_index: 0,
        layer_height: 0.0,
        wall_loops: 0,
        sparse_infill_density: 0.0,
        upward_machines,
        downward_machines,
        sliced_count: None,
        sliced_plates: &[],
        warnings,
    }
    .write(report_path);
}

pub(super) fn write_report(
    report_path: &Path,
    (upward_machines, downward_machines): (&[String], &[String]),
    (enabled, strict_mode): (bool, bool),
    warnings: &mut crate::PositionalWarnings,
) {
    #[cfg(not(target_os = "linux"))]
    let _ = (
        report_path,
        upward_machines,
        downward_machines,
        enabled,
        strict_mode,
        warnings,
    );
    #[cfg(target_os = "linux")]
    if enabled {
        let records = warnings.take();
        write_success(
            report_path,
            upward_machines,
            downward_machines,
            strict_mode,
            &records,
        );
    }
}

pub(super) fn validate_raw_stages(
    inputs: &[(&[u8], &str)],
    presets: &ExportPresets,
    overrides: &ConfigOverrides,
    report: &Path,
    diagnostics: &mut DiagnosticLog,
) -> Result<(), CliFailure> {
    let settings = as_load_settings_files(&presets.settings);
    let filaments = as_load_settings_files(&presets.filaments);
    ares_core::validate_stl_preset_stages(inputs, presets.request(&settings, &filaments, overrides))
        .map_err(|error| {
            if crate::failure::is_preset_stage_error(&error) {
                crate::failure::preset_stage_failure(error, diagnostics, report)
            } else {
                stl_failure(report, StlExportFailure::Input, error.to_string())
            }
        })
}

pub(super) fn reject_unsupported(
    outputdir: &Path,
    options: &[(bool, &str)],
) -> Result<(), CliFailure> {
    if let Some((_, option)) = options.iter().find(|(present, _)| *present) {
        return Err(stl_failure(
            &outputdir.join("result.stl"),
            StlExportFailure::Unsupported,
            format!("unsupported STL export option {option}"),
        ));
    }
    Ok(())
}

pub(super) fn stl_failure(
    report_path: &Path,
    kind: StlExportFailure,
    detail: String,
) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = report_path;
    CliFailure::stl_export(
        #[cfg(target_os = "linux")]
        report_path,
        kind,
        detail,
    )
}

/// `bbs_3mf.cpp:1537-1551,1944-1947`: the first saved 3MF's application version is checked
/// while `CliPresetProject::open_3mf` loads it (`profile_project.rs::prefetch_and_check_version`).
/// Reuse that admitted project instead of reopening and revalidating the root model XML.
pub(super) fn reject_newer_project(
    loaded: Option<&CliPresetProject>,
    files: &[(std::sync::Arc<Vec<u8>>, &str)],
    allow_newer_file: bool,
    report: &Path,
) -> Result<(), CliFailure> {
    let Some((bytes, filename)) = files.first() else {
        return Ok(());
    };
    if allow_newer_file
        || loaded.is_some()
        || !Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        return Ok(());
    }
    match ares_core::validate_project_version(bytes.as_slice(), allow_newer_file) {
        // Model.cpp:500-501 refuses an empty model before the version is read.
        Err(error @ ares_core::SliceError::FileVersionNotSupported)
            if !ares_core::saved_project_is_empty(bytes, filename) =>
        {
            Err(crate::failure::slice_error_to_failure(
                error,
                report,
                #[cfg(target_os = "linux")]
                0,
            ))
        }
        _ => Ok(()),
    }
}
