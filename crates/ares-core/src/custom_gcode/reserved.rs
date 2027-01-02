//! Reserved G-code tags (`GCodeProcessor.cpp:57-102`, `:2820-2850`) and the
//! `Tab::validate_custom_gcode` warning text (`Tab.cpp:4401-4420`).
use serde::Serialize;

/// `GCodeProcessor::Reserved_Tags` (`GCodeProcessor.cpp:104-135`), Bambu vendors.
pub const BAMBU_RESERVED_TAGS: [&str; 30] = [
    " FEATURE: ",
    " WIPE_START",
    " WIPE_END",
    " LAYER_HEIGHT: ",
    " LINE_WIDTH: ",
    " CHANGE_LAYER",
    " COLOR_CHANGE",
    " PAUSE_PRINTING",
    " CUSTOM_GCODE",
    "_GP_FIRST_LINE_M73_PLACEHOLDER",
    "_GP_LAST_LINE_M73_PLACEHOLDER",
    "_GP_ESTIMATED_PRINTING_TIME_PLACEHOLDER",
    "_GP_TOTAL_LAYER_NUMBER_PLACEHOLDER",
    " MANUAL_TOOL_CHANGE ",
    "_DURING_PRINT_EXHAUST_FAN",
    " WIPE_TOWER_START",
    " WIPE_TOWER_END",
    " PA_CHANGE:",
    "@PRINT_TIME_TOTAL_SEC@",
    "@PRINT_TIME_DAY@",
    "@PRINT_TIME_HOUR@",
    "@PRINT_TIME_MINUTE@",
    "@PRINT_TIME_SEC@",
    "@USED_FILAMENT_LENGTH@",
    "@NORMAL_PRINT_TIME@",
    "@SILENT_PRINT_TIME@",
    "@TOTAL_WEIGHT@",
    "@TOTAL_COST@",
    "@TOTAL_WIPE_TOWER_COST@",
    "@TOTAL_WIPE_TOWER_FILAMENT@",
];

/// `GCodeProcessor::Reserved_Tags_compatible` (`GCodeProcessor.cpp:137-168`), other vendors.
pub const COMPATIBLE_RESERVED_TAGS: [&str; 30] = [
    "TYPE:",
    "WIPE_START",
    "WIPE_END",
    "HEIGHT:",
    "WIDTH:",
    "LAYER_CHANGE",
    "COLOR_CHANGE",
    "PAUSE_PRINT",
    "CUSTOM_GCODE",
    "_GP_FIRST_LINE_M73_PLACEHOLDER",
    "_GP_LAST_LINE_M73_PLACEHOLDER",
    "_GP_ESTIMATED_PRINTING_TIME_PLACEHOLDER",
    "_GP_TOTAL_LAYER_NUMBER_PLACEHOLDER",
    " MANUAL_TOOL_CHANGE ",
    "_DURING_PRINT_EXHAUST_FAN",
    " WIPE_TOWER_START",
    " WIPE_TOWER_END",
    " PA_CHANGE:",
    "@PRINT_TIME_TOTAL_SEC@",
    "@PRINT_TIME_DAY@",
    "@PRINT_TIME_HOUR@",
    "@PRINT_TIME_MINUTE@",
    "@PRINT_TIME_SEC@",
    "@USED_FILAMENT_LENGTH@",
    "@NORMAL_PRINT_TIME@",
    "@SILENT_PRINT_TIME@",
    "@TOTAL_WEIGHT@",
    "@TOTAL_COST@",
    "@TOTAL_WIPE_TOWER_COST@",
    "@TOTAL_WIPE_TOWER_FILAMENT@",
];

/// One vendor's tag list, shared by the G-code processor and the custom G-code check.
#[derive(Clone, Copy)]
pub(crate) struct ReservedTagSet {
    values: &'static [&'static str; 30],
}

pub(crate) const BAMBU_TAGS: ReservedTagSet = ReservedTagSet {
    values: &BAMBU_RESERVED_TAGS,
};
pub(crate) const COMPATIBLE_TAGS: ReservedTagSet = ReservedTagSet {
    values: &COMPATIBLE_RESERVED_TAGS,
};

impl ReservedTagSet {
    pub(crate) fn role(self) -> &'static str {
        self.values[0]
    }
    pub(crate) fn wipe_start(self) -> &'static str {
        self.values[1]
    }
    pub(crate) fn wipe_end(self) -> &'static str {
        self.values[2]
    }
    pub(crate) fn height(self) -> &'static str {
        self.values[3]
    }
    pub(crate) fn width(self) -> &'static str {
        self.values[4]
    }
    pub(crate) fn layer_change(self) -> &'static str {
        self.values[5]
    }
    pub(crate) fn color_change(self) -> &'static str {
        self.values[6]
    }
    pub(crate) fn pause_print(self) -> &'static str {
        self.values[7]
    }
    pub(crate) fn custom_code(self) -> &'static str {
        self.values[8]
    }
}

/// `GCodeProcessor::contains_reserved_tags` (`GCodeProcessor.cpp:2820-2850`): the comments
/// after `;` whose text starts with a reserved tag, in line order, at most `max_count`
/// (at least one).
pub fn contains_reserved_tags(gcode: &str, max_count: usize, bambu: bool) -> Vec<String> {
    let max_count = max_count.max(1);
    let tags = if bambu {
        &BAMBU_RESERVED_TAGS
    } else {
        &COMPATIBLE_RESERVED_TAGS
    };
    let mut found = Vec::new();
    for line in gcode.split('\n') {
        scan_reserved_line(line, tags, max_count, &mut found);
        if found.len() == max_count {
            break;
        }
    }
    found
}

fn scan_reserved_line(line: &str, tags: &[&str], max_count: usize, found: &mut Vec<String>) {
    let line = line.trim_start_matches([' ', '\t']);
    if line.len() <= 2 || !line.starts_with(';') {
        return;
    }
    let comment = &line[1..];
    for tag in tags {
        if comment.starts_with(tag) {
            found.push(comment.to_owned());
            if found.len() == max_count {
                return;
            }
        }
    }
}

/// The finished `Tab::validate_custom_gcode` warning (`Tab.cpp:4401-4420`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservedKeywordMessage {
    pub title: String,
    pub message: String,
}

/// Build the warning dialog title and text for the found tags; `None` when there are none.
pub fn reserved_keyword_message(title: &str, tags: &[String]) -> Option<ReservedKeywordMessage> {
    if tags.is_empty() {
        return None;
    }
    let lines = format!(
        ":\n{}",
        tags.iter()
            .map(|tag| format!(";{tag}\n"))
            .collect::<String>()
    );
    let message = if tags.len() == 1 {
        format!(
            "Following line {lines} contains reserved keywords.\nPlease remove it, or G-code visualization and print time estimation will be broken."
        )
    } else {
        format!(
            "Following lines {lines} contain reserved keywords.\nPlease remove them, or G-code visualization and print time estimation will be broken."
        )
    };
    Some(ReservedKeywordMessage {
        title: format!("Reserved keywords found in {title}"),
        message,
    })
}
