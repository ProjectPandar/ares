use std::{fs, io, path::Path};

use ares_core::{SliceError, SlicedPlate};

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

pub(crate) type ExportPlate<'a> = (Option<&'a Path>, u32, &'a Path, &'a SlicedPlate, bool);

pub(crate) fn export_plate(
    request: ExportPlate<'_>,
    publish_failure: &mut Option<CliFailure>,
) -> Result<(), SliceError> {
    let (root, plate, output, report, tab) = request;
    if let Err(failure) = export(root, plate, output, report, tab) {
        *publish_failure = Some(failure);
        return Err(SliceError::InvalidInput(
            "cannot export slicing cache data".to_owned(),
        ));
    }
    Ok(())
}

/// `OrcaSlicer.cpp:7245-7261`, `Print.cpp:6640-6705`: remove and recreate
/// `DIR/<plate>` non-recursively after the G-code is written. A failed
/// `create_dir` reports -53 (exit 203) and leaves the G-code in place.
pub(crate) fn export(
    root: Option<&Path>,
    plate: u32,
    output: &Path,
    report: &SlicedPlate,
    tab: bool,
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
    let files = report
        .encoded_slicedata(tab)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))?;
    for (identify_id, bytes) in files {
        let path = leaf.join(format!("obj_{identify_id}.json"));
        fs::write(&path, bytes).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("failed writing {}: {error}", path.display()),
            )
        })?;
    }
    Ok(())
}
