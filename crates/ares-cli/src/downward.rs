use std::{
    fs,
    path::{Path, PathBuf},
};

use ares_core::{
    DownwardMachine, DownwardMachineLoad, SavedPrinterIdentity, UpwardMachineInput,
    UpwardMachineSource,
};

use crate::{SliceArgs, args::ProjectActionArgs, failure::CliFailure};

pub(super) fn load(
    args: &ProjectActionArgs,
    output: &Path,
    (identity, resources_dir): (Option<&SavedPrinterIdentity>, Option<&Path>),
    warnings: &mut crate::PositionalWarnings,
) -> Result<Vec<DownwardMachine>, CliFailure> {
    if !args.downward_check {
        return Ok(Vec::new());
    }
    let explicit: Vec<String> = args
        .downward_settings
        .as_deref()
        .map(crate::split_native_list)
        .unwrap_or_default();
    if explicit.is_empty() {
        let Some(identity) = identity else {
            return Ok(Vec::new());
        };
        let paths = default_targets(identity, resources_dir)?;
        return load_files(&paths, output, warnings);
    }
    let paths: Vec<PathBuf> = explicit.into_iter().map(PathBuf::from).collect();
    load_files(&paths, output, warnings)
}

/// Validates explicit `--downward-settings` on STL/plain inputs and refuses
/// valid targets instead of dereferencing empty `plate_obj_size_infos[0]`
/// (`OrcaSlicer.cpp:4836`, ARD-0123).
pub(super) fn reject_stl_targets(
    args: &ProjectActionArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    let targets = load(args, output, (None, None), warnings)?;
    if !targets.is_empty() {
        return Err(CliFailure::Legacy(Box::new(
            ares_core::SliceError::DownwardCheckRequiresSavedPlates,
        )));
    }
    Ok(())
}

