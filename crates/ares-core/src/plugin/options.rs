use std::{collections::BTreeMap, collections::btree_map::Entry, ops::RangeInclusive};

use serde_json::{Map, Value};

use crate::{ProjectSettings, SliceError};

use super::PluginCapability;

/// Preset scope in which a plugin option is declared.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PluginOptionScope {
    Print,
    Printer,
    /// The effective scalar filament preset setting, not a per-slot value.
    Filament,
}

impl PluginOptionScope {
    const fn key(self) -> &'static str {
        match self {
            Self::Print => "print_plugin_config_overrides",
            Self::Printer => "printer_plugin_config_overrides",
            Self::Filament => "filament_plugin_config_overrides",
        }
    }

    fn source(self, settings: &ProjectSettings) -> &str {
        match self {
            Self::Print => &settings.process.print.print_plugin_config_overrides.0,
            Self::Printer => &settings.printer.remaining.printer_plugin_config_overrides.0,
            Self::Filament => &settings.filament.preset.filament_plugin_config_overrides.0,
        }
    }
}

/// One typed option exposed by a registered capability.
pub struct PluginOption {
    pub key: String,
    pub scope: PluginOptionScope,
    pub label: String,
    pub tooltip: String,
    pub kind: PluginOptionKind,
}

/// An option's type, default, and permitted values.
pub enum PluginOptionKind {
    Boolean {
        default: bool,
    },
    Integer {
        default: i64,
        range: Option<RangeInclusive<i64>>,
    },
    Number {
        default: f64,
        range: Option<RangeInclusive<f64>>,
    },
    Text {
        default: String,
    },
    Enum {
        default: String,
        choices: Vec<String>,
    },
}

/// A resolved option value. Enum choices are returned as `Text`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PluginOptionValue {
    Boolean(bool),
    Integer(i64),
    Number(f64),
    Text(String),
}

/// Resolved options for the capability being invoked.
#[derive(Default)]
pub struct PluginOptions(BTreeMap<PluginOptionScope, BTreeMap<String, PluginOptionValue>>);

impl PluginOptions {
    /// Look up a declared key in its preset scope.
    #[must_use]
    pub fn get(&self, scope: PluginOptionScope, key: &str) -> Option<&PluginOptionValue> {
        self.0.get(&scope)?.get(key)
    }
}

impl PluginOptionKind {
    fn resolve(&self, raw: Option<&Value>) -> Result<PluginOptionValue, &'static str> {
        match self {
            Self::Boolean { default } => {
                checked(*default, raw, Value::as_bool, |_| true).map(PluginOptionValue::Boolean)
            }
            Self::Integer { default, range } => checked(*default, raw, Value::as_i64, |value| {
                range.as_ref().is_none_or(|range| range.contains(value))
            })
            .map(PluginOptionValue::Integer),
            Self::Number { default, range } => checked(*default, raw, Value::as_f64, |value| {
                value.is_finite()
                    && range.as_ref().is_none_or(|range| {
                        range.start().is_finite()
                            && range.end().is_finite()
                            && range.contains(value)
                    })
            })
            .map(PluginOptionValue::Number),
            Self::Text { default } => checked(default.as_str(), raw, Value::as_str, |_| true)
                .map(|value| PluginOptionValue::Text(value.to_owned())),
            Self::Enum { default, choices } => {
                checked(default.as_str(), raw, Value::as_str, |value| {
                    choices.iter().any(|choice| choice == value)
                })
                .map(|value| PluginOptionValue::Text(value.to_owned()))
            }
        }
    }
}

fn checked<'a, T>(
    default: T,
    raw: Option<&'a Value>,
    parse: impl FnOnce(&'a Value) -> Option<T>,
    valid: impl Fn(&T) -> bool,
) -> Result<T, &'static str> {
    if !valid(&default) {
        return Err("invalid declared default or constraints");
    }
    let Some(raw) = raw else {
        return Ok(default);
    };
    parse(raw)
        .filter(valid)
        .ok_or("value does not match the declared type or constraints")
}

pub(super) fn resolve(
    capability: &PluginCapability,
    settings: &ProjectSettings,
    documents: &mut BTreeMap<PluginOptionScope, Vec<Value>>,
) -> Result<PluginOptions, SliceError> {
    use PluginOptionScope::{Filament, Print, Printer};

    let mut resolved = PluginOptions::default();
    for scope in [Print, Printer, Filament] {
        let mut declarations = capability
            .options
            .iter()
            .filter(|d| d.scope == scope)
            .peekable();
        if declarations.peek().is_none() {
            continue;
        }
        let entries = match documents.entry(scope) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                entry.insert(parse_document(capability, scope, scope.source(settings))?)
            }
        };
        let config = capability_config(entries, capability, scope)?;
        let mut values = BTreeMap::new();
        for declaration in declarations {
            let key = declaration.key.as_str();
            let Entry::Vacant(slot) = values.entry(key.to_owned()) else {
                return Err(invalid(
                    capability,
                    scope,
                    Some(key),
                    "duplicate declaration",
                ));
            };
            let raw = config.and_then(|config| config.get(key));
            let value = declaration
                .kind
                .resolve(raw)
                .map_err(|reason| invalid(capability, scope, Some(key), reason))?;
            slot.insert(value);
        }
        resolved.0.insert(scope, values);
    }
    Ok(resolved)
}

fn parse_document(
    capability: &PluginCapability,
    scope: PluginOptionScope,
    raw: &str,
) -> Result<Vec<Value>, SliceError> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(raw).map_err(|_| invalid(capability, scope, None, "expected a JSON array"))
}

fn capability_config<'a>(
    entries: &'a [Value],
    capability: &PluginCapability,
    scope: PluginOptionScope,
) -> Result<Option<&'a Map<String, Value>>, SliceError> {
    let reference = &capability.reference;
    let plugin_key = if reference.uuid.is_empty() {
        reference.name.as_str()
    } else {
        reference.uuid.as_str()
    };
    // `CapabilityConfigDocument::from_entries` keeps the last entry per id.
    let config = entries
        .iter()
        .rev()
        .find(|entry| {
            entry["plugin_key"].as_str() == Some(plugin_key)
                && entry["capability"].as_str() == Some(reference.capability.as_str())
                && entry["capability_type"].as_str() == Some("slicing-pipeline")
        })
        .filter(|entry| entry["plugin_version"].as_str() == Some(capability.version.as_str()))
        .and_then(|entry| entry.get("cap_config"));
    config
        .map(|config| {
            config
                .as_object()
                .ok_or_else(|| invalid(capability, scope, None, "cap_config must be an object"))
        })
        .transpose()
}

fn invalid(
    capability: &PluginCapability,
    scope: PluginOptionScope,
    key: Option<&str>,
    reason: &str,
) -> SliceError {
    let scope = scope.key();
    let capability = &capability.reference.capability;
    let message = match key {
        Some(key) => format!("{scope}, capability '{capability}', option '{key}': {reason}"),
        None => format!("{scope}, capability '{capability}': {reason}"),
    };
    SliceError::InvalidInput(message)
}
