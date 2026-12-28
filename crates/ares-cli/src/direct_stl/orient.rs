use std::num::ParseIntError;

pub(crate) fn parse_mode(value: &str) -> Result<u8, ParseIntError> {
    // OrcaSlicer.cpp:4973–5003 leaves the automatic decision unchanged for other ints.
    Ok(match value.parse::<i32>()? {
        0 => 0,
        1 => 1,
        _ => 2,
    })
}