pub(super) fn load_with_upward(
    args: &ProjectActionArgs,
    output: &Path,
    (identity, resources_dir): (Option<&SavedPrinterIdentity>, Option<&Path>),
    (source, input): (Option<&UpwardMachineSource>, UpwardMachineInput<'_>),
    warnings: &mut crate::PositionalWarnings,
) -> Result<Vec<DownwardMachine>, CliFailure> {
    match load(args, output, (identity, resources_dir), warnings) {
        Ok(targets) => Ok(targets),
        Err(failure) => {
            let Some(source) = source else {
                return Err(failure);
            };
            let upward = source.select(input).map_err(|error| {
                crate::failure::slice_error_to_failure(
                    error,
                    output,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
            Err(failure.with_upward_report(upward))
        }
    }
}

fn default_targets(
    identity: &SavedPrinterIdentity,
    resources_dir: Option<&Path>,
) -> Result<Vec<PathBuf>, CliFailure> {
    if identity.model.is_empty() {
        return Ok(Vec::new());
    }
    let resources = crate::installed_resources::resolve(resources_dir)?;
    let Ok(bytes) = fs::read(resources.join("profiles/BBL/cli_config.json")) else {
        return Ok(Vec::new());
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Ok(Vec::new());
    };
    let Some(entries) = json
        .get("printer")
        .and_then(|printers| printers.get(&identity.model))
        .and_then(|model| model.get("downward_check"))
        .and_then(|check| check.get(&identity.system_name))
        .and_then(|entries| entries.as_array())
    else {
        return Ok(Vec::new());
    };
    let mut paths = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(name) = entry.as_str() else {
            return Ok(Vec::new());
        };
        paths.push(
            resources
                .join("profiles/BBL/machine_full")
                .join(format!("{name}.json")),
        );
    }
    Ok(paths)
}

pub(super) fn report(
    args: &SliceArgs,
    plate: &ares_core::SlicedPlate,
    upward: &[String],
    identity: Option<&SavedPrinterIdentity>,
    warnings: &mut crate::PositionalWarnings,
) -> Result<Vec<String>, CliFailure> {
    crate::failure::slicing::check(args, plate, upward)?;
    let machines = load(
        &args.project_actions,
        args.output(),
        (identity, args.resources_dir.as_deref()),
        warnings,
    )
    .map_err(|error| error.with_upward_report(upward.to_vec()))?;
    if machines.is_empty() {
        return Ok(Vec::new());
    }
    Ok(ares_core::compatible_downward_machines(
        plate
            .object_size
            .expect("downward targets request plate dimensions"),
        &machines,
        false,
    ))
}

fn load_files(
    paths: &[PathBuf],
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
) -> Result<Vec<DownwardMachine>, CliFailure> {
    let mut machines = Vec::with_capacity(paths.len());
    for path in paths {
        if !path.exists() {
            return Err(CliFailure::downward_missing(path, output));
        }
        let label = path.to_string_lossy().into_owned();
        let Ok(mut record) =
            crate::preset_sources::read_preset_files(&[label]).map(|mut files| files.remove(0))
        else {
            return Err(CliFailure::downward_config(output));
        };
        let sanitized = ares_core::sanitize_preset_document(&record.json)
            .map_err(|_| CliFailure::downward_config(output))?;
        if !sanitized.substitutions.is_empty() {
            warnings.record_action_preset(&record.label, output, &sanitized.substitutions);
        }
        record.json = sanitized.json;
        let file = record.as_load_settings_file();
        let sources =
            crate::preset_sources::load(None, std::iter::once(file)).map_err(|error| {
                match error.downcast::<ares_core::SliceError>() {
                    Ok(error) => downward_slice_failure(*error, output),
                    Err(error) => CliFailure::config_file_error(
                        #[cfg(target_os = "linux")]
                        output,
                        format!("{error}\n"),
                    ),
                }
            })?;
        match ares_core::load_downward_machine(&file, Some(&sources)) {
            Ok(DownwardMachineLoad::Machine(machine)) => machines.push(machine),
            Ok(DownwardMachineLoad::InvalidTypeOrFrom) => {
                return Err(CliFailure::downward_invalid_type(output));
            }
            Err(error) => return Err(downward_slice_failure(error, output)),
        }
    }
    Ok(machines)
}

fn downward_slice_failure(error: ares_core::SliceError, output: &Path) -> CliFailure {
    match &error {
        ares_core::SliceError::PresetAdmission(_)
        | ares_core::SliceError::UnsupportedPresetSource { .. }
        | ares_core::SliceError::InvalidPresetFile(_) => crate::failure::slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            0,
        ),
        _ => CliFailure::downward_config(output),
    }
}

/// Standalone `--downward-check` action (`OrcaSlicer.cpp:1469`): loads the
/// project admission and downward settings, then writes the action result
/// with both compatibility lists without slicing.
pub(super) fn check_standalone(
    direct: &crate::args::DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    let three_mf = direct
        .inputs
        .first()
        .is_some_and(|input| crate::input_extension(input).as_deref() == Some("3mf"));
    let (upward, downward) = if three_mf {
        let upward = crate::compatible_machine::admitted_upward(admission)?;
        let identity = admission
            .project()
            .and_then(|project| project.saved_printer_identity());
        let targets = load(
            &direct.project_actions,
            output,
            (identity.as_ref(), None),
            warnings,
        )
        .map_err(|failure| failure.with_upward_report(upward.clone()))?;
        let downward = admission
            .project()
            .and_then(|project| project.project())
            .map(|project| project.check_downward(direct.selection.unwrap_or(0), &targets))
            .unwrap_or_default();
        (upward, downward)
    } else {
        reject_stl_targets(&direct.project_actions, output, warnings)?;
        (Vec::new(), Vec::new())
    };
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result_with_downward(
        output,
        (0, "Success."),
        (0, direct.strict_enabled()),
        (&upward, &downward),
        &warnings.take(),
    );
    #[cfg(not(target_os = "linux"))]
    let _ = (upward, downward);
    Ok(())
}
