use std::{fs, io, path::Path};

use ares_core::{SliceDataLoad, SliceError, SlicedPlate};

use crate::failure::CliFailure;

fn supported_payload(bytes: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return false;
    };
    if !value.is_object() {
        return false;
    }
    let mut supported = true;
    check_polylines(&value, &mut supported);
    supported
}

fn check_polylines(value: &serde_json::Value, supported: &mut bool) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                if key == "polyline" && !child.is_object() {
                    *supported = false;
                    return;
                }
                check_polylines(child, supported);
                if !*supported {
                    return;
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                check_polylines(item, supported);
                if !*supported {
                    return;
                }
            }
        }
        _ => {}
    }
}

/// Reads object-form `DIR/<plate>/obj_<id>.json` payloads; malformed payloads
/// and the raw array-form polyline layout fall back to normal slicing.
pub(crate) fn load_payload(root: Option<&Path>) -> SliceDataLoad {
    let Some(root) = root else {
        return SliceDataLoad::new();
    };
    let mut load = SliceDataLoad::new();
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
            if let Ok(bytes) = fs::read(file_entry.path())
                && supported_payload(&bytes)
            {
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
