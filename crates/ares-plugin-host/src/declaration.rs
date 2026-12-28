use std::{collections::BTreeSet, ops::RangeInclusive};

use ares_core::plugin::{CapabilityReference, PluginOption, PluginOptionKind, PluginOptionScope};
use serde::Deserialize;

use crate::{Entry, LoadError, PluginDeclaration};

/// Maximum size of a plugin declaration in its JSON form.
pub const MAX_DECLARATION_BYTES: usize = 64 << 10;

impl PluginDeclaration {
    /// Decode a capability declaration from its UTF-8 JSON representation.
    ///
    /// # Errors
    /// Returns an error if the document exceeds the limit or does not match the declaration format.
    pub fn from_json(bytes: &[u8]) -> Result<Self, LoadError> {
        let (declaration, entry) = Self::parse(bytes)?;
        match entry {
            Entry::GCode => Ok(declaration),
            Entry::Perimeters => Err(LoadError(
                "perimeters requires a JavaScript attachment".into(),
            )),
        }
    }

    pub(super) fn parse(bytes: &[u8]) -> Result<(Self, Entry), LoadError> {
        if bytes.len() > MAX_DECLARATION_BYTES {
            return Err(LoadError(
                "plugin declaration exceeds the size limit".into(),
            ));
        }
        let json: Declaration = serde_json::from_slice(bytes)
            .map_err(|error| LoadError(format!("invalid plugin declaration: {error}")))?;
        let Reference {
            name,
            uuid,
            capability,
        } = json.reference;
        let declaration = Self {
            reference: CapabilityReference {
                name,
                uuid,
                capability,
            },
            version: json.version,
            options: json.options.into_iter().map(PluginOption::from).collect(),
        };
        declaration.validate()?;
        Ok((declaration, json.step))
    }

    pub(super) fn validate(&self) -> Result<(), LoadError> {
        let mut seen = BTreeSet::new();
        for option in &self.options {
            if !seen.insert((option.scope, option.key.as_str())) {
                return Err(LoadError(format!(
                    "invalid plugin declaration: duplicate option '{}'",
                    option.key
                )));
            }
            if !option_default_valid(&option.kind) {
                return Err(LoadError(format!(
                    "invalid plugin declaration: option '{}' has an invalid default or constraints",
                    option.key
                )));
            }
        }
        Ok(())
    }
}

fn option_default_valid(kind: &PluginOptionKind) -> bool {
    match kind {
        PluginOptionKind::Boolean { .. } | PluginOptionKind::Text { .. } => true,
        PluginOptionKind::Integer { default, range } => {
            range.as_ref().is_none_or(|range| range.contains(default))
        }
        PluginOptionKind::Number { default, range } => {
            default.is_finite()
                && range
                    .as_ref()
                    .is_none_or(|range| finite_contains(range, default))
        }
        PluginOptionKind::Enum { default, choices } => {
            choices.iter().any(|choice| choice == default)
        }
    }
}

fn finite_contains(range: &RangeInclusive<f64>, value: &f64) -> bool {
    range.start().is_finite() && range.end().is_finite() && range.contains(value)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    reference: Reference,
    version: String,
    options: Vec<OptionDeclaration>,
    #[serde(default)]
    step: Entry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    name: String,
    uuid: String,
    capability: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionDeclaration {
    key: String,
    scope: Scope,
    label: String,
    tooltip: String,
    kind: Kind,
}

impl From<OptionDeclaration> for PluginOption {
    fn from(option: OptionDeclaration) -> Self {
        Self {
            key: option.key,
            label: option.label,
            tooltip: option.tooltip,
            scope: match option.scope {
                Scope::Print => PluginOptionScope::Print,
                Scope::Printer => PluginOptionScope::Printer,
                Scope::Filament => PluginOptionScope::Filament,
            },
            kind: match option.kind {
                Kind::Boolean { default } => PluginOptionKind::Boolean { default },
                Kind::Integer { default, range } => PluginOptionKind::Integer {
                    default,
                    range: range.map(RangeInclusive::from),
                },
                Kind::Number { default, range } => PluginOptionKind::Number {
                    default,
                    range: range.map(RangeInclusive::from),
                },
                Kind::Text { default } => PluginOptionKind::Text { default },
                Kind::Enum { default, choices } => PluginOptionKind::Enum { default, choices },
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Print,
    Printer,
    Filament,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Kind {
    Boolean {
        default: bool,
    },
    Integer {
        default: i64,
        range: Option<Bounds<i64>>,
    },
    Number {
        default: f64,
        range: Option<Bounds<f64>>,
    },
    Text {
        default: String,
    },
    Enum {
        default: String,
        choices: Vec<String>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds<T> {
    min: T,
    max: T,
}

impl<T> From<Bounds<T>> for RangeInclusive<T> {
    fn from(bounds: Bounds<T>) -> Self {
        bounds.min..=bounds.max
    }
}
