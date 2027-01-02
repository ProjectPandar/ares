//! Archive builders for the five export kinds (`CreatePresetsDialog.cpp:4012-4345`).

use std::collections::{BTreeMap, BTreeSet};

use super::archive::write_archive;
use super::{bed, choices, invalid, manifest, printer, stored_document};
use crate::SliceError;
use crate::profiles::ProfileKind;
use crate::profiles::catalog::Catalog;

pub(super) fn printer_bundle(
    (catalog, printer_position, filaments, processes): (&Catalog, usize, &[usize], &[usize]),
    bed_files: &BTreeMap<String, Vec<u8>>,
    (local_time, time): (&str, zip::DateTime),
) -> Result<Vec<u8>, SliceError> {
    let printer_name = catalog.document(printer_position).name.clone();
    let printer_entry = format!("printer/{printer_name}.json");
    let mut entries = vec![(
        printer_entry.clone(),
        printer::complete_document(catalog, printer_position)?,
    )];
    let mut filament_entries = Vec::with_capacity(filaments.len());
    for &position in filaments {
        let name = catalog.document(position).name.clone();
        let entry = format!("filament/{name}.json");
        entries.push((entry.clone(), stored_document(catalog, position)?));
        filament_entries.push(entry);
    }
    let mut process_entries = Vec::with_capacity(processes.len());
    for &position in processes {
        let name = catalog.document(position).name.clone();
        let entry = format!("process/{name}.json");
        entries.push((entry.clone(), stored_document(catalog, position)?));
        process_entries.push(entry);
    }
    let raw =
        crate::profiles::catalog::resolved_fields(catalog, printer_position, ProfileKind::Machine)?;
    let bed = bed::collect(&raw, bed_files);
    entries.extend(bed.entries);
    let structure = manifest::printer_bundle(
        (&printer_name, &printer_entry),
        (&filament_entries, &process_entries),
        &bed.manifest,
        local_time,
    )?;
    entries.push(("bundle_structure.json".to_owned(), structure));
    write_archive(entries, time)
}

pub(super) fn filament_bundle(
    catalog: &Catalog,
    group_name: &str,
    entries: &[(usize, &str)],
    (local_time, time): (&str, zip::DateTime),
) -> Result<Vec<u8>, SliceError> {
    let mut archive_entries = Vec::new();
    let mut vendors: Vec<(String, Vec<String>)> = Vec::new();
    let mut seen = BTreeSet::new();
    for &(position, vendor) in entries {
        if vendor.is_empty() {
            continue;
        }
        let name = catalog.document(position).name.clone();
        if !seen.insert((vendor.to_owned(), name.clone())) {
            continue;
        }
        let path = format!("{vendor}/{name}.json");
        archive_entries.push((path.clone(), stored_document(catalog, position)?));
        if let Some((_, paths)) = vendors.iter_mut().find(|(name, _)| name == vendor) {
            paths.push(path);
        } else {
            vendors.push((vendor.to_owned(), vec![path]));
        }
    }
    let structure = manifest::filament_bundle(group_name, &vendors, local_time)?;
    archive_entries.push(("bundle_structure.json".to_owned(), structure));
    write_archive(archive_entries, time)
}

pub(super) fn printer_presets(
    catalog: &Catalog,
    names: &[String],
    time: zip::DateTime,
) -> Result<Vec<u8>, SliceError> {
    let mut entries = Vec::with_capacity(names.len());
    for name in names {
        let position = catalog
            .selectable_position(ProfileKind::Machine, name)
            .ok_or_else(|| invalid(format!("printer preset '{name}' is missing")))?;
        entries.push((
            format!("{name}.json"),
            printer::complete_document(catalog, position)?,
        ));
    }
    write_archive(entries, time)
}

pub(super) fn filament_presets(
    catalog: &Catalog,
    positions: &[usize],
    time: zip::DateTime,
) -> Result<Vec<u8>, SliceError> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for &position in positions {
        let name = catalog.document(position).name.clone();
        if !seen.insert(name.clone()) {
            continue;
        }
        entries.push((format!("{name}.json"), stored_document(catalog, position)?));
    }
    write_archive(entries, time)
}

pub(super) fn process_presets(
    catalog: &Catalog,
    printers: &[String],
    time: zip::DateTime,
) -> Result<Vec<u8>, SliceError> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for printer in printers {
        for position in choices::user_processes_for_printer(catalog, printer)? {
            let name = catalog.document(position).name.clone();
            if !seen.insert(name.clone()) {
                continue;
            }
            entries.push((format!("{name}.json"), stored_document(catalog, position)?));
        }
    }
    write_archive(entries, time)
}
