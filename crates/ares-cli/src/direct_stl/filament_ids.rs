use std::path::Path;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(crate) fn resolve_route(args: &DirectSliceArgs) {
    if !args.load_filament_ids.is_empty()
        && args
            .inputs
            .iter()
            .any(|input| crate::input_extension(input).as_deref() != Some("stl"))
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--load-filament-ids requires direct STL slicing",
        )
        .exit();
    }
}

pub(super) struct FilamentIds<'a> {
    ids: &'a [i32],
    preset_count: usize,
}

pub(super) fn preset_count(args: &DirectSliceArgs) -> usize {
    match args.load_filaments.as_deref().unwrap_or_default() {
        [label] if label.trim_matches([' ', '\t']).is_empty() => 0,
        labels => labels.len(),
    }
}

pub(super) fn admit<'a>(
    args: &'a DirectSliceArgs,
    output: &Path,
) -> Result<FilamentIds<'a>, CliFailure> {
    let ids = &args.load_filament_ids;
    let preset_count = preset_count(args);
    // OrcaSlicer.cpp:1692–1706 checks prerequisites before reading model files.
    if !ids.is_empty() && (ids.len() != args.inputs.len() || preset_count == 0) {
        return Err(invalid(output));
    }
    Ok(FilamentIds { ids, preset_count })
}

impl FilamentIds<'_> {
    pub(super) fn requested(&self) -> bool {
        !self.ids.is_empty()
    }

    pub(super) fn slot(&self, index: usize, output: &Path) -> Result<Option<i32>, CliFailure> {
        let slot = self.ids.get(index).copied().filter(|&id| id > 0);
        // OrcaSlicer.cpp:1927–1936 checks the slot against the loaded list during STL import.
        if slot.is_some_and(|id| id as usize > self.preset_count) {
            return Err(invalid(output));
        }
        Ok(slot)
    }
}

fn invalid(output: &Path) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        String::new(),
    )
}
