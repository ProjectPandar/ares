//! The compatibility decisions: `Preset.cpp:771-851` and the Orca Filament
//! Library exclusions (`Preset.cpp:3705-3736`).

use std::collections::{BTreeMap, BTreeSet};

use super::{CompatibilityDiagnostic, ORCA_FILAMENT_LIBRARY, invalid};
use crate::SliceError;
use crate::profiles::catalog::Catalog;
use crate::profiles::fragment::ProfileKind;
use crate::profiles::fragment::metadata::parse_values;
use crate::project::raw_settings::RawConfigValue;
use crate::project_slice::gcode_emit::{
    expression::evaluate,
    value::{Config, Value},
};

/// The printer at `position` as the active printer of a compatibility check.
pub(super) fn active_printer(
    catalog: &Catalog,
    position: usize,
) -> Result<ActivePrinter, SliceError> {
    let name = catalog.document(position).name.clone();
    let mut config = expression_config(catalog, position)?;
    // Preset.cpp:843-850: printer_preset plus the extruder count derived from
    // the active printer's own merged nozzle_diameter list.
    config.insert("printer_preset", Value::String(name.clone()));
    if let Some(Value::List(diameters)) = config.get("nozzle_diameter") {
        config.insert("num_extruders", Value::Integer(diameters.len() as i64));
    }
    Ok(ActivePrinter {
        name,
        is_system: !catalog.is_user_scope(position) && !catalog.is_default(position),
        // PresetBundle.cpp:8769 loads vendor presets with `load_inherits_to_config = false`,
        // so a system preset's `inherits` option is empty (`Preset::inherits`, Preset.hpp:358).
        inherits: catalog
            .is_user_scope(position)
            .then(|| catalog.leaf_inherits(position))
            .flatten(),
        config,
    })
}

pub(super) struct ActivePrinter {
    name: String,
    is_system: bool,
    /// The active printer preset's own `inherits` config value
    /// (`Preset::inherits` reads the stored option, `Preset.hpp:320-321`).
    inherits: Option<String>,
    config: Config,
}

pub(in crate::profiles) struct PrinterRule<'a> {
    pub name: &'a str,
    pub is_system: bool,
    pub inherits: Option<&'a str>,
    pub config: &'a Config,
}

/// `Preset.cpp:920-952` (v2.5.5): the compatible-printer list or condition rule, shared by
/// catalog filtering and project preset loading. An error in the condition is for the caller,
/// for whom the preset stays compatible.
pub(in crate::profiles) fn printer_rule_matches(
    condition: &str,
    compatible_printers: Option<&[String]>,
    printer: &PrinterRule<'_>,
    candidate_is_default: bool,
) -> Result<bool, String> {
    let has_list = compatible_printers.is_some_and(|values| !values.is_empty());
    if !has_list && !condition.is_empty() {
        return evaluate(condition, printer.config, &mut 0).map(|value| value.as_bool());
    }
    Ok(candidate_is_default
        || printer.name.is_empty()
        || !has_list
        || compatible_printers.is_some_and(|values| {
            values.iter().any(|value| value == printer.name)
                || (!printer.is_system
                    && printer
                        .inherits
                        .is_some_and(|parent| values.iter().any(|value| value == parent)))
        }))
}

