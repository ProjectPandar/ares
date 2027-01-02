//! Custom G-code placeholder definitions, tree and insertion (`EditGCodeDialog.cpp`),
//! plus the reserved-tag check shared with the G-code processor.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;
mod definitions;
pub(crate) mod reserved;
use definitions::{PLACEHOLDER_DEFINITIONS, definition_for};
pub use definitions::{
    PlaceholderDefinition, PlaceholderList, PlaceholderType, SpecificPlaceholders,
    custom_gcode_definition_table, custom_gcode_specific_placeholders,
};
pub use reserved::{
    BAMBU_RESERVED_TAGS, COMPATIBLE_RESERVED_TAGS, ReservedKeywordMessage, contains_reserved_tags,
    reserved_keyword_message,
};

/// One node of the `EditGCodeDialog` tree: a group or a placeholder.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGcodePlaceholderNode {
    /// `custom-gcode_*`, `lock_closed`, `lock_open` or `cog` icon name.
    pub icon: String,
    /// Group caption, or the placeholder text (`x`, `x[]`).
    pub text: String,
    /// Parameter key for a placeholder; `None` for a group.
    pub key: Option<String>,
    /// `(type)` text shown by the dialog (`integer`, `float[]`, ...).
    pub type_text: Option<String>,
    /// `full_label > label\n(type)` / `label\n(type)` as `selection_changed` builds it.
    pub label_line: Option<String>,
    /// Tooltip wrapped at 120 columns (`get_wraped_wxString`).
    pub tooltip: Option<String>,
    /// Whether the node is expanded when the dialog opens (only the specific group).
    pub expanded: bool,
    pub children: Vec<CustomGcodePlaceholderNode>,
}

impl CustomGcodePlaceholderNode {
    fn group(
        icon: &str,
        text: impl Into<String>,
        expanded: bool,
        children: Vec<CustomGcodePlaceholderNode>,
    ) -> Self {
        Self {
            icon: icon.to_owned(),
            text: text.into(),
            key: None,
            type_text: None,
            label_line: None,
            tooltip: None,
            expanded,
            children,
        }
    }

    fn placeholder(def: &PlaceholderDefinition) -> Self {
        Self::placeholder_parts(def.key, def.kind, def.label, def.full_label, def.tooltip)
    }

    fn placeholder_parts(
        key: &str,
        kind: PlaceholderType,
        label: &str,
        full_label: &str,
        tooltip: &str,
    ) -> Self {
        let type_text = kind.display_type();
        let vector = !kind.is_scalar();
        let mut text = key.to_owned();
        if vector {
            text.push_str("[]");
        }
        Self {
            icon: if vector {
                "custom-gcode_vector".to_owned()
            } else {
                "custom-gcode_single".to_owned()
            },
            text,
            key: Some(key.to_owned()),
            label_line: Some(label_line(key, label, full_label, &type_text)),
            type_text: Some(type_text),
            tooltip: Some(wrap_tooltip(tooltip, 120)),
            expanded: false,
            children: Vec::new(),
        }
    }
}

fn label_line(key: &str, label: &str, full_label: &str, type_text: &str) -> String {
    if full_label.is_empty() && label.is_empty() {
        format!("{key}\n({type_text})")
    } else if !full_label.is_empty() && !label.is_empty() {
        format!("{full_label} > {label}\n({type_text})")
    } else {
        let label = if label.is_empty() { full_label } else { label };
        format!("{label}\n({type_text})")
    }
}

/// `get_wraped_wxString` (`MsgDialog.cpp:568-616`): wrap at the last whitespace, newline or
/// after `/`, overwriting the break character, or hard-break after 120 characters.
fn next_wrap(input: &str, start: usize, line_len: usize) -> Option<(usize, bool)> {
    let mut overwrite = false;
    let mut ibreak = None;
    let mut j = start;
    let mut count = 0;
    while j < input.len() {
        let ch = input[j..].chars().next().unwrap();
        if ch == '\n' {
            ibreak = Some(j);
            j += 1;
            overwrite = true;
            break;
        }
        if ch == ' ' || ch == '\t' {
            ibreak = Some(j);
            j += 1;
            overwrite = true;
        } else if ch == '/' {
            j += 1;
            ibreak = Some(j);
            overwrite = false;
        } else {
            j += ch.len_utf8();
        }
        count += 1;
        if count == line_len {
            if ibreak.is_none() {
                ibreak = Some(j);
                overwrite = false;
            }
            break;
        }
    }
    (j != input.len()).then(|| (ibreak.unwrap(), overwrite))
}

