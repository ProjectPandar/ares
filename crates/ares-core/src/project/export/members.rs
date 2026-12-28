use std::collections::{BTreeMap, HashSet};
use std::io::{Cursor, Seek, Write};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::invalid;
use crate::SliceError;

pub(super) fn write_members<W: Write + Seek>(
    mut writer: ZipWriter<W>,
    mut entries: Vec<(String, Vec<u8>)>,
    auxiliary: &[(String, Vec<u8>)],
    auxiliary_at: usize,
) -> Result<(W, Vec<(String, String)>), SliceError> {
    let mut used: HashSet<String> = entries.iter().map(|(name, _)| name.clone()).collect();
    used.extend(auxiliary.iter().map(|(name, _)| name.clone()));
    let mut renamed = HashSet::new();
    let mut counter = 0_usize;
    let mut renames = Vec::new();
    for (name, _) in &mut entries {
        if renamed.insert(name.clone()) {
            continue;
        }
        let actual = name.clone();
        let placeholder = loop {
            let candidate = unique_placeholder(actual.len(), counter);
            counter += 1;
            if used.insert(candidate.clone()) {
                break candidate;
            }
        };
        *name = placeholder.clone();
        renames.push((placeholder, actual));
    }
    // Native miniz supplies local wall time when absent; the ZIP epoch keeps
    // the envelope repeatable without changing a member payload.
    let options = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    let mut write = |name: &str, bytes: &[u8]| -> Result<(), SliceError> {
        // bbs_3mf.cpp:6912–6919, 6959–7024: PNGs are stored, including
        // generated plate previews. File-backed WebP pictures use Deflate.
        let method = if name.ends_with(".png") {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        writer
            .start_file(name, options.compression_method(method))
            .map_err(|err| invalid(err.to_string()))?;
        writer
            .write_all(bytes)
            .map_err(|err| invalid(err.to_string()))
    };
    for (index, (name, bytes)) in entries.iter().enumerate() {
        if index == auxiliary_at {
            for (name, bytes) in auxiliary {
                write(name, bytes)?;
            }
        }
        write(name, bytes)?;
    }
    if auxiliary_at >= entries.len() {
        for (name, bytes) in auxiliary {
            write(name, bytes)?;
        }
    }
    drop(write);
    writer
        .finish()
        .map(|writer| (writer, renames))
        .map_err(|err| invalid(err.to_string()))
}

fn unique_placeholder(length: usize, counter: usize) -> String {
    let digits = format!("{counter:x}");
    let width = length.saturating_sub(1);
    let mut placeholder = String::with_capacity(length);
    placeholder.push('~');
    if digits.len() > width {
        placeholder.push_str(&digits[digits.len() - width..]);
    } else {
        for _ in 0..width - digits.len() {
            placeholder.push('~');
        }
        placeholder.push_str(&digits);
    }
    placeholder
}

pub(super) fn restore_duplicate_names(
    bytes: &mut [u8],
    renames: &[(String, String)],
) -> Result<(), SliceError> {
    if renames.is_empty() {
        return Ok(());
    }
    let names: BTreeMap<&[u8], &[u8]> = renames
        .iter()
        .map(|(placeholder, actual)| (placeholder.as_bytes(), actual.as_bytes()))
        .collect();
    let mut archive =
        ZipArchive::new(Cursor::new(&*bytes)).map_err(|error| invalid(error.to_string()))?;
    let mut edits = Vec::new();
    for index in 0..archive.len() {
        let file = archive
            .by_index_raw(index)
            .map_err(|error| invalid(error.to_string()))?;
        if let Some(actual) = names.get(file.name_raw()) {
            edits.push((file.header_start() as usize + 30, *actual));
            edits.push((file.central_header_start() as usize + 46, *actual));
        }
    }
    for (offset, actual) in edits {
        bytes[offset..offset + actual.len()].copy_from_slice(actual);
    }
    Ok(())
}
