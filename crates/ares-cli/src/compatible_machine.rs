//! Original-machine resource bytes for OrcaSlicer.cpp:2820-2842.
use std::{fs, io, path::Path};

use ares_core::UpwardMachineSource;

use crate::failure::CliFailure;

pub(super) fn prepare_replacement_upward(
    project: &mut ares_core::CliPresetProject,
    resources: Option<&Path>,
    refresh: Option<&ares_core::NativeRefreshPresets>,
) -> Result<(), CliFailure> {
    if !project.is_bbl_family_3mf() {
        return Ok(());
    }
    let machine;
    let input = if let Some(refresh) = refresh {
        ares_core::UpwardMachineInput::RetainedRefresh(refresh)
    } else {
        let source = project.upward_source().map_err(io::Error::other)?;
        machine = read_machine_full(source, &crate::installed_resources::resolve(resources)?)?;
        ares_core::UpwardMachineInput::FetchOriginal(machine.as_deref())
    };
    project
        .prepare_replacement_upward(input)
        .map_err(io::Error::other)?;
    Ok(())
}

/// `OrcaSlicer.cpp:2820-2842` reads the original printer file only for a run whose
/// last input is this BBL-family 3MF; otherwise the archive's own list stays.
pub(super) fn project_upward(
    project: &ares_core::CliPresetProject,
    refresh: Option<&ares_core::NativeRefreshPresets>,
) -> Result<Vec<String>, CliFailure> {
    let source = project.upward_source().map_err(io::Error::other)?;
    match source {
        Some(source) if !project.is_cli_bbl_3mf() => Ok(source
            .select(ares_core::UpwardMachineInput::Embedded)
            .map_err(io::Error::other)?),
        source => export_upward(source, refresh),
    }
}

/// The upward list of the first saved project, for actions that do not refresh it.
pub(super) fn admitted_upward(
    admission: &crate::first_3mf::Admission,
) -> Result<Vec<String>, CliFailure> {
    admission
        .project()
        .map_or_else(|| Ok(Vec::new()), |project| project_upward(project, None))
}

// OrcaSlicer.cpp:2557,2643,2820–2842 takes the upward list from the
// refresh file when supplied, otherwise from the original saved printer.
pub(super) fn export_upward(
    source: Option<&UpwardMachineSource>,
    refresh: Option<&ares_core::NativeRefreshPresets>,
) -> Result<Vec<String>, CliFailure> {
    let Some(source) = source else {
        return Ok(Vec::new());
    };
    let machine;
    let input = if let Some(refresh) = refresh {
        ares_core::UpwardMachineInput::RetainedRefresh(refresh)
    } else {
        machine = read_machine_full(Some(source), &crate::installed_resources::resolve(None)?)?;
        ares_core::UpwardMachineInput::FetchOriginal(machine.as_deref())
    };
    Ok(source.select(input).map_err(io::Error::other)?)
}

pub(super) fn log_missing_original_presets(
    source: Option<&UpwardMachineSource>,
    resources: &Path,
    log: Option<&mut crate::diagnostics::DiagnosticLog>,
) {
    let Some(source) = source else { return };
    let Some(log) = log else { return };
    if !source.system_printer().is_empty() {
        let path = resources
            .join("profiles/BBL/machine_full")
            .join(format!("{}.json", source.system_printer()));
        if !path.exists() {
            log.warning(format_args!(
                "run:2864, can not find system preset file: {} ",
                path.display()
            ));
        }
    }
    if !source.system_process().is_empty() {
        let path = resources
            .join("profiles/BBL/process_full")
            .join(format!("{}.json", source.system_process()));
        if !path.exists() {
            log.warning(format_args!(
                "run:2888, can not find system preset file: {} ",
                path.display()
            ));
        }
    }
}

pub(super) fn read_machine_full(
    source: Option<&UpwardMachineSource>,
    resources: &Path,
) -> Result<Option<Vec<u8>>, CliFailure> {
    let Some(original) = source else {
        return Ok(None);
    };
    if original.system_printer().is_empty() {
        return Ok(None);
    }
    let path = resources
        .join("profiles")
        .join("BBL")
        .join("machine_full")
        .join(format!("{}.json", original.system_printer()));
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}
