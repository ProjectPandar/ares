//! Custom G-code placeholder definitions, tree and insertion (`EditGCodeDialog.cpp`),
//! plus the reserved-tag check shared with the G-code processor.
use serde::Serialize;

mod definitions;
pub(crate) mod reserved;
pub use definitions::{
    PlaceholderDefinition, PlaceholderList, PlaceholderType, SpecificPlaceholders,
    custom_gcode_definition_table, custom_gcode_specific_placeholders,
};
pub use reserved::{
    BAMBU_RESERVED_TAGS, COMPATIBLE_RESERVED_TAGS, ReservedKeywordMessage, contains_reserved_tags,
    reserved_keyword_message,
};

use definitions::definition_for;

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
        let type_text = def.kind.display_type();
        let vector = !def.kind.is_scalar();
        let mut text = def.key.to_owned();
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
            key: Some(def.key.to_owned()),
            label_line: Some(label_line(def, &type_text)),
            type_text: Some(type_text),
            tooltip: Some(wrap_tooltip(def.tooltip, 120)),
            expanded: false,
            children: Vec::new(),
        }
    }
}

fn label_line(def: &PlaceholderDefinition, type_text: &str) -> String {
    if def.full_label.is_empty() && def.label.is_empty() {
        format!("{}\n({type_text})", def.key)
    } else if !def.full_label.is_empty() && !def.label.is_empty() {
        format!("{} > {}\n({type_text})", def.full_label, def.label)
    } else {
        let label = if def.label.is_empty() {
            def.full_label
        } else {
            def.label
        };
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

/// The result of inserting a placeholder: the new editor text and its selection, both
/// selection positions in UTF-16 code units (the browser textarea unit).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGcodeInsertion {
    pub text: String,
    pub selection_start: usize,
    pub selection_end: usize,
}

fn utf16_to_byte(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units + ch.len_utf16() > offset {
            return byte;
        }
        units += ch.len_utf16();
    }
    text.len()
}

/// `EditGCodeDialog::add_selected_value_to_gcode` (`EditGCodeDialog.cpp:343-360`).
///
/// `cursor_utf16` is the caret position in UTF-16 code units (the browser's
/// `HTMLTextAreaElement.selectionStart` unit), and the returned selection positions use the
/// same unit. A group node leaves the text unchanged with the caret at `cursor_utf16`.
pub fn insert_custom_gcode_placeholder(
    text: &str,
    cursor_utf16: usize,
    node: &CustomGcodePlaceholderNode,
) -> CustomGcodeInsertion {
    let total = text.encode_utf16().count();
    let cursor = cursor_utf16.min(total);
    if node.key.is_none() {
        return CustomGcodeInsertion {
            text: text.to_owned(),
            selection_start: cursor,
            selection_end: cursor,
        };
    }
    let value = node.text.as_str();
    let inserted = if cursor == total {
        format!("\n{value}")
    } else {
        value.to_owned()
    };
    let byte = utf16_to_byte(text, cursor);
    let mut out = String::with_capacity(text.len() + inserted.len());
    out.push_str(&text[..byte]);
    out.push_str(&inserted);
    out.push_str(&text[byte..]);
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
        text: out,
        selection_start,
        selection_end,
    }
}