pub(in crate::profiles) fn raw_expression_config(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Config {
    let mut config = Config::default();
    for (key, value) in raw.entries() {
        if let Some(value) = expression_value(key, value) {
            config.insert(key.clone(), value);
        }
    }
    config
}

pub(super) struct ActivePrint {
    pub(super) name: String,
    pub(super) config: Config,
}

pub(super) struct Candidate {
    kind: ProfileKind,
    position: usize,
    pub(super) name: String,
    vendor: String,
    /// `PresetBundle.cpp:4943-4944,5086-5101`: explicit `alias` field, else
    /// the bare preset name trimmed before the first `@`.
    pub(super) alias: String,
    compatible: crate::profiles::fragment::metadata::ProfileConfigMetadataPatch,
}

impl Candidate {
    /// The candidate's merged `compatible_printers` list (`Preset.cpp:771-851`).
    pub(in crate::profiles) fn compatible_printers(&self) -> Option<&[String]> {
        self.compatible.compatible_printers.as_deref()
    }

    pub(super) fn load(catalog: &Catalog, position: usize) -> Result<Self, SliceError> {
        let mut compatible =
            crate::profiles::fragment::metadata::ProfileConfigMetadataPatch::default();
        let mut leaf = None;
        let mut alias = None;
        for member in catalog.chain_positions(position)? {
            let document = catalog.document(member);
            let parsed =
                parse_values(RawConfigValue::Object(document.values())).map_err(|error| {
                    invalid(format!(
                        "profile '{}' metadata is invalid: {error}",
                        document.name
                    ))
                })?;
            compatible.overlay_compatibility(&parsed.config);
            // The alias option follows the merged config, not only the leaf.
            if let Some(value) = document
                .fields
                .get("alias")
                .and_then(raw_text)
                .filter(|value| !value.is_empty())
            {
                alias = Some(value.to_owned());
            }
            leaf = Some((member, parsed));
        }
        let (member, parsed) = leaf.expect("chain always ends with its selected record");
        let alias = alias.or_else(|| {
            let bare = parsed
                .preset
                .name
                .rsplit('/')
                .next()
                .unwrap_or(&parsed.preset.name);
            let derived = bare.split('@').next().unwrap_or(bare).trim_end();
            Some(if derived.is_empty() {
                bare.to_owned()
            } else {
                derived.to_owned()
            })
        });
        Ok(Self {
            kind: parsed.preset.kind,
            position,
            name: parsed.preset.name.clone(),
            vendor: catalog.vendor_name(member).to_owned(),
            alias: alias.unwrap_or_default(),
            compatible,
        })
    }
}

/// `Preset.cpp:3705-3736`: Orca Filament Library presets with an empty
/// `compatible_printers` list are excluded from the printers claimed by a
/// same-alias preset in a concrete vendor.
pub(in crate::profiles) fn library_exclusions(
    catalog: &Catalog,
) -> BTreeMap<usize, BTreeSet<String>> {
    let mut by_alias: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for &position in catalog.selectable_positions(ProfileKind::Filament) {
        let Ok(candidate) = Candidate::load(catalog, position) else {
            continue;
        };
        if candidate.vendor == ORCA_FILAMENT_LIBRARY
            && candidate
                .compatible
                .compatible_printers
                .as_ref()
                .is_none_or(|values| values.is_empty())
        {
            by_alias
                .entry(candidate.alias.clone())
                .or_default()
                .push(position);
        }
    }
    let mut excluded: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for &position in catalog.selectable_positions(ProfileKind::Filament) {
        let Ok(candidate) = Candidate::load(catalog, position) else {
            continue;
        };
        if candidate.vendor == ORCA_FILAMENT_LIBRARY {
            continue;
        }
        let Some(printers) = candidate
            .compatible
            .compatible_printers
            .as_ref()
            .filter(|values| !values.is_empty())
        else {
            continue;
        };
        if let Some(targets) = by_alias.get(&candidate.alias) {
            for target in targets {
                excluded
                    .entry(*target)
                    .or_default()
                    .extend(printers.iter().cloned());
            }
        }
    }
    excluded
}

/// `Preset::is_compatible_with_printer` (`Preset.cpp:936-957`) over resolved configs.
pub(in crate::profiles) fn config_compatible_with_printer(
    candidate: &crate::profiles::project_selection::PresetConfig,
    printer_name: &str,
    printer_config: &crate::profiles::project_selection::PresetConfig,
    printer_system: bool,
    printer_inherits: Option<&str>,
) -> bool {
    let list = match candidate.0.get("compatible_printers") {
        Some(RawConfigValue::List(items)) => items
            .iter()
            .filter_map(RawConfigValue::token)
            .collect::<Vec<_>>(),
        Some(value) => value.token().map(|text| vec![text]).unwrap_or_default(),
        None => Vec::new(),
    };
    let condition = candidate
        .0
        .get("compatible_printers_condition")
        .and_then(RawConfigValue::token)
        .unwrap_or_default();
    let raw = raw_expression_config(&printer_config.0);
    let rule = PrinterRule {
        name: printer_name,
        is_system: printer_system,
        inherits: printer_inherits,
        config: &raw,
    };
    let list = (!list.is_empty()).then_some(list.as_slice());
    printer_rule_matches(&condition, list, &rule, false).unwrap_or(true)
}

/// `Preset.cpp:809-840` `is_compatible_with_printer`.
pub(super) fn compatible_with_printer(
    candidate: &Candidate,
    printer: &ActivePrinter,
    excluded: &BTreeMap<usize, BTreeSet<String>>,
    diagnostics: &mut Vec<CompatibilityDiagnostic>,
) -> bool {
    // Preset.cpp:814-821: filament-library exclusions check the active
    // printer's name and its immediate inherits parent.
    if candidate.kind == ProfileKind::Filament
        && candidate.vendor == ORCA_FILAMENT_LIBRARY
        && let Some(printers) = excluded.get(&candidate.position)
    {
        let parent = printer.inherits.as_deref();
        if printers.contains(&printer.name)
            || parent.is_some_and(|parent| printers.contains(parent))
        {
            return false;
        }
    }
    printer_rule_matches(
        candidate
            .compatible
            .compatible_printers_condition
            .as_deref()
            .unwrap_or_default(),
        candidate.compatible.compatible_printers.as_deref(),
        &PrinterRule {
            name: &printer.name,
            is_system: printer.is_system,
            inherits: printer.inherits.as_deref(),
            config: &printer.config,
        },
        false,
    )
    .unwrap_or_else(|message| {
        diagnostics.push(CompatibilityDiagnostic {
            kind: kind_name(candidate.kind),
            name: candidate.name.clone(),
            message,
        });
        true
    })
}

/// `Preset.cpp:771-792` `is_compatible_with_print`; skipped without an active
/// process (`Preset.cpp:3364-3365`).
pub(super) fn compatible_with_print(
    candidate: &Candidate,
    process: Option<&ActivePrint>,
    diagnostics: &mut Vec<CompatibilityDiagnostic>,
) -> bool {
    let Some(process) = process else {
        return true;
    };
    let compatible_prints = candidate.compatible.compatible_prints.as_ref();
    let has_list = compatible_prints.is_some_and(|values| !values.is_empty());
    let condition = candidate
        .compatible
        .compatible_prints_condition
        .as_deref()
        .unwrap_or_default();
    if !has_list && !condition.is_empty() {
        return match evaluate(condition, &process.config, &mut 0) {
            Ok(value) => value.as_bool(),
            Err(message) => {
                diagnostics.push(CompatibilityDiagnostic {
                    kind: kind_name(candidate.kind),
                    name: candidate.name.clone(),
                    message,
                });
                true
            }
        };
    }
    !has_list
        || compatible_prints.is_some_and(|values| values.iter().any(|value| value == &process.name))
}

const fn kind_name(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Process => "process",
        ProfileKind::Filament => "filament",
        ProfileKind::Machine => "machine",
    }
}

