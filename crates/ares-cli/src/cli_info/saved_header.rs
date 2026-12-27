use std::path::Path;

use super::info_failure;
use crate::failure::CliFailure;

pub(super) fn merged_info_text_saved(
    project: &ares_core::Project,
    saved_count: usize,
    saved_source: &str,
    #[cfg(target_os = "linux")] report: &Path,
    #[cfg(not(target_os = "linux"))] _report: &Path,
) -> Result<String, CliFailure> {
    let map_err = |error| {
        info_failure(
            error,
            #[cfg(target_os = "linux")]
            report,
        )
    };
    let mut out = String::new();
    for (index, object) in project.objects().iter().enumerate() {
        let text = if index < saved_count {
            object.print_info_for_source(saved_source)
        } else {
            object.print_info_text()
        }
        .map_err(map_err)?;
        out.push_str(&text);
    }
    Ok(out)
}
