use std::{
    fs,
    path::{Path, PathBuf},
};

use ares_core::{DownwardMachine, SavedPrinterIdentity, UpwardMachineInput, UpwardMachineSource};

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
        return default_targets(identity, resources_dir)?
            .iter()
            .map(|path| load_one(path, output))
            .collect();
    }
    explicit
        .into_iter()
        .map(|path| load_one(Path::new(path), output))
        .collect()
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

fn load_one(path: &Path, output: &Path) -> Result<DownwardMachine, CliFailure> {
    let bytes = fs::read(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            CliFailure::downward_missing(path, output)
        } else {
            CliFailure::downward_config(output)
        }
    })?;
    DownwardMachine::from_machine_json(&bytes).map_err(|_| CliFailure::downward_config(output))
}
