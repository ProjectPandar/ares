pub(crate) fn parse_mode(value: &str) -> Result<u8, String> {
    // OrcaSlicer.cpp:4973–5003 leaves the automatic decision unchanged for other ints.
    Ok(match crate::args::parse_cli_int(value)? {
        0 => 0,
        1 => 1,
        _ => 2,
    })
}
