use std::{fs, io, path::Path};

use ares_core::SlicedPlate;

use crate::failure::CliFailure;

/// `OrcaSlicer.cpp:7093-7113`: a missing cache directory falls back to normal
/// slicing; loading an existing cache payload is not ported and refuses loudly.
pub(crate) fn check_load(path: Option<&Path>) -> Result<(), CliFailure> {
    let Some(path) = path else {
        return Ok(());
    };
    if path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "loading slicing cache data from {} is not supported",
                path.display()
            ),
        )
        .into());
    }
    Ok(())
}

/// `OrcaSlicer.cpp:7245-7261`, `Print.cpp:6640-6705`: remove and recreate
/// `DIR/<plate>` non-recursively after the G-code is written. A failed
/// `create_dir` reports -53 (exit 203) and leaves the G-code in place. Once
/// the leaf exists, serializing the cache payload is not ported and refuses
/// loudly rather than claiming success.
pub(crate) fn export(
    root: Option<&Path>,
    plate: u32,
    output: &Path,
    report: &SlicedPlate,
) -> Result<(), CliFailure> {
    let Some(root) = root else {
        return Ok(());
    };
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let leaf = root.join(plate.to_string());
    let _ = fs::remove_dir_all(&leaf);
    if fs::create_dir(&leaf).is_err() {
        return Err(CliFailure::export_slicedata_failure(
            #[cfg(target_os = "linux")]
            output,
            #[cfg(target_os = "linux")]
            plate,
            report,
        ));
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        format!(
            "exporting slicing cache data to {} is not supported",
            leaf.display()
        ),
    )
    .into())
}

pub(crate) fn export_plates(
    root: Option<&Path>,
    completed: &[(u32, SlicedPlate)],
    output: &Path,
) -> Result<(), CliFailure> {
    completed
        .iter()
        .try_for_each(|(plate, report)| export(root, *plate, output, report))
}