/// The active preset's merged fields as an expression `Config`.
/// `Preset::config` starts from the default preset (`PresetBundle.cpp:4885-4927`),
/// so a key no chain member sets evaluates to its registered default.
pub(super) fn expression_config(catalog: &Catalog, position: usize) -> Result<Config, SliceError> {
    let kind = ProfileKind::parse(&catalog.document(position).kind)?;
    let mut config = Config::default();
    for (key, value) in crate::profiles::project_refresh::default_preset_fields_ref(kind)? {
        if let Some(value) = expression_value(key, value) {
            config.insert(key.clone(), value);
        }
    }
    for member in catalog.chain_positions(position)? {
        for (key, value) in catalog.document(member).values() {
            if let Some(value) = expression_value(&key, &value) {
                config.insert(key, value);
            }
        }
    }
    Ok(config)
}

fn expression_value(key: &str, value: &RawConfigValue) -> Option<Value> {
    let kind = crate::option_definition(key).map(|definition| definition.kind);
    if matches!(kind, Some(crate::OptionValueKind::Bool)) {
        return bool_option_value(value).map(Value::Bool);
    }
    match value {
        RawConfigValue::Text(text) => Some(Value::String(text.clone())),
        RawConfigValue::Number(number) => number
            .as_i64()
            .map(Value::Integer)
            .or_else(|| number.as_f64().map(Value::Number)),
        RawConfigValue::Flag(flag) => Some(Value::OptionBool(*flag)),
        RawConfigValue::List(values) => Some(Value::List(
            values
                .iter()
                .filter_map(|value| expression_value(key, value))
                .collect(),
        )),
        RawConfigValue::Object(_) | RawConfigValue::Null => None,
    }
}

