/// Parsed comma-separated integer map with Native `getline` + `>> int`
/// semantics: trailing commas add no element, while leading/middle empty
/// elements are recorded for typed refusal (ARD-0128) rather than reading
/// uninitialised stack memory.
#[derive(Clone, Debug)]
pub(crate) struct CliIntMap {
    pub(crate) values: Vec<i32>,
    pub(crate) empty_element: bool,
}

impl std::str::FromStr for CliIntMap {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut values = Vec::new();
        for token in value.split_terminator(',') {
            if token.trim().is_empty() {
                return Ok(Self {
                    values: Vec::new(),
                    empty_element: true,
                });
            }
            values.push(ares_core::cli_int_vector_element(token)?);
        }
        Ok(Self {
            values,
            empty_element: false,
        })
    }
}
