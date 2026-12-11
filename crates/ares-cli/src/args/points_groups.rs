pub(super) fn parse_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1748-1771: ConfigOptionPointsGroups::deserialize always
    // returns true and extracts coordinates leniently in core, so every
    // operand passes verbatim.
    Ok(operand.to_owned())
}

pub(super) fn join_operands<'a>(operands: impl Iterator<Item = &'a String>) -> String {
    // Config.cpp:1864-1894 with Config.hpp:1748-1750: each occurrence
    // appends its '#' groups. Collecting getline groups across occurrences
    // and rejoining with '#' keeps one entry token without comma splitting.
    operands
        .flat_map(|operand| operand.split_terminator('#').map(str::trim))
        .collect::<Vec<_>>()
        .join("#")
}
