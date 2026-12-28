use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

use serde_json::Value;

pub(crate) fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

pub(crate) fn rewrite_option(carrier: &Path, dest: &Path, key: &str, value: &Value) {
    let mut input = zip::ZipArchive::new(fs::File::open(carrier).unwrap()).unwrap();
    let mut output = zip::ZipWriter::new(fs::File::create(dest).unwrap());
    let mut edited = false;
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings[key] = value.clone();
            settings["bottom_shell_layers"] = serde_json::json!("6");
            settings["wall_loops"] = serde_json::json!("7");
            bytes = serde_json::to_vec(&settings).unwrap();
            edited = true;
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap();
    assert!(edited, "embedded settings: {carrier:?}");
}
