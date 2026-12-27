//! Serialization of the paint summary document: nlohmann
//! `dump(2, ' ', false, error_handler_t::replace)` plus a newline, with
//! float formatting from the shared Grisu2 port (`json_float`).

use crate::{SliceError, project::Project, project::json_float::write_pretty};

use super::paint_summary;

/// The paint summary document serialized the way upstream prints it.
pub fn paint_summary_json(project: &Project, sources: &[String]) -> Result<String, SliceError> {
    let summary = paint_summary(project, sources)?;
    let mut bytes = Vec::new();
    write_pretty(&mut bytes, &summary)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    bytes.push(b'\n');
    Ok(String::from_utf8(bytes).expect("formatter emits valid UTF-8"))
}
