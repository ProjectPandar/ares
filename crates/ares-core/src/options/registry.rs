#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionValueKind {
    Float,
    FloatOrPercent,
    FloatsOrPercents,
    Percent,
    Percents,
    PercentsNullable,
    Int,
    Bool,
    Bools,
    BoolsNullable,
    Enum,
    Enums,
    EnumsNullable,
    Floats,
    FloatsNullable,
    IntsNullable,
    Ints,
    Strings,
    String,
    Point,
    Points,
    PointsGroups,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OptionDefinition {
    pub key: &'static str,
    pub kind: OptionValueKind,
    pub default_value: &'static str,
    /// `ConfigOptionEnum<T>` type-map keys when wider than the option's own
    /// `enum_values` whitelist (`ConfigOptionEnum::from_string`,
    /// `Config.hpp:2032-2040`); `None` when the whitelist is the type map.
    pub enum_type_keys: Option<&'static [&'static str]>,
    pub(crate) full_config_default: bool,
    pub(crate) default_is_nil: bool,
    pub(crate) default_wire_value: &'static str,
}

impl OptionValueKind {
    /// Stable snake_case name used by the `printConfigDef` JSON export.
    pub const fn json_name(self) -> &'static str {
        match self {
            Self::Float => "float",
            Self::FloatOrPercent => "float_or_percent",
            Self::FloatsOrPercents => "floats_or_percents",
            Self::Percent => "percent",
            Self::Percents => "percents",
            Self::PercentsNullable => "percents_nullable",
            Self::Int => "int",
            Self::Bool => "bool",
            Self::Bools => "bools",
            Self::BoolsNullable => "bools_nullable",
            Self::Enum => "enum",
            Self::Enums => "enums",
            Self::EnumsNullable => "enums_nullable",
            Self::Floats => "floats",
            Self::FloatsNullable => "floats_nullable",
            Self::IntsNullable => "ints_nullable",
            Self::Ints => "ints",
            Self::Strings => "strings",
            Self::String => "string",
            Self::Point => "point",
            Self::Points => "points",
            Self::PointsGroups => "points_groups",
        }
    }
}

/// Upstream `ConfigOptionMode` (Config.hpp). Ordering matches comSimple..
/// comDevelop so `>=` comparisons keep upstream semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum OptionMode {
    Simple,
    Advanced,
    Expert,
    Develop,
}

impl OptionMode {
    pub const fn json_name(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Advanced => "advanced",
            Self::Expert => "expert",
            Self::Develop => "develop",
        }
    }
}

/// Upstream `ConfigOptionDef::GUIType` (Config.hpp).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionGuiType {
    Undefined,
    IEnumOpen,
    FEnumOpen,
    Color,
    SelectOpen,
    Slider,
    Legend,
    OneString,
    PluginConfig,
    PluginPicker,
}

impl OptionGuiType {
    pub const fn json_name(self) -> &'static str {
        match self {
            Self::Undefined => "undefined",
            Self::IEnumOpen => "i_enum_open",
            Self::FEnumOpen => "f_enum_open",
            Self::Color => "color",
            Self::SelectOpen => "select_open",
            Self::Slider => "slider",
            Self::Legend => "legend",
            Self::OneString => "one_string",
            Self::PluginConfig => "plugin_config",
            Self::PluginPicker => "plugin_picker",
        }
    }
}

/// Runtime validation metadata for one option, generated from upstream
/// `PrintConfigDef::init_fff_params`/`init_common_params` (`ConfigOptionDef`).
/// Presentation fields (labels, tooltips, GUI hints) live in the compressed
/// `print_config_def_json()` bundle so slicing incurs zero heap allocation.
/// All data is `&'static`; the table is sorted by `key` for binary search.
#[derive(Clone, Copy, Debug)]
pub struct OptionMetadata {
    pub key: &'static str,
    pub enum_values: &'static [&'static str],
    /// Element-wise bound for vector options (upstream semantics).
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub nullable: bool,
}

mod definitions;
mod key_lists;
mod print_config_def;

pub use key_lists::{
    extruder_option_keys, extruder_retract_keys, filament_option_keys,
    filament_options_with_variant, filament_retract_keys, print_options_with_variant,
    printer_extruder_options, printer_options_with_variant_1, printer_options_with_variant_2,
};

use definitions::{CLI_SPELLING_OVERRIDES, METADATA, OPTION_DEFINITIONS};

pub use print_config_def::print_config_def_json;

pub const fn option_definitions() -> &'static [OptionDefinition] {
    OPTION_DEFINITIONS
}

#[derive(Default)]
struct KeyHasher(u64);

impl std::hash::Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut hash = if self.0 == 0 {
            0xcbf29ce484222325
        } else {
            self.0
        };
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        self.0 = hash;
    }
}

type KeyMap<V> =
    std::collections::HashMap<&'static str, V, std::hash::BuildHasherDefault<KeyHasher>>;

fn build_key_map<V: Copy>(entries: impl Iterator<Item = (&'static str, V)>) -> KeyMap<V> {
    entries.collect()
}

static DEFINITION_MAP: std::sync::LazyLock<KeyMap<&'static OptionDefinition>> =
    std::sync::LazyLock::new(|| {
        build_key_map(
            OPTION_DEFINITIONS
                .iter()
                .map(|definition| (definition.key, definition)),
        )
    });

pub fn option_definition(key: &str) -> Option<&'static OptionDefinition> {
    DEFINITION_MAP.get(key).copied()
}

/// `ConfigOptionDef::ratio_over` (`PrintConfig.cpp`, 38 definitions).
pub fn option_ratio_over(key: &str) -> &'static str {
    definitions::ratio_over_for(key)
}

/// Metadata rows sorted by `key`, in the same keyspace as OPTION_DEFINITIONS
/// (minus SLA-only options).
pub const fn option_metadata_table() -> &'static [OptionMetadata] {
    METADATA
}

static METADATA_MAP: std::sync::LazyLock<KeyMap<&'static OptionMetadata>> =
    std::sync::LazyLock::new(|| {
        build_key_map(METADATA.iter().map(|metadata| (metadata.key, metadata)))
    });

pub fn option_metadata(key: &str) -> Option<&'static OptionMetadata> {
    METADATA_MAP.get(key).copied()
}

/// Long argv spellings (without `--`) for a common/FFF print option.
pub fn option_cli_spellings(key: &str) -> impl Iterator<Item = String> {
    let (explicit, default) =
        match CLI_SPELLING_OVERRIDES.binary_search_by_key(&key, |&(key, _)| key) {
            Ok(index) => (CLI_SPELLING_OVERRIDES[index].1, None),
            Err(_) => (
                &[][..],
                option_metadata(key).map(|metadata| metadata.key.replace('_', "-")),
            ),
        };
    explicit.iter().map(|&name| name.to_owned()).chain(default)
}
