use clap::builder::ValueParser;

/// Keys whose upstream effect is not ported. Admitting them would store the
/// value without the effect, so argument parsing refuses loudly, naming the
/// upstream boundary instead of silently accepting a no-op. `post_process`
/// is not listed: Native CLI never runs the scripts (the execution call is
/// commented out at OrcaSlicer.cpp:7235-7236), so storing the value matches.
const REFUSED: &[(&str, &str)] = &[
    (
        "plugins",
        "plugins is not admitted: the plugin capability manifest is not \
         ported (Config.cpp:1592-1601)",
    ),
    (
        "slicing_pipeline_plugin",
        "slicing_pipeline_plugin is not admitted: pipeline plugin execution \
         is not ported (Print.cpp:3273-3276)",
    ),
    (
        "preset_names",
        "preset_names is not admitted: preset-bundle bookkeeping is not \
         ported (Preset.cpp:4741)",
    ),
    (
        "filament_dev_ams_drying_ams_limitations",
        "filament_dev_ams_drying_ams_limitations is not admitted: AMS drying \
         limitations are not consumed by slicing (PrintConfig.cpp:8758)",
    ),
    (
        "parallel_printheads_bed_exclude_areas",
        "parallel_printheads_bed_exclude_areas is not admitted: parallel \
         printhead bed-exclude areas are not consumed by slicing \
         (Preset.cpp:1606)",
    ),
];

pub(super) fn parser(key: &'static str) -> ValueParser {
    match REFUSED.iter().find(|(name, _)| *name == key) {
        Some((_, reason)) => {
            let reason = *reason;
            ValueParser::new(move |operand: &str| refuse_operand(operand, reason))
        }
        None => ValueParser::new(parse_operand),
    }
}

fn parse_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1225-1229 with Config.cpp:173-242: the core single-token
    // decode mirrors unescape_strings_cstyle exactly, so every operand
    // passes verbatim here; malformed shapes are rejected through core
    // setup validation (exit 254), not at parse time.
    Ok(operand.to_owned())
}

fn refuse_operand(_operand: &str, reason: &'static str) -> Result<String, String> {
    Err(reason.to_owned())
}

pub(super) fn join_operands<'a>(operands: impl Iterator<Item = &'a String>) -> String {
    // Config.cpp:1874-1894 with Config.hpp:1225-1229: each occurrence
    // appends its ';' elements. Joining the raw operands with ';' into one
    // entry token keeps the single-token core decode (the upstream append
    // re-parse) and preserves each operand's trailing ';' and spaces.
    operands.map(String::as_str).collect::<Vec<_>>().join(";")
}
