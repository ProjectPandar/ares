//! User option overrides for project re-slice (M854).
//!
//! Mirrors the upstream GUI edit flow (`slic3r/GUI/GUI.cpp:113
//! change_opt_value` → `libslic3r/Config.cpp:573-620
//! ConfigBase::set_deserialize`): callers pass `{key: string|string[]}` in
//! the same serialized shape as `Metadata/project_settings.config`; each
//! entry is validated at this public boundary (unknown key, malformed
//! token, out-of-range numeric value) and then applied as last-write-wins
//! on the project-settings layer.

mod apply;
mod cli;
pub(crate) mod dirty_columns;

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::{
    model_config_deserialize::{WireValue, decode_wire},
    registry::{OptionValueKind, option_definition, option_metadata},
    typed_legacy::transform_obsolete,
};
use crate::{SliceError, project::raw_settings::RawConfigValue};

/// Boundary-validated `{key: serialized value}` map. `Default`/empty is a
/// no-op: slicing with no overrides is byte-identical to the unedited
/// project.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigOverrides {
    /// Per-key element tokens in the document's array-of-strings shape.
    /// Scalar options carry exactly one token; vector options carry one
    /// token per element.
    values: BTreeMap<String, OverrideValue>,
    pub(crate) cli_filament_maps: Option<(bool, CliFilamentMaps)>,
    pub(crate) cli_print_options: bool,
    /// Entries supplied through the generic CLI print-option adapter.
    cli_print_option_keys: BTreeSet<String>,
    /// `OrcaSlicer.cpp:4246`: the technology state written after the CLI values are recorded.
    printer_technology_state: Option<u8>,
    pub(crate) preset_bundle_error: Option<String>,
    pub(crate) preset_bundle_available: bool,
    /// Edits of a named preset applied to its resolved config before slots compose.
    preset_edits: Vec<PresetEdit>,
}

/// One named preset's draft edits (`PresetBundle::full_fff_config` uses the edited copy per slot).
#[derive(Clone, Debug, PartialEq)]
pub struct PresetEdit {
    pub kind: crate::ProfileKind,
    pub name: String,
    pub overrides: ConfigOverrides,
}

impl Default for ConfigOverrides {
    fn default() -> Self {
        Self::empty()
    }
}

/// Explicit filament map arguments for the Orca-compatible CLI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CliFilamentMaps {
    pub extruders: Option<Vec<i32>>,
    pub nozzles: Option<Vec<i32>>,
    pub volumes: Option<Vec<i32>>,
}

#[derive(Clone, Debug, PartialEq)]
struct OverrideValue {
    tokens: Vec<String>,
    cli_numbers: Vec<f64>,
    /// Deferred CLI setup-validation failure (exit 254 via validate_cli_config).
    cli_error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OverrideEntry {
    Text(String),
    Null,
    List(Vec<Option<String>>),
}

impl ConfigOverrides {
    /// An empty override set; slicing through it is byte-identical to the
    /// unedited project.
    pub(crate) const fn empty() -> Self {
        Self {
            values: BTreeMap::new(),
            cli_filament_maps: None,
            cli_print_options: false,
            cli_print_option_keys: BTreeSet::new(),
            printer_technology_state: None,
            preset_bundle_error: None,
            preset_bundle_available: true,
            preset_edits: Vec::new(),
        }
    }

    /// Parses the overrides JSON object and validates every entry.
    /// Values are strings or arrays of strings, matching
    /// `project_settings.config` (`ConfigBase::set_deserialize` serialized
    /// tokens).
    pub fn from_json(json: &[u8]) -> Result<Self, SliceError> {
        Self::from_entries(cli::parse_entries(json)?, false)
    }

    fn from_entries(
        entries: BTreeMap<String, OverrideEntry>,
        defer_strings: bool,
    ) -> Result<Self, SliceError> {
        let mut values = BTreeMap::new();
        for (key, entry) in entries {
            let tokens = match entry {
                OverrideEntry::Text(text) => vec![text],
                OverrideEntry::Null => vec!["nil".to_owned()],
                OverrideEntry::List(items) => items
                    .into_iter()
                    .map(|item| item.unwrap_or_else(|| "nil".to_owned()))
                    .collect(),
            };
            values.insert(key.clone(), validate_entry(&key, tokens, defer_strings)?);
        }
        Ok(Self {
            values,
            ..Self::empty()
        })
    }

    /// The scalar override token of `key`, if present.
    pub(crate) fn scalar(&self, key: &str) -> Option<&str> {
        self.values
            .get(key)
            .and_then(|value| value.tokens.first())
            .map(String::as_str)
    }

