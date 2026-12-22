use std::io::{Cursor, Write};

/// Rewrites one fragment of `change_filament_gcode` in the project settings.
pub(crate) fn replace_change_filament(project: &[u8], from: &str, to: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut replaced = false;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: serde_json::Value = serde_json::from_reader(entry).unwrap();
            let script = config["change_filament_gcode"].as_str().unwrap();
            assert_eq!(
                script.matches(from).count(),
                1,
                "change_filament_gcode fragment {from:?}"
            );
            config["change_filament_gcode"] = serde_json::Value::String(script.replace(from, to));
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
            replaced = true;
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    assert!(replaced, "project settings config is missing");
    output.finish().unwrap().into_inner()
}
