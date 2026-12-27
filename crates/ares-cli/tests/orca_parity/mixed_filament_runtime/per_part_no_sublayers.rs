//! `PrintApply.cpp:2060-2079,1054-1154`: per-part gradient regions are
//! created independently of `enable_mixed_color_sublayer`.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use super::compare;

fn without_sublayers(base: &[u8]) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut config: Value = serde_json::from_slice(&data).unwrap();
                config
                    .as_object_mut()
                    .unwrap()
                    .insert("enable_mixed_color_sublayer".to_owned(), json!("0"));
                data = serde_json::to_vec(&config).unwrap();
            }
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check(label: &str, base: &[u8]) {
    compare(label, &without_sublayers(base), |gcode| {
        assert!(
            gcode.contains("; external perimeters extrusion width"),
            "witness must expose per-part region width blocks"
        );
    });
}

#[test]
fn per_part_curve_without_sublayers_matches_native() {
    check(
        "parts-curve-no-sublayers",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-curve.3mf"),
    );
}

#[test]
fn per_part_type1_tower_without_sublayers_matches_native() {
    check(
        "parts-tower-no-sublayers",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-tower.3mf"),
    );
}

#[test]
fn per_part_gradient_without_sublayers_matches_native() {
    check(
        "parts-gradient-no-sublayers",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-gradient.3mf"),
    );
}

#[test]
fn per_part_layer_gradient_surfaces_without_sublayers_matches_native() {
    check(
        "parts-layer-gradient-surfaces-no-sublayers",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/parts-layer-gradient-surfaces.3mf"
        ),
    );
}

#[test]
fn per_part_type2_tower_without_sublayers_matches_native() {
    check(
        "parts-type2-tower-no-sublayers",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-type2-tower.3mf"),
    );
}
