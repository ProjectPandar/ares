use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::super::cli_no_check::run;
use super::{PROJECT, compare, outputs};
use crate::{artifacts, runner::OrcaRunner};

fn project_with_quoted_plate_name() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/model_settings.config" {
            let xml = String::from_utf8(bytes).unwrap().replacen(
                r#"<metadata key="plater_name" value=""/>"#,
                r#"<metadata key="plater_name" value="Plate &quot;Q&quot; \ S"/>"#,
                1,
            );
            bytes = xml.into_bytes();
        } else if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["filament_notes"] = json!([r#"Note "V" \ X"#]);
            settings["machine_start_gcode"] = json!(
                "; legacy=[plate_name]\n; expr={plate_name}\n; vector=[filament_notes_0]\n; vecidx=[filament_notes[initial_extruder]]\nG28\n"
            );
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn legacy_scalar_string_placeholder_escapes_while_expr_and_vector_stay_raw() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("legacy-string-placeholder-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("quoted-plate.3mf");
    fs::write(&input, project_with_quoted_plate_name()).unwrap();
    let argv: [OsString; 5] = [
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let expected = outputs(&root.join("native/cwd"), true, &["plate_1.gcode"]);
    let actual = outputs(&root.join("ares/cwd"), true, &["plate_1.gcode"]);
    let native_text = String::from_utf8_lossy(&expected.0[0]);
    assert!(
        native_text.contains(r#"; legacy=Plate \"Q\" \\ S"#),
        "{root:?}"
    );
    assert!(native_text.contains(r#"; expr=Plate "Q" \ S"#), "{root:?}");
    assert!(native_text.contains(r#"; vector=Note "V" \ X"#), "{root:?}");
    assert!(native_text.contains(r#"; vecidx=Note "V" \ X"#), "{root:?}");
    compare(&expected, &actual, false, &root);
}

#[test]
fn wipe_tower_legacy_substitutions_unescape_once_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("legacy-tower-substitution-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("tower.3mf");
    fs::write(
        &input,
        include_bytes!(
            "../../../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf"
        ),
    )
    .unwrap();
    let argv: [OsString; 5] = [
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let expected = outputs(&root.join("native/cwd"), true, &["plate_1.gcode"]);
    let actual = outputs(&root.join("ares/cwd"), true, &["plate_1.gcode"]);
    let native_text = String::from_utf8_lossy(&expected.0[0]);
    let actual_text = String::from_utf8_lossy(&actual.0[0]);
    for text in [&native_text, &actual_text] {
        assert!(
            text.contains("\nG1 E-2 F1800\n; filament end gcode\n"),
            "{root:?}"
        );
        assert!(text.contains("\nT1\n; Filament gcode\n"), "{root:?}");
        assert!(!text.contains("G1 E-2 F1800\\n"), "{root:?}");
    }
}