fn wrap_tooltip(input: &str, line_len: usize) -> String {
    let mut out = String::new();
    let mut i = 0;
    while let Some((ibreak, overwrite)) = next_wrap(input, i, line_len) {
        out.push_str(&input[i..ibreak]);
        out.push('\n');
        i = ibreak;
        if overwrite {
            i += input[i..].chars().next().map_or(0, char::len_utf8);
        }
    }
    out.push_str(&input[i..]);
    out
}

fn parameters(list: PlaceholderList) -> Vec<CustomGcodePlaceholderNode> {
    custom_gcode_definition_table()
        .iter()
        .filter(|def| def.list == list && def.kind != PlaceholderType::None)
        .map(CustomGcodePlaceholderNode::placeholder)
        .collect()
}

/// `EditGCodeDialog::init_params_list` (`EditGCodeDialog.cpp:181-271`) without the `Presets`
/// group: the finished tree for the placeholder list of `key`.
pub fn custom_gcode_placeholders(key: &str) -> Vec<CustomGcodePlaceholderNode> {
    let mut groups = vec![
        CustomGcodePlaceholderNode::group(
            "custom-gcode_slicing-state_global",
            "[Global] Slicing State",
            false,
            vec![
                CustomGcodePlaceholderNode::group(
                    "lock_closed",
                    "Read Only",
                    false,
                    parameters(PlaceholderList::ReadOnlySlicingStates),
                ),
                CustomGcodePlaceholderNode::group(
                    "lock_open",
                    "Read Write",
                    false,
                    parameters(PlaceholderList::ReadWriteSlicingStates),
                ),
            ],
        ),
        CustomGcodePlaceholderNode::group(
            "custom-gcode_slicing-state",
            "Slicing State",
            false,
            parameters(PlaceholderList::OtherSlicingStates),
        ),
        CustomGcodePlaceholderNode::group(
            "custom-gcode_stats",
            "Print Statistics",
            false,
            parameters(PlaceholderList::PrintStatistics),
        ),
        CustomGcodePlaceholderNode::group(
            "custom-gcode_object-info",
            "Objects Info",
            false,
            parameters(PlaceholderList::ObjectsInfo),
        ),
        CustomGcodePlaceholderNode::group(
            "custom-gcode_measure",
            "Dimensions",
            false,
            parameters(PlaceholderList::Dimensions),
        ),
        CustomGcodePlaceholderNode::group(
            "custom-gcode_temperature",
            "Temperatures",
            false,
            parameters(PlaceholderList::Temperatures),
        ),
        CustomGcodePlaceholderNode::group(
            "custom-gcode_time",
            "Timestamps",
            false,
            parameters(PlaceholderList::Timestamps),
        ),
    ];
    let specific = custom_gcode_specific_placeholders()
        .iter()
        .find(|entry| entry.key == key)
        .map(|entry| entry.placeholders)
        .unwrap_or(&[]);
    let specific_nodes: Vec<_> = specific
        .iter()
        .filter_map(|placeholder| {
            let def = definition_for(PlaceholderList::Specific, placeholder)?;
            (def.kind != PlaceholderType::None)
                .then(|| CustomGcodePlaceholderNode::placeholder(def))
        })
        .collect();
    if !specific_nodes.is_empty() {
        groups.push(CustomGcodePlaceholderNode::group(
            "custom-gcode_gcode",
            format!("Specific for {key}"),
            true,
            specific_nodes,
        ));
    }
    groups
}

/// The result of inserting a placeholder: the text to insert and the selection after it,
/// both selection positions in UTF-16 code units (the browser textarea unit).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGcodeInsertion {
    pub inserted: String,
    pub selection_start: usize,
    pub selection_end: usize,
}

/// `EditGCodeDialog::add_selected_value_to_gcode` (`EditGCodeDialog.cpp:343-360`).
///
/// `cursor_utf16` is the caret position in UTF-16 code units (the browser's
/// `HTMLTextAreaElement.selectionStart` unit), and the returned selection positions use the
/// same unit. `value` is the placeholder text (`x`, `x[]` or `x[current_extruder]`); a group is
/// never inserted by the caller.
pub fn insert_custom_gcode_placeholder(
    text: &str,
    cursor_utf16: usize,
    value: &str,
) -> CustomGcodeInsertion {
    let total = text.encode_utf16().count();
    let cursor = cursor_utf16.min(total);
    let inserted = if cursor == total {
        format!("\n{value}")
    } else {
        value.to_owned()
    };
    let new_cursor = cursor + inserted.encode_utf16().count();
    let (selection_start, selection_end) = if value.ends_with(']') {
        if value.len() >= 2 && value.as_bytes()[value.len() - 2] == b'[' {
            (new_cursor.saturating_sub(1), new_cursor.saturating_sub(1))
        } else {
            (new_cursor.saturating_sub(17), new_cursor.saturating_sub(1))
        }
    } else {
        (new_cursor, new_cursor)
    };
    CustomGcodeInsertion {
        inserted,
        selection_start,
        selection_end,
    }
}

