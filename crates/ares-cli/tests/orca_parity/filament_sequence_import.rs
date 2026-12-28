use crate::{golden, native_environment};

use ares_core::{
    ConfigOverrides, GenerationMetadata, SlicerContext, slice_project_plate_validated,
};
use std::{
    fs,
    io::{Cursor, Read, Write},
    process::Command,
};

const SOURCE: &[u8] = include_bytes!("../../../../tests/parity/orca_cli_ender3.3mf");
const SEQUENCES: &str = "Metadata/filament_sequence.json";

fn archive_variant(removed: Option<&str>, sequences: Option<&str>) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(SOURCE)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        if Some(entry.name()) == removed {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == SEQUENCES
            && let Some(text) = sequences
        {
            bytes = text.as_bytes().to_vec();
        }
        writer
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[tokio::test]
async fn optional_project_metadata_slices_like_native() {
    let Some(bin) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = std::env::var_os("ARES_PARITY_ARTIFACT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    fs::create_dir_all(&root).unwrap();
    let directory = tempfile::Builder::new()
        .prefix("filament-sequence-")
        .tempdir_in(root)
        .unwrap()
        .keep();
    for (name, removed, sequence) in [
        ("incomplete", None, Some(r#"{"plate_1":{"sequence":[1]}}"#)),
        (
            "dynamic",
            None,
            Some(r#"{"plate_1":{"filament_sequence":[1],"nozzle_sequence":[0]}}"#),
        ),
        (
            "unknown",
            None,
            Some(r#"{"plate_1":{"sequence":[],"nozzle_sequence":[]},"plate_2":false,"other":17}"#),
        ),
        ("nonobject", None, Some(r#"{"plate_1":false}"#)),
        ("absent-sequences", Some(SEQUENCES), None),
        (
            "absent-model-settings",
            Some("Metadata/model_settings.config"),
            None,
        ),
        (
            "absent-project-settings",
            Some("Metadata/project_settings.config"),
            None,
        ),
        (
            "absent-slice-info",
            Some("Metadata/slice_info.config"),
            None,
        ),
    ] {
        let input = archive_variant(removed, sequence);
        let folder = directory.join(name);
        fs::create_dir(&folder).unwrap();
        let path = folder.join("input.3mf");
        fs::write(&path, &input).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(&bin)
                .current_dir(&folder)
                .args(["--slice", "1", "--outputdir"])
                .arg(&folder)
                .arg(&path),
        );
        fs::write(folder.join("native.stdout"), &output.stdout).unwrap();
        fs::write(folder.join("native.stderr"), &output.stderr).unwrap();
        if name == "absent-project-settings" {
            assert!(!output.status.success());
            let error = slice_project_plate_validated(
                &input,
                GenerationMetadata::default(),
                Some(1),
                &ConfigOverrides::default(),
                SlicerContext::new(0),
            )
            .await
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                String::from_utf8(output.stderr).unwrap().trim()
            );
            fs::write(folder.join("ares-error.txt"), error.to_string()).unwrap();
            continue;
        }
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let actual = slice_project_plate_validated(
            &input,
            GenerationMetadata::default(),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        fs::write(folder.join("ares.gcode"), &actual).unwrap();
        golden::compare_ordered_bytes_generator_only(
            &fs::read(folder.join("plate_1.gcode")).unwrap(),
            &actual,
        )
        .unwrap();
    }
}
