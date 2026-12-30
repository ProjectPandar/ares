use std::collections::HashSet;
use std::sync::LazyLock;

use super::print_config_def_json;

static WHOLE_LIST_KEYS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let defs: serde_json::Value = serde_json::from_slice(print_config_def_json())
        .expect("bundled PrintConfigDef JSON is valid");
    defs["options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|option| {
            option["gui_flags"].as_str() == Some("serialized")
                || option["gui_type"].as_str() == Some("plugin_picker")
        })
        .filter_map(|option| option["key"].as_str().map(str::to_owned))
        .collect()
});

/// `Preset.cpp:4173-4183` metadata part of `is_edited_as_whole_list`:
/// `gui_flags == "serialized"` or `gui_type == plugin_picker`.
pub fn option_edited_as_whole_list(key: &str) -> bool {
    WHOLE_LIST_KEYS.contains(key)
}
