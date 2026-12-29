//! Support/palette admission: OrcaSlicer.cpp:3929–3933.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};

use crate::native_wall_clock::result_comparison_bytes;

#[test]
fn cli_filament_support_palette_mismatch_matches_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(
        crate::runner::EarlyExit::FilamentSupportPaletteMismatch.code(),
        -5
    );
    // 2.5.5 OrcaSlicer.cpp:3984-3987 pads filament_is_support to the project
    // filament count, so the two-colour override with one support flag slices.
    let artifacts = tempfile::Builder::new()
        .prefix("cli-filament-support-palette-")
        .tempdir()
        .unwrap()
        .keep();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/classic-layer-id/m-later-owner.3mf");
    let project = artifacts.join("filament-support-palette-mismatch.3mf");
    fs::write(&project, with_two_colors(&fs::read(source).unwrap())).unwrap();
    let run = |side: &str, binary: &Path| {
        let cwd = artifacts.join(side);
        fs::create_dir_all(&cwd).unwrap();
        let output = Command::new(binary)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("LD_LIBRARY_PATH")
            .args([
                "--slice",
                "1",
                "--arrange",
                "0",
                "--filament-colour",
                "#FFFFFF;#000000",
                "--filament-is-support=0",
                "--outputdir",
                "out",
            ])
            .arg(&project)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{side}: {artifacts:?}");
        output
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(ares.stdout, native.stdout, "{artifacts:?}");
    assert_eq!(ares.stderr, native.stderr, "{artifacts:?}");
    for name in ["out/plate_1.gcode", "out/result.json"] {
        let native_bytes = fs::read(artifacts.join("native").join(name)).unwrap();
        let ares_bytes = fs::read(artifacts.join("ares").join(name)).unwrap();
        if name.ends_with(".gcode") {
            crate::golden::compare_ordered_bytes_generator_only(&native_bytes, &ares_bytes)
                .unwrap_or_else(|error| panic!("{name}: {error}; {artifacts:?}"));
        } else {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{artifacts:?}"
            );
        }
    }
}

fn with_two_colors(input: &[u8]) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(config["filament_colour"].as_array().unwrap().len(), 1);
            assert_eq!(config["filament_is_support"], json!(["0"]));
            config["filament_colour"] = json!(["#FFFFFF", "#000000"]);
            bytes = serde_json::to_vec(&config).unwrap();
        }
        writer
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default().compression_method(file.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
