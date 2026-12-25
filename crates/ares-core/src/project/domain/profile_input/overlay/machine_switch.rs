//! Machine-switch detection for the selected-profile overlay.

use crate::{ProjectSettings, SliceError, project::raw_settings::ProjectSettingsRaw};

/// The selected-profile overlay onto a raw settings view:
/// non-filament keys overwrite, filament keys fill per loaded slot, and
/// the identity/dynamic-group keys are rebuilt (`OrcaSlicer.cpp:2750-2812,
/// 3155-3161,3259-3271,3301`). `merged` seeds from the embedded view and
/// is returned with every profile-supplied key applied.
/// The `machine_switch` state the merge consumes
/// (`OrcaSlicer.cpp:2622-2640`): an incompatible loaded machine with no
/// loaded process forces compatibility, and the config-application stage
/// records the switch. `rename_process` carries the `is_bbl_3mf` gate of
/// the `"(auto)"` preset rename (`:2660-2702`).
pub(crate) struct MachineSwitch {
    pub(crate) system_name: String,
    pub(crate) rename_process: bool,
}

/// `OrcaSlicer.cpp:2622-2640,2585-2596`: the merge-side machine-switch —
/// a loaded machine (typed `printer_settings_id` non-empty) with no
/// loaded process, differing from the embedded printer, and not already
/// listed in the embedded `print_compatible_printers`. The `-17`
/// rejection adjudication itself stays in `project_slice/compatibility.rs`.
pub(crate) fn machine_switch(
    embedded_raw: &ProjectSettingsRaw,
    settings: &ProjectSettings,
    profile_raw: &ProjectSettingsRaw,
    load_names: Option<&crate::project_slice::compatibility::LoadedPresetNames>,
    (bbl_family_3mf, cli_bbl_3mf): (bool, bool),
) -> Result<Option<MachineSwitch>, SliceError> {
    if !bbl_family_3mf {
        return Ok(None);
    }
    let loaded_process = load_names.map_or(
        !settings.project.preset.print_settings_id.0.is_empty(),
        |names| names.process.is_some(),
    );
    if loaded_process {
        return Ok(None);
    }
    let embedded_printer = embedded_raw
        .get("printer_settings_id")
        .and_then(|value| value.element(0))
        .and_then(|value| match value {
            crate::project::raw_settings::RawConfigValue::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .unwrap_or_default();
    if embedded_printer.is_empty() {
        return Ok(None);
    }
    let (loaded_machine, system_name) = match load_names.and_then(|names| names.machine.as_ref()) {
        Some(machine) => (machine.name.as_str(), machine.system_name()),
        None => {
            let name = settings.project.preset.printer_settings_id.0.as_str();
            (name, name)
        }
    };
    if loaded_machine.is_empty() || loaded_machine == embedded_printer {
        return Ok(None);
    }
    // `OrcaSlicer.cpp:2941`: the embedded process must be compatible with the
    // loaded machine via `is_compatible_with_printer`, not just by name.
    if crate::project_slice::compatibility::retained_process_compatible(
        embedded_raw,
        profile_raw,
        system_name,
    )? {
        return Ok(None);
    }
    Ok(Some(MachineSwitch {
        system_name: system_name.to_owned(),
        rename_process: cli_bbl_3mf,
    }))
}

/// `OrcaSlicer.cpp:1544-1551,1824-1826,2321-2323,3336-3341,3409,3466-3481`:
/// when `machine_switch` runs without a loaded process and either the extruder
/// count or variant count changes, Native loads the new machine's
/// `default_print_profile` from `<resources>/profiles/BBL/process_full/`.
pub(crate) fn check_variant_change(
    embedded_raw: &ProjectSettingsRaw,
    merged: &ProjectSettingsRaw,
    profile_raw: &ProjectSettingsRaw,
    refreshed_process: bool,
) -> Result<(), SliceError> {
    let current_extruder_count = vector_len_or_default(embedded_raw, "nozzle_diameter");
    let print_source = if refreshed_process {
        merged
    } else {
        embedded_raw
    };
    let current_print_variant_count = vector_len_or_default(print_source, "print_extruder_variant");
    let (new_extruder_count, new_printer_variant_count) = if merged.contains_key("nozzle_diameter")
    {
        (
            merged.decoded_vector_len("nozzle_diameter"),
            vector_len_or_default(merged, "printer_extruder_variant"),
        )
    } else {
        (1, 1)
    };
    if current_extruder_count == new_extruder_count
        && current_print_variant_count == new_printer_variant_count
    {
        return Ok(());
    }
    let profile = profile_raw
        .get("default_print_profile")
        .and_then(crate::project::raw_settings::RawConfigValue::token)
        .unwrap_or_default()
        .to_owned();
    Err(SliceError::MachineSwitchDefaultProcess { profile })
}

/// CLI `--info` saved-project entry (`OrcaSlicer.cpp:3466-3481`) without
/// materializing a full merged project.
pub(crate) fn validate_saved_machine_switch(
    embedded_raw: &ProjectSettingsRaw,
    settings: &ProjectSettings,
    profile_raw: &ProjectSettingsRaw,
    load_names: &crate::project_slice::compatibility::LoadedPresetNames,
) -> Result<(), SliceError> {
    if machine_switch(
        embedded_raw,
        settings,
        profile_raw,
        Some(load_names),
        (true, true),
    )?
    .is_none()
    {
        return Ok(());
    }
    let mut merged = ProjectSettingsRaw::default();
    for key in ["nozzle_diameter", "printer_extruder_variant"] {
        if let Some(value) = profile_raw.get(key).or_else(|| embedded_raw.get(key)) {
            merged.insert(key.to_owned(), value.clone());
        }
    }
    check_variant_change(embedded_raw, &merged, profile_raw, false)
}

fn vector_len_or_default(raw: &ProjectSettingsRaw, key: &str) -> usize {
    if raw.contains_key(key) {
        raw.decoded_vector_len(key)
    } else {
        1
    }
}
