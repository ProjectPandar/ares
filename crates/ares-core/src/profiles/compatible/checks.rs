//! The compatibility decisions: `Preset.cpp:771-851` and the Orca Filament
//! Library exclusions (`Preset.cpp:3705-3736`).

use std::collections::{BTreeMap, BTreeSet};

use super::{CompatibilityDiagnostic, ORCA_FILAMENT_LIBRARY};
use crate::SliceError;
use crate::profiles::catalog::Catalog;
use crate::profiles::fragment::ProfileKind;
use crate::profiles::fragment::metadata::{ParsedMetadata, parse_values};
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
        inherits: catalog.leaf_inherits(position),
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

pub(super) struct ActivePrint {
    pub(super) name: String,
    pub(super) config: Config,
}

pub(in crate::profiles) struct Candidate {
    pub(super) kind: ProfileKind,
    pub(super) position: usize,
    pub(super) name: String,
    vendor: String,
    /// `PresetBundle.cpp:4943-4944,5086-5101`: explicit `alias` field, else
    /// the bare preset name trimmed before the first `@`.
    pub(super) alias: String,
    compatible: crate::profiles::fragment::metadata::ProfileConfigMetadataPatch,
    pub(super) filament_type: String,
}

impl Candidate {
    pub(super) fn load(catalog: &Catalog, position: usize) -> Result<&Self, SliceError> {
        catalog.cached_candidate(position)
    }

    pub(in crate::profiles) fn load_uncached(
        catalog: &Catalog,
        position: usize,
    ) -> Result<Self, SliceError> {
        let mut compatible =
            crate::profiles::fragment::metadata::ProfileConfigMetadataPatch::default();
        let mut leaf = None;
        let mut alias = None;
        let mut filament_type: Option<Value> = None;
        for member in catalog.chain_positions(position)? {
            let parsed = catalog.cached_metadata(member)?;
            compatible.overlay_compatibility(&parsed.config);
            let document = catalog.document(member);
            if let Some(raw) = document.fields.get("filament_type")
                && let Some(value) = expression_value(raw)
            {
                filament_type = Some(value);
            }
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
        let filament_type = match filament_type.as_ref() {
            Some(value) => texts(Some(value))
                .into_iter()
                .next()
                .unwrap_or_else(|| "PLA".to_owned()),
            None => "PLA".to_owned(),
        };
        Ok(Self {
            kind: parsed.preset.kind,
            position,
            name: parsed.preset.name.clone(),
            vendor: catalog.vendor_name(member).to_owned(),
            alias: alias.unwrap_or_default(),
            compatible,
            filament_type,
        })
    }
}

pub(in crate::profiles) fn metadata_patch(
    catalog: &Catalog,
    position: usize,
) -> Result<ParsedMetadata, SliceError> {
    let document = catalog.document(position);
    let mut map = BTreeMap::new();
    for key in [
        "from",
        "version",
        "setting_id",
        "description",
        "url",
        "renamed_from",
        "filament_id",
        "compatible_printers",
        "compatible_printers_condition",
        "compatible_prints",
        "compatible_prints_condition",
    ] {
        if let Some(value) = document.fields.get(key) {
            map.insert(key.to_owned(), value.clone());
        }
    }
    map.insert(
        "type".to_owned(),
        RawConfigValue::Text(document.kind.clone()),
    );
    map.insert(
        "name".to_owned(),
        RawConfigValue::Text(document.name.clone()),
    );
    if let Some(inherits) = &document.inherits {
        map.insert(
            "inherits".to_owned(),
            RawConfigValue::Text(inherits.clone()),
        );
    }
    if let Some(instantiation) = &document.instantiation {
        map.insert(
            "instantiation".to_owned(),
            RawConfigValue::Text(instantiation.clone()),
        );
    }
    parse_values(RawConfigValue::Object(map))
}
/// `Preset.cpp:3705-3736`: Orca Filament Library presets with an empty
/// `compatible_printers` list are excluded from the printers claimed by a
/// same-alias preset in a concrete vendor.
pub(super) fn library_exclusions(
    catalog: &Catalog,
) -> Result<&BTreeMap<usize, BTreeSet<String>>, SliceError> {
    catalog.cached_library_exclusions()
}

pub(in crate::profiles) fn library_exclusions_uncached(
    catalog: &Catalog,
) -> Result<BTreeMap<usize, BTreeSet<String>>, SliceError> {
    let mut by_alias: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for position in catalog.selectable_positions(ProfileKind::Filament) {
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
    for position in catalog.selectable_positions(ProfileKind::Filament) {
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
    Ok(excluded)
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
    let compatible_printers = candidate.compatible.compatible_printers.as_ref();
    let has_list = compatible_printers.is_some_and(|values| !values.is_empty());
    let condition = candidate
        .compatible
        .compatible_printers_condition
        .as_deref()
        .unwrap_or_default();
    if !has_list && !condition.is_empty() {
        // Preset.cpp:830-836: a parse/eval error keeps the preset compatible.
        return match evaluate(condition, &printer.config, &mut 0) {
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
    // Preset.cpp:837-840: catalog presets are never collection defaults and
    // the active printer name is never empty, so the upstream
    // `is_default || name.empty()` cases cannot fire here. Non-system active
    // printers also match against their immediate parent (`:799-806`).
    !has_list
        || compatible_printers.is_some_and(|values| {
            values.iter().any(|value| value == &printer.name)
                || (!printer.is_system
                    && printer
                        .inherits
                        .as_deref()
                        .is_some_and(|parent| values.iter().any(|value| value == parent)))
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
pub(super) fn expression_config(catalog: &Catalog, position: usize) -> Result<Config, SliceError> {
    expression_config_uncached(catalog, position)
}

pub(in crate::profiles) fn expression_config_uncached(
    catalog: &Catalog,
    position: usize,
) -> Result<Config, SliceError> {
    let mut config = Config::default();
    for member in catalog.chain_positions(position)? {
        let document = catalog.document(member);
        for (key, value) in &document.fields {
            if let Some(value) = expression_value(value) {
                config.insert(key.clone(), value);
            }
        }
        config.insert("type".to_owned(), Value::String(document.kind.clone()));
        config.insert("name".to_owned(), Value::String(document.name.clone()));
        if let Some(inherits) = &document.inherits {
            config.insert("inherits".to_owned(), Value::String(inherits.clone()));
        }
        if let Some(instantiation) = &document.instantiation {
            config.insert(
                "instantiation".to_owned(),
                Value::String(instantiation.clone()),
            );
        }
    }
    Ok(config)
}

pub(super) fn expression_value(value: &RawConfigValue) -> Option<Value> {
    match value {
        RawConfigValue::Text(text) => Some(Value::String(text.clone())),
        RawConfigValue::Number(number) => number
            .as_i64()
            .map(Value::Integer)
            .or_else(|| number.as_f64().map(Value::Number)),
        RawConfigValue::Flag(flag) => Some(Value::OptionBool(*flag)),
        RawConfigValue::List(values) => Some(Value::List(
            values.iter().filter_map(expression_value).collect(),
        )),
        RawConfigValue::Object(_) | RawConfigValue::Null => None,
    }
}

fn raw_text(value: &RawConfigValue) -> Option<&str> {
    match value {
        RawConfigValue::Text(text) => Some(text),
        _ => None,
    }
}

pub(super) fn texts(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::List(values)) => values.iter().flat_map(|value| texts(Some(value))).collect(),
        Some(Value::String(text)) => vec![text.clone()],
        _ => Vec::new(),
    }
}
