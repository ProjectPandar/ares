//! `print_compatible_printers` load gates
//! (`OrcaSlicer.cpp:2575-2620`; `-17` exit at `:2650-2654`).

use crate::{
    SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// Fourth-branch adjudication of a plain CLI 3MF slice: compatible unless
/// the embedded `print_compatible_printers` (`OrcaSlicer.cpp:1770`) is a
/// non-empty list that does not contain the current printer's system name
/// (`:2608-2620`). An absent or empty list keeps the old-3mf compatible
/// rule (`:2614-2618`); rejection is `CLI_PROCESS_NOT_COMPATIBLE`
/// (`:2653-2654`, `Utils.hpp:42`).
pub(crate) fn reject_incompatible_process(raw: &ProjectSettingsRaw) -> Result<(), SliceError> {
    let Some(compatible) = text_list(raw, "print_compatible_printers") else {
        return Ok(());
    };
    if compatible.is_empty() {
        return Ok(());
    }
    let printer = printer_system_name(raw);
    if compatible.contains(&printer) {
        Ok(())
    } else {
        Err(SliceError::ProcessNotCompatible)
    }
}

/// Loaded `--load-settings` preset descriptor: only the fields the
/// adjudication reads (`OrcaSlicer.cpp:2034-2098`).
#[derive(Clone)]
pub(crate) struct PresetDescriptor {
    /// `config_name` (`load_config_file` result).
    pub name: String,
    /// `from`: `system` names itself the system preset
    /// (`:2041-2044,:2081-2084`).
    pub from: String,
    /// `inherits`: the system name for user/User-scoped files
    /// (`:2045,:2085`).
    pub inherits: Option<String>,
    /// `compatible_printers` (`:2090`), process files only.
    pub compatible_printers: Vec<String>,
    pub compatible_printers_condition: String,
}

impl PresetDescriptor {
    /// `new_*_system_name` (`OrcaSlicer.cpp:2041-2046,:2081-2086`).
    pub(crate) fn system_name(&self) -> &str {
        if self.from == "system" {
            &self.name
        } else {
            self.inherits.as_deref().unwrap_or_default()
        }
    }
}

/// The `new_*` names the `--load-settings` file loop produced
/// (`OrcaSlicer.cpp:2023-2106`): `None` when the list carried no file of
/// that kind.
#[derive(Clone)]
pub(crate) struct LoadedPresetNames {
    pub machine: Option<PresetDescriptor>,
    pub machine_file_present: bool,
    pub printer_model: String,
    pub machine_different: Option<String>,
    pub machine_listed: Option<Vec<String>>,
    pub process: Option<PresetDescriptor>,
    pub process_file_present: bool,
    pub process_different: Option<String>,
    /// The process file's own `different_settings_to_system`, when it carries one.
    pub process_listed: Option<Vec<String>>,
    pub embedded: Option<ProjectSettingsRaw>,
    pub direct_stl_machine: Option<ProjectSettingsRaw>,
    pub machine_default_bed_type: Option<crate::ProjectBedType>,
    /// Whether the process preset sets `curr_bed_type` (it applies after the default).
    pub process_sets_bed_type: bool,
    /// Zero-based saved-project slots in file order when the selection has holes.
    pub filament_indices: Vec<usize>,
    /// One diff string per loaded filament file, in loaded order.
    pub filament_different: Vec<String>,
    /// Config names of the non-empty `--load-filaments` files in file order
    /// (`load_filaments_set` at `OrcaSlicer.cpp:2448`).
    pub loaded_filament_names: Vec<String>,
}

impl LoadedPresetNames {
    /// The process entry of `different_settings_to_system`. Unless the last input is a
    /// BBL-family 3MF, the file's own first entry replaces the computed one
    /// (`OrcaSlicer.cpp:2348-2351,3206-3207,3371`).
    pub fn process_column(&self, cli_bbl_3mf: bool) -> Result<Option<&str>, SliceError> {
        if !cli_bbl_3mf && let Some(listed) = &self.process_listed {
            // `:2350` reads element 0 of an empty vector.
            let first = listed.first().ok_or_else(|| {
                SliceError::InvalidInput(
                    "the process file has an empty different_settings_to_system list".to_owned(),
                )
            })?;
            if !first.is_empty() {
                return Ok(Some(first));
            }
        }
        Ok(self.process_different.as_deref())
    }
}

/// Ports `OrcaSlicer.cpp:2922–3004` across all four machine/process branches.
pub(crate) fn reject_incompatible_load_settings(
    raw: &ProjectSettingsRaw,
    names: &LoadedPresetNames,
    machine_config: &ProjectSettingsRaw,
    bbl_family_3mf: bool,
    upward_printers: &[String],
) -> Result<(), SliceError> {
    let raw_upward = text_list(raw, "upward_compatible_machine");
    let upward_printers: &[String] = if upward_printers.is_empty() {
        raw_upward.as_deref().unwrap_or(&[])
    } else {
        upward_printers
    };
    let Some(machine) = &names.machine else {
        if let Some(process) = &names.process {
            let printer = if bbl_family_3mf {
                printer_system_name(raw)
            } else {
                String::new()
            };
            return if process_fits_printer(process, raw, &printer)? {
                Ok(())
            } else {
                Err(SliceError::ProcessNotCompatible)
            };
        }
        return if bbl_family_3mf {
            reject_incompatible_process(raw)
        } else {
            Ok(())
        };
    };
    let new_printer_system_name = machine.system_name();
    let machine_inherits = machine.inherits.as_deref().unwrap_or_default();
    // Direct STL has no embedded preset to enter the printer-switch path.
    if let (Some(machine_config), Some(process)) = (&names.direct_stl_machine, &names.process)
        && process.compatible_printers.is_empty()
    {
        return if machine_condition_compatible(
            &process.compatible_printers_condition,
            machine_config,
            new_printer_system_name,
        )? {
            Ok(())
        } else {
            Err(SliceError::ProcessNotCompatible)
        };
    }
    let compatible = if let Some(process) = &names.process {
        if !process.compatible_printers.is_empty() {
            matches_active_printer(
                &process.compatible_printers,
                new_printer_system_name,
                machine_inherits,
            )
        } else {
            machine_condition_compatible(
                &process.compatible_printers_condition,
                machine_config,
                new_printer_system_name,
            )?
        }
    } else if let Some(embedded) = &names.embedded {
        retained_process_compatible(
            embedded,
            machine_config,
            new_printer_system_name,
            machine_inherits,
        )?
    } else if let Some(machine_config) = &names.direct_stl_machine {
        retained_process_compatible(
            raw,
            machine_config,
            new_printer_system_name,
            machine_inherits,
        )?
    } else {
        retained_process_compatible(
            raw,
            machine_config,
            new_printer_system_name,
            machine_inherits,
        )?
    };
    if compatible {
        return Ok(());
    }
    // `OrcaSlicer.cpp:2972-2992`: machine switch accepts when no new process was
    // loaded or when `upward_compatible_printers` names the new system printer;
    // otherwise a non-empty upward list refuses with `CLI_3MF_NEW_MACHINE_NOT_SUPPORTED`.
    let current_printer_name = if bbl_family_3mf {
        raw.get("printer_settings_id")
            .and_then(scalar_text)
            .unwrap_or_default()
    } else {
        String::new()
    };
    if !machine.name.is_empty()
        && (current_printer_name.is_empty() || machine.name != current_printer_name)
    {
        if names.process.is_none() {
            return Ok(());
        }
        if !upward_printers.is_empty() {
            if upward_printers
                .iter()
                .any(|entry| entry == new_printer_system_name)
            {
                return Ok(());
            }
            return Err(SliceError::NewMachineNotSupported {
                printer_name: machine.name.clone(),
                system_name: new_printer_system_name.to_owned(),
            });
        }
        if !bbl_family_3mf {
            return Err(SliceError::NewMachineNotSupported {
                printer_name: machine.name.clone(),
                system_name: new_printer_system_name.to_owned(),
            });
        }
    }
    Err(SliceError::ProcessNotCompatible)
}

/// `OrcaSlicer.cpp:2908–2945`: translate the embedded process keys, then
/// `Preset.cpp:909–964` checks the supplied machine, not the merged project.
pub(crate) fn retained_process_compatible(
    process: &ProjectSettingsRaw,
    machine: &ProjectSettingsRaw,
    printer_name: &str,
    active_inherits: &str,
) -> Result<bool, SliceError> {
    let printers = text_list(process, "compatible_printers")
        .filter(|values| !values.is_empty())
        .or_else(|| text_list(process, "print_compatible_printers"))
        .unwrap_or_default();
    if !printers.is_empty() {
        return Ok(matches_active_printer(
            &printers,
            printer_name,
            active_inherits,
        ));
    }
    let condition = process
        .get("compatible_printers_condition")
        .and_then(scalar_text)
        .filter(|condition| !condition.is_empty())
        .or_else(|| {
            process
                .get("compatible_machine_expression_group")
                .and_then(|group| group.element(0))
                .and_then(scalar_text)
        })
        .unwrap_or_default();
    machine_condition_compatible(&condition, machine, printer_name)
}

pub(crate) fn process_fits_printer(
    process: &PresetDescriptor,
    raw: &ProjectSettingsRaw,
    printer: &str,
) -> Result<bool, SliceError> {
    if process.compatible_printers.is_empty() {
        machine_condition_compatible(&process.compatible_printers_condition, raw, printer)
    } else {
        let active_inherits = raw
            .get("inherits")
            .and_then(scalar_text)
            .unwrap_or_default();
        Ok(matches_active_printer(
            &process.compatible_printers,
            printer,
            &active_inherits,
        ))
    }
}

/// `Preset.cpp:968–971`: the active printer matches by its preset name or its
/// `inherits()` text (empty for a raw config without `inherits`).
fn matches_active_printer(printers: &[String], printer_name: &str, active_inherits: &str) -> bool {
    printer_name.is_empty()
        || printers
            .iter()
            .any(|entry| entry == printer_name || entry == active_inherits)
}

fn machine_condition_compatible(
    condition: &str,
    machine: &ProjectSettingsRaw,
    printer_name: &str,
) -> Result<bool, SliceError> {
    if condition.is_empty() {
        return Ok(true);
    }
    use super::gcode_emit::{
        expression::evaluate_condition,
        value::{Config, Value},
    };
    use crate::OptionValueKind;
    let machine =
        crate::options::json_deserialize::deserialize_preset_config::<ProjectSettingsRaw>(
            machine.clone().into_object(),
        )
        .map_err(SliceError::InvalidInput)?;
    let mut config = Config::default();
    for (key, value) in machine.entries() {
        let Some(definition) = crate::option_definition(key) else {
            continue;
        };
        let value = match definition.kind {
            OptionValueKind::String | OptionValueKind::Enum => {
                scalar_text(value).map(Value::String)
            }
            OptionValueKind::Strings | OptionValueKind::Enums | OptionValueKind::EnumsNullable => {
                list_texts(value)
                    .map(|values| Value::List(values.into_iter().map(Value::String).collect()))
            }
            _ => value.token().and_then(|token| {
                Config::from_block(format!("; {key} = {token}\n").as_bytes())
                    .get(key)
                    .cloned()
            }),
        };
        if let Some(value) = value {
            config.insert(key, value);
        }
    }
    config.insert("printer_preset", Value::String(printer_name.to_owned()));
    if let Some(nozzles) = machine.get("nozzle_diameter") {
        config.insert("num_extruders", Value::Integer(nozzles.len() as i64));
    }
    // Preset.cpp:929–937 accepts a malformed compatibility expression.
    Ok(evaluate_condition(condition, &config, &mut 0).unwrap_or(true))
}

/// The printer's system name: the printer slot of `inherits_group` — the
/// last element of `[process, filaments…, printer]` (`OrcaSlicer.cpp:1741-1753`)
/// — falling back to `printer_settings_id` when the slot or the whole
/// group is absent or empty.
fn printer_system_name(raw: &ProjectSettingsRaw) -> String {
    let system = crate::profiles::SystemNames::from_raw(raw)
        .map(|inherited| inherited.printer_system().to_owned())
        .unwrap_or_default();
    if system.is_empty() {
        raw.get("printer_settings_id")
            .and_then(scalar_text)
            .unwrap_or_default()
    } else {
        system
    }
}

fn text_list(raw: &ProjectSettingsRaw, key: &str) -> Option<Vec<String>> {
    raw.get(key).and_then(list_texts)
}

/// Normalized `Strings` values are `List`s of text slots; a scalar text
/// kept by the raw view reads as its single element.
fn list_texts(value: &RawConfigValue) -> Option<Vec<String>> {
    match value {
        RawConfigValue::List(values) => Some(
            values
                .iter()
                .map(|item| match item {
                    RawConfigValue::Text(text) => text.clone(),
                    _ => String::new(),
                })
                .collect(),
        ),
        RawConfigValue::Text(text) => Some(vec![text.clone()]),
        _ => None,
    }
}

fn scalar_text(value: &RawConfigValue) -> Option<String> {
    match value {
        RawConfigValue::Text(text) => Some(text.clone()),
        RawConfigValue::List(values) => match values.as_slice() {
            [RawConfigValue::Text(text)] => Some(text.clone()),
            _ => None,
        },
        _ => None,
    }
}
