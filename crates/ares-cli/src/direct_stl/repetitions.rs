use std::path::Path;

use crate::failure::CliFailure;

pub(super) fn active(count: Option<i32>) -> bool {
    count.is_some_and(|count| count > 1)
}

pub(super) fn admit(count: Option<i32>, output: &Path) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    // OrcaSlicer.cpp:4938–4959 checks the selector before STL placement assigns plates.
    if active(count) {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ));
    }
    Ok(())
}
