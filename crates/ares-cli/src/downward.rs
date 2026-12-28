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
) -> Result<Vec<DownwardMachine>, CliFailure> {
    if !args.downward_check {
        return Ok(Vec::new());
    }
    let explicit: Vec<&str> = args
        .downward_settings
        .as_deref()
        .unwrap_or_default()
        .split(';')
        .filter(|path| !path.is_empty())
        .collect();
    if explicit.is_empty() {
        let Some(identity) = identity else {
            return Ok(Vec::new());
        };
        let paths = default_targets(identity, resources_dir)?;
        return load_files(&paths, output);
    }
    let paths: Vec<PathBuf> = explicit.into_iter().map(PathBuf::from).collect();
    load_files(&paths, output)
}

/// Validates explicit `--downward-settings` on STL/plain inputs and refuses
/// valid targets instead of dereferencing empty `plate_obj_size_infos[0]`
/// (`OrcaSlicer.cpp:4836`, ARD-0123).
pub(super) fn reject_stl_targets(
    args: &ProjectActionArgs,
    output: &Path,
) -> Result<(), CliFailure> {
    let targets = load(args, output, (None, None))?;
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
) -> Result<Vec<DownwardMachine>, CliFailure> {
    match load(args, output, (identity, resources_dir)) {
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
) -> Result<Vec<String>, CliFailure> {
    crate::failure::slicing::check(args, plate, upward)?;
    let machines = load(
        &args.project_actions,
        args.output(),
        (identity, args.resources_dir.as_deref()),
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

fn load_files(paths: &[PathBuf], output: &Path) -> Result<Vec<DownwardMachine>, CliFailure> {
    for path in paths {
        if !path.exists() {
            return Err(CliFailure::downward_missing(path, output));
        }
    }
    let labels: Vec<String> = paths
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    let read = crate::preset_sources::read_preset_files(&labels).map_err(|failure| {
        if paths.iter().any(|path| !path.exists()) {
            let missing = paths.iter().find(|path| !path.exists()).unwrap();
            CliFailure::downward_missing(missing, output)
        } else {
            failure
        }
    })?;
    let files = crate::preset_sources::as_load_settings_files(&read);
    let sources = crate::preset_sources::load(None, files.iter().copied()).map_err(|error| {
        match error.downcast::<ares_core::SliceError>() {
            Ok(error) => crate::failure::slice_error_to_failure(
                *error,
                output,
                #[cfg(target_os = "linux")]
                0,
            ),
            Err(_) => CliFailure::downward_config(output),
        }
    })?;
    let mut machines = Vec::with_capacity(files.len());
    for file in &files {
        match ares_core::load_downward_machine(file, Some(&sources)) {
            Ok(DownwardMachineLoad::Machine(machine)) => machines.push(machine),
            Ok(DownwardMachineLoad::InvalidTypeOrFrom) => {
                return Err(CliFailure::downward_invalid_type(output));
            }
            Err(_) => return Err(CliFailure::downward_config(output)),
        }
    }
    Ok(machines)
}
