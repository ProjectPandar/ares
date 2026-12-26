use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

pub(super) fn large_bed() -> [&'static str; 4] {
    ["0x0", "3000x0", "3000x3000", "0x3000"]
}

pub(super) fn rewrite_settings(bytes: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut edit = Some(edit);
    rewrite_3mf(bytes, |name, data| {
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(data).unwrap();
            edit.take().unwrap()(&mut settings);
            *data = serde_json::to_vec(&settings).unwrap();
        }
    })
}

pub(super) fn with_large_bed(bytes: &[u8]) -> Vec<u8> {
    rewrite_settings(bytes, |settings| {
        settings["printable_area"] = json!(large_bed());
    })
}

pub(super) fn with_transform(bytes: &[u8], old: &str, new: &str) -> Vec<u8> {
    let mut replacements = 0;
    let output = rewrite_3mf(bytes, |name, data| {
        if name.ends_with(".model") {
            let text = std::str::from_utf8(data).unwrap();
            if text.contains(old) {
                assert_eq!(text.matches(old).count(), 1, "transform in {name}");
                *data = text.replace(old, new).into_bytes();
                replacements += 1;
            }
        }
    });
    assert_eq!(replacements, 1, "build transform");
    output
}

pub(super) fn circular_area() -> Vec<String> {
    (0..64)
        .map(|index| {
            let angle = std::f64::consts::TAU * f64::from(index) / 64.0;
            let x = 1500.0 + 1499.0 * angle.cos();
            let y = 1500.0 + 1499.0 * angle.sin();
            format!("{x:.3}x{y:.3}")
        })
        .collect()
}

fn rewrite_3mf(bytes: &[u8], mut edit: impl FnMut(&str, &mut Vec<u8>)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        edit(entry.name(), &mut data);
        let options =
            zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
