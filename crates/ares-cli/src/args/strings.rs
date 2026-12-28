use clap::builder::ValueParser;

/// Keys whose upstream effect is not ported. Admitting them would store the
/// value without the effect, so argument parsing refuses loudly, naming the
/// upstream boundary instead of silently accepting a no-op. `post_process`
/// is not listed: Native CLI never runs the scripts (the execution call is
/// commented out at OrcaSlicer.cpp:7235-7236), so storing the value matches.
/// `filament_dev_ams_drying_ams_limitations` and
/// `parallel_printheads_bed_exclude_areas` are not listed either: neither has
/// a slicing consumer upstream (preset categorization at Preset.cpp:1584 and
/// :1606, GUI edit-sync only at Tab.cpp:2613-2619), so storing them matches.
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

/// Splits list-valued options like Native `ConfigOptionStrings::deserialize`:
/// an empty occurrence appends nothing, while interior/trailing `;` keep empty entries.
pub(super) fn decode_list_operands(field: &mut Option<Vec<String>>, token: &str) {
    let Some(operands) = field.take() else {
        return;
    };
    let mut values = Vec::new();
    for operand in operands {
        match ares_core::decode_string_vector(&operand) {
            Ok(mut decoded) => values.append(&mut decoded),
            Err(_) => super::parse_errors::report_invalid_value(token),
        }
    }
    *field = Some(values);
}