    /// Attach named preset edits for the profile composition; they do not enter
    /// the project-settings overrides themselves.
    pub fn with_preset_edits(mut self, edits: Vec<PresetEdit>) -> Self {
        self.preset_edits = edits;
        self
    }

    pub(crate) fn preset_edits(&self) -> &[PresetEdit] {
        &self.preset_edits
    }

    /// Decodes direct print options for subsequent [`Self::validate_cli_config`] validation.
    pub fn from_cli_json(json: &[u8]) -> Result<Self, SliceError> {
        let mut overrides = Self::from_entries(cli::parse_entries(json)?, true)?;
        overrides.cli_print_options = true;
        overrides.cli_print_option_keys = overrides.values.keys().cloned().collect();
        Ok(overrides)
    }

    pub fn has_override(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    pub fn set_preset_bundle_error(&mut self, error: Option<String>) {
        self.preset_bundle_error = error;
    }

    pub fn preset_bundle_error(&self) -> Option<&str> {
        self.preset_bundle_error.as_deref()
    }

    /// `OrcaSlicer.cpp:4035-4036,4246`: the input-loading technology state (`0` FFF, `1` SLA)
    /// written into the print config after `:4157-4223` recorded the changed CLI values, so it
    /// is not one of them.
    pub fn with_printer_technology(mut self, technology: u8) -> Self {
        self.printer_technology_state = Some(technology);
        self
    }

    /// `OrcaSlicer.cpp:8230,8244–8248` checks CLI values before loading input.
    pub fn validate_cli_config(&self) -> Result<(), SliceError> {
        let mut errors: BTreeMap<String, String> = self
            .values
            .iter()
            .filter_map(|(key, value)| {
                cli::threshold_error(key, &value.cli_numbers).map(|message| (key.clone(), message))
            })
            .collect();
        let raw = self
            .values
            .iter()
            .map(|(key, value)| {
                let raw_value = if value.tokens.len() == 1 {
                    RawConfigValue::Text(value.tokens[0].clone())
                } else {
                    RawConfigValue::List(
                        value
                            .tokens
                            .iter()
                            .map(|token| RawConfigValue::Text(token.clone()))
                            .collect(),
                    )
                };
                (key.clone(), raw_value)
            })
            .collect();
        super::validation::collect_cli_validation_errors(&raw, &mut errors)?;
        super::validation::loaded::collect_range_errors(&raw, &mut errors)?;
        super::validation::collect_cli_mixed_errors(&raw, &mut errors);
        for (key, value) in &self.values {
            if let Some(reason) = &value.cli_error {
                errors.entry(key.clone()).or_insert_with(|| reason.clone());
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(SliceError::InvalidInput(
                errors
                    .into_iter()
                    .map(|(key, message)| format!("{key}: {message}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ))
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.values.is_empty() && self.printer_technology_state.is_none()
    }

    pub(crate) fn contains_key(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    pub(crate) fn tokens(&self, key: &str) -> Option<&[String]> {
        self.values.get(key).map(|value| value.tokens.as_slice())
    }

    /// Upstream `DynamicConfig::read_cli` (`Config.cpp:1873-1918`) stores
    /// vector, `coBool` and `coString` values without `handle_legacy`.
    pub(crate) fn cli_print_option_skips_legacy(&self, key: &str) -> bool {
        self.cli_print_option_keys.contains(key)
            && option_definition(key).is_some_and(|definition| {
                matches!(
                    definition.kind,
                    OptionValueKind::Bool | OptionValueKind::String
                ) || super::json_deserialize::is_vector(definition.kind)
            })
    }
}

/// Validates one `{key: tokens}` entry and returns the per-element tokens
/// to store (`Config.cpp set_deserialize` error ordering: unknown key →
/// malformed token → out-of-range value → typed deserialize failure).
fn validate_entry(
    key: &str,
    items: Vec<String>,
    defer_strings: bool,
) -> Result<OverrideValue, SliceError> {
    // `transform_obsolete` mirrors the obsolete-key handling the document
    // deserializer applies; overrides must name live option keys.
    let Some(definition) = option_definition(key) else {
        if transform_obsolete(key).is_some() {
            return Err(invalid(key, "obsolete Orca option key"));
        }
        return Err(invalid(key, "unknown Orca option key"));
    };

    // A plain string for a vector kind is the upstream `serialize()` comma
    // token and is decoded with `wire::decode` (which splits on `,` / `#`).
    // Array items are already per-element tokens.
    // `Config.cpp:1907-1909`: CLI scalar coString operands stay as supplied.
    let cli_raw_string = defer_strings && definition.kind == OptionValueKind::String;
    let decoded = if cli_raw_string {
        WireValue::Scalar(items[0].clone())
    } else if items.len() == 1 {
        match decode_wire(definition.kind, &items[0]) {
            Ok(decoded) => decoded,
            // Config.cpp:1893-1896: defer CLI coStrings failures to validate_cli_config (exit 254).
            Err(reason) if defer_strings && definition.kind == OptionValueKind::Strings => {
                return Ok(OverrideValue {
                    tokens: items,
                    cli_numbers: Vec::new(),
                    cli_error: Some(reason),
                });
            }
            Err(reason) => return Err(invalid(key, &reason)),
        }
    } else {
        if is_scalar(definition.kind) {
            return Err(invalid(key, "scalar option expects a single value"));
        }
        WireValue::Sequence(items)
    };
    let cli_numbers = validate_numeric_range(key, definition.kind, &decoded)?;

    // Reject values the typed field cannot deserialize; registry-only keys
    // pass lexical validation without re-decoding wire escapes/delimiters.
    if !cli_raw_string {
        crate::options::model_config_deserialize::validate_decoded_model_config_value(
            key, &decoded,
        )?;
    }
    let tokens = match decoded {
        WireValue::Scalar(value) => vec![value],
        WireValue::Sequence(values) => values,
    };
    Ok(OverrideValue {
        tokens,
        cli_numbers,
        cli_error: None,
    })
}

fn validate_numeric_range(
    key: &str,
    kind: OptionValueKind,
    decoded: &WireValue,
) -> Result<Vec<f64>, SliceError> {
    let numeric = matches!(
        kind,
        OptionValueKind::Float
            | OptionValueKind::FloatOrPercent
            | OptionValueKind::Percent
            | OptionValueKind::Int
            | OptionValueKind::Floats
            | OptionValueKind::FloatsNullable
            | OptionValueKind::Percents
            | OptionValueKind::PercentsNullable
            | OptionValueKind::Ints
            | OptionValueKind::IntsNullable
    );
    if !numeric {
        return Ok(Vec::new());
    }
    let Some(metadata) = option_metadata(key) else {
        return Ok(Vec::new());
    };
    let retain_cli_numbers = matches!(
        key,
        "filament_diameter"
            | "filament_flow_ratio"
            | "layer_height"
            | "initial_layer_print_height"
            | "bridge_flow"
            | "internal_bridge_flow"
            | "extruder_clearance_radius"
            | "extruder_clearance_height_to_rod"
            | "extruder_clearance_height_to_lid"
            | "nozzle_height"
            | "skirt_height"
    );
    let mut cli_numbers = Vec::new();
    let raw_tokens: Vec<&str> = match decoded {
        WireValue::Scalar(value) => vec![value.as_str()],
        WireValue::Sequence(values) => values.iter().map(String::as_str).collect(),
    };
    for token in raw_tokens {
        // FloatOrPercent tokens may carry a trailing `%`; strip it for the
        // numeric bound check (upstream validates the stored double).
        let number = token.trim().trim_end_matches('%');
        if number == "nil" {
            if !metadata.nullable {
                return Err(invalid(key, "nil value for non-nullable option"));
            }
            continue;
        }
        let parsed: f64 = number
            .parse()
            .map_err(|_| invalid(key, "numeric option expects a number"))?;
        // No min/max check here: `ConfigBase::set_deserialize`
        // (`Config.cpp:591-620`) carries no range validation at all —
        // upstream's only numeric gate is `Slic3r::validate` over
        // `FullPrintConfig` (`PrintConfig.cpp:10515-10565`), which the
        // loaded-config path runs after `overrides.apply` (load.rs →
        // profile_entry.rs). Range rejections therefore surface once,
        // with the upstream `not in range [min,max]` map entry, and the
        // dynamic `filament_extruder_override_keys` exemption applies
        // there exactly as upstream `fpc.apply` dictates.
        if retain_cli_numbers {
            cli_numbers.push(parsed);
        }
    }
    Ok(cli_numbers)
}

const fn is_scalar(kind: OptionValueKind) -> bool {
    matches!(
        kind,
        OptionValueKind::Float
            | OptionValueKind::FloatOrPercent
            | OptionValueKind::Percent
            | OptionValueKind::Int
            | OptionValueKind::Bool
            | OptionValueKind::Enum
            | OptionValueKind::String
            | OptionValueKind::Point
    )
}

fn invalid(key: &str, reason: &str) -> SliceError {
    SliceError::InvalidInput(format!("invalid override for Orca option {key}: {reason}"))
}

impl<'de> serde::Deserialize<'de> for ConfigOverrides {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let entries: BTreeMap<String, OverrideEntry> =
            serde::Deserialize::deserialize(deserializer)?;
        Self::from_entries(entries, false).map_err(serde::de::Error::custom)
    }
}
