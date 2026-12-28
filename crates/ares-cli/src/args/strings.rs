use clap::builder::ValueParser;

/// Store-only and slicing Strings CLI options share the verbatim operand parser.
/// Upstream has no CLI plugin dispatcher (`Print.cpp:3272-3275`): `plugins` and
/// `slicing_pipeline_plugin` are stored and serialized like other Strings
/// options, matching ARD-0112. `post_process` is never executed by the CLI
/// (`OrcaSlicer.cpp:7235-7236`), and `filament_dev_ams_drying_ams_limitations`
/// and `parallel_printheads_bed_exclude_areas` have no slicing consumer
/// (`Preset.cpp:1584,1606`; GUI edit-sync at `Tab.cpp:2613-2619`).
pub(super) fn parser(_key: &'static str) -> ValueParser {
    ValueParser::new(parse_operand)
}

fn parse_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1225-1229 with Config.cpp:173-242: the core single-token
    // decode mirrors unescape_strings_cstyle exactly, so every operand
    // passes verbatim here; malformed shapes are rejected through core
    // setup validation (exit 254), not at parse time.
    Ok(operand.to_owned())
}

pub(super) fn join_operands<'a>(operands: impl Iterator<Item = &'a String>) -> String {
    // Config.cpp:1874-1894 with Config.hpp:1225-1229: each occurrence
    // appends its ';' elements. Joining the raw operands with ';' into one
    // entry token keeps the single-token core decode (the upstream append
    // re-parse) and preserves each operand's trailing ';' and spaces.
    operands.map(String::as_str).collect::<Vec<_>>().join(";")
}