/// `ConfigOptionBool::deserialize` (`Config.hpp:1927-1950`): the first comma
/// item, trimmed; `"1"` is true and `"0"` is false, anything else leaves the
/// option at its default.
fn bool_option_value(value: &RawConfigValue) -> Option<bool> {
    let first = match value {
        RawConfigValue::Text(text) => text.split(',').next()?.trim(),
        RawConfigValue::List(values) => match values.first()? {
            RawConfigValue::Text(text) => text.split(',').next()?.trim(),
            _ => return None,
        },
        _ => return None,
    };
    match first {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn raw_text(value: &RawConfigValue) -> Option<&str> {
    match value {
        RawConfigValue::Text(text) => Some(text),
        _ => None,
    }
}

#[cfg(test)]
mod opened_compatibility_tests {
    use super::*;
    use crate::profiles::project_selection::PresetConfig;

    fn filament(list: &[&str], condition: &str) -> PresetConfig {
        let mut config = PresetConfig::defaults(ProfileKind::Filament).unwrap();
        config.0.insert(
            "compatible_printers".to_owned(),
            RawConfigValue::List(
                list.iter()
                    .map(|v| RawConfigValue::Text((*v).to_owned()))
                    .collect(),
            ),
        );
        if !condition.is_empty() {
            config.0.insert(
                "compatible_printers_condition".to_owned(),
                RawConfigValue::Text(condition.to_owned()),
            );
        }
        config
    }

    fn printer(model: &str) -> PresetConfig {
        let mut config = PresetConfig::defaults(ProfileKind::Machine).unwrap();
        config.0.insert(
            "printer_model".to_owned(),
            RawConfigValue::Text(model.to_owned()),
        );
        config
    }

    #[test]
    fn own_printer_with_parent_in_list_is_compatible() {
        assert!(config_compatible_with_printer(
            &filament(&["Bambu Lab X1 Carbon 0.4 nozzle"], ""),
            "My X1C",
            &printer("Bambu Lab X1 Carbon"),
            false,
            Some("Bambu Lab X1 Carbon 0.4 nozzle"),
        ));
    }

    #[test]
    fn own_printer_without_parent_is_not_compatible() {
        assert!(!config_compatible_with_printer(
            &filament(&["Bambu Lab X1 Carbon 0.4 nozzle"], ""),
            "My Printer",
            &printer("My Model"),
            false,
            None,
        ));
    }

    #[test]
    fn condition_stands_in_for_an_empty_list() {
        assert!(config_compatible_with_printer(
            &filament(&[], "printer_model == \"Model\""),
            "Printer",
            &printer("Model"),
            true,
            None,
        ));
    }

    #[test]
    fn uninstalled_name_is_not_compatible() {
        assert!(!config_compatible_with_printer(
            &filament(&["Missing Printer"], ""),
            "Other Printer",
            &printer("Model"),
            true,
            None,
        ));
    }
}
