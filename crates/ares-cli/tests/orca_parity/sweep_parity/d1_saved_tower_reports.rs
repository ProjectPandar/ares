use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::Value;

use super::temp_root;
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn with_tower_settings(input: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["timelapse_type"] = Value::String("1".to_owned());
            config["enable_prime_tower"] = Value::String("1".to_owned());
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn assert_saved_tower_reports_match(runner: &OrcaRunner, relative: &str) {
    let root = temp_root("saved-tower-reports-");
    let input =
        with_tower_settings(&fs::read(repo_root().join("tests/parity").join(relative)).unwrap());
    let input_path = root.join("input.3mf");
    fs::write(&input_path, &input).unwrap();
    let argv: Vec<OsString> = [
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        input_path.into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{relative}: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{relative}: stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{relative}: stderr at {root:?}");
    let native_out = root.join("native/cwd/out");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(
        inventory(&ares_out),
        inventory(&native_out),
        "{relative}: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "{relative}: result at {root:?}"
    );
    for entry in inventory(&native_out) {
        if entry.ends_with(".gcode") {
            let tower_lines = |path: &Path| -> Vec<String> {
                fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .filter(|line| {
                        line.starts_with("; wipe_tower_x = ")
                            || line.starts_with("; wipe_tower_y = ")
                    })
                    .map(str::to_owned)
                    .collect()
            };
            assert_eq!(
                tower_lines(&ares_out.join(&entry)),
                tower_lines(&native_out.join(&entry)),
                "{relative}: {entry} tower config at {root:?}"
            );
        }
    }
}

#[test]
fn saved_tower_reports_skip_unwritten_positions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for name in [
        "saved-many-plates/overhang.3mf",
        "saved-many-plates/touching-objects.3mf",
        "saved-many-plates/across-plate-border.3mf",
        "saved-many-plates/two-objects.3mf",
        "saved-many-plates/named-not-printable.3mf",
        "saved-many-plates/images-on-first-plate.3mf",
        "saved-many-plates/images-on-second-plate.3mf",
        "saved-many-plates/images-on-both-plates.3mf",
        "saved-many-plates/cover-files.3mf",
        "saved-many-plates/cover-from-first-plate.3mf",
        "saved-plate-membership/plate-print-sequence.3mf",
    ] {
        assert_saved_tower_reports_match(&runner, name);
    }
}

#[test]
fn saved_tower_reports_keep_written_positions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_saved_tower_reports_match(&runner, "nozzle-reader-clearance/two.3mf");
}

#[test]
fn saved_tower_reports_follow_cli_outside_membership() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for name in [
        "3mf-import-attribute-defaults/object-id-missing.3mf",
        "3mf-import-production-components/build-item-p-path-control.3mf",
        "saved-many-plates/smaller-saved-bed.3mf",
    ] {
        assert_saved_tower_reports_match(&runner, name);
    }
}
