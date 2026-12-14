//! Original-machine resource bytes for OrcaSlicer.cpp:2820-2842.
use std::{fs, io, path::Path};

use ares_core::UpwardMachineSource;

use crate::failure::CliFailure;

pub(super) fn prepare_replacement_upward(
    project: &mut ares_core::CliPresetProject<'_>,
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
