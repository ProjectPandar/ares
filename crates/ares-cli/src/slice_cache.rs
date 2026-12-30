use std::{fs, io, path::Path};

use ares_core::{SliceDataLoad, SliceError, SlicedPlate};

use crate::failure::CliFailure;

/// Reads `DIR/<plate>/obj_<id>.json` payloads and records which plate directories
/// exist so core can emit Native's per-plate fallback codes (`-55`/`-56`/`-57`).
pub(crate) fn load_payload(root: Option<&Path>) -> SliceDataLoad {
    let Some(root) = root else {
        return SliceDataLoad::new();
    };
    let mut load = SliceDataLoad::active();
    let Ok(plates) = fs::read_dir(root) else {
        return load;
    };
    for plate_entry in plates.flatten() {
        let Ok(plate) = plate_entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(files) = fs::read_dir(plate_entry.path()) else {
            continue;
        };
        load.mark_plate_present(plate);
        for file_entry in files.flatten() {
            let name = file_entry.file_name();
            let Some(id) = name
                .to_string_lossy()
                .strip_prefix("obj_")
                .and_then(|name| name.strip_suffix(".json"))
                .and_then(|id| id.parse::<u64>().ok())
            else {
                continue;
            };
            if let Ok(bytes) = fs::read(file_entry.path()) {
                load.insert(plate, id, bytes);
            }
        }
    }
    load
}

pub(crate) type ExportPlate<'a> = (Option<&'a Path>, u32, &'a Path, &'a SlicedPlate, bool);

pub(crate) fn export_plate(
    request: ExportPlate<'_>,
    publish_failure: &mut Option<CliFailure>,
    log: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), SliceError> {
    let (root, plate, output, report, tab) = request;
    if let Err(failure) = export(root, plate, output, report, tab, log) {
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
    log: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), CliFailure> {
    let Some(root) = root else {
        return Ok(());
    };
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let leaf = root.join(plate.to_string());
    let _ = fs::remove_dir_all(&leaf);
    if fs::create_dir(&leaf).is_err() {
        log.error(format_args!("create directory {} failed", leaf.display()));
        log.error(format_args!(
            "plate {plate}: export Slicing data error, ret=-53"
        ));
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