#[derive(Deserialize)]
struct RawOption {
    key: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    full_label: Option<String>,
    #[serde(default)]
    tooltip: Option<String>,
}

#[derive(Deserialize)]
struct RawConfigDef {
    options: Vec<RawOption>,
}

struct OptionPresentation {
    kind: PlaceholderType,
    label: String,
    full_label: String,
    tooltip: String,
}

fn kind_from_metadata(name: &str) -> PlaceholderType {
    match name.strip_suffix("_nullable").unwrap_or(name) {
        "float" => PlaceholderType::Float,
        "floats" => PlaceholderType::Floats,
        "int" => PlaceholderType::Int,
        "ints" => PlaceholderType::Ints,
        "string" => PlaceholderType::String,
        "strings" => PlaceholderType::Strings,
        "percent" => PlaceholderType::Percent,
        "percents" => PlaceholderType::Percents,
        "float_or_percent" => PlaceholderType::FloatOrPercent,
        "floats_or_percents" => PlaceholderType::FloatsOrPercents,
        "point" => PlaceholderType::Point,
        "points" => PlaceholderType::Points,
        "bool" => PlaceholderType::Bool,
        "bools" => PlaceholderType::Bools,
        "enum" => PlaceholderType::Enum,
        "enums" => PlaceholderType::Enums,
        "points_groups" => PlaceholderType::PointsGroups,
        "ints_groups" => PlaceholderType::IntsGroups,
        _ => PlaceholderType::None,
    }
}

fn option_presentations() -> &'static BTreeMap<String, OptionPresentation> {
    static PRESENTATIONS: OnceLock<BTreeMap<String, OptionPresentation>> = OnceLock::new();
    PRESENTATIONS.get_or_init(|| {
        let raw: RawConfigDef = serde_json::from_slice(crate::print_config_def_json())
            .expect("bundled PrintConfigDef JSON is valid");
        raw.options
            .into_iter()
            .map(|option| {
                (
                    option.key,
                    OptionPresentation {
                        kind: kind_from_metadata(&option.kind),
                        label: option.label.unwrap_or_default(),
                        full_label: option.full_label.unwrap_or_default(),
                        tooltip: option.tooltip.unwrap_or_default(),
                    },
                )
            })
            .collect()
    })
}

/// The option placeholders of the `Presets` tree: nodes for option keys from
/// `print_config_def` (`EditGCodeDialog.cpp:300-340`), in the given key order. Keys from the
/// four `OtherPresets` table entries are also answered.
pub fn custom_gcode_option_placeholders(keys: &[&str]) -> Vec<CustomGcodePlaceholderNode> {
    let presentations = option_presentations();
    keys.iter()
        .filter_map(|&key| {
            if let Some(option) = presentations.get(key) {
                return Some(CustomGcodePlaceholderNode::placeholder_parts(
                    key,
                    option.kind,
                    &option.label,
                    &option.full_label,
                    &option.tooltip,
                ));
            }
            let def = PLACEHOLDER_DEFINITIONS.iter().find(|def| def.key == key)?;
            Some(CustomGcodePlaceholderNode::placeholder(def))
        })
        .collect()
}

/// The sorted option keys of one preset kind (`process`, `filament`, `machine`).
pub fn custom_gcode_preset_option_keys(kind: &str) -> Vec<&'static str> {
    crate::profiles::preset_option_keys(kind)
}

/// The option keys in `FullPrintConfig::defaults()` (`OptionDefinition::full_config_default`),
/// the defaults `PresetBundle::full_config` starts from (`PresetBundle.cpp:5535-5536`).
pub fn custom_gcode_full_config_default_keys() -> Vec<&'static str> {
    crate::options::registry::option_definitions()
        .iter()
        .filter(|definition| definition.full_config_default)
        .map(|definition| definition.key)
        .collect()
}
