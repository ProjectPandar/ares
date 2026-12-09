use std::{fs, path::PathBuf, str};

use ares_core::{decode_config_value_by_key, encode_config_value_by_key};
use serde_json::{Value, json};

use super::{banner_normalized, preset_files, stages_run};
use crate::runner::{OrcaRunner, application::cli_command, placed_cube, repo_root};

const KEY: &str = "start_end_points";
const NBSP_POINT: &str = "\u{a0}1.25\u{a0}x0";

struct SliceCase {
    directory: PathBuf,
    machine_process: String,
    filaments: String,
    native: Vec<u8>,
}

fn slice_with_native(point: &str, label: &str) -> Option<SliceCase> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let directory = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&directory, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut process: Value = serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    // GCode.cpp:332–335 uses the fallback path unless there are two points.
    process[KEY] = json!([point]);
    fs::write(&presets[1], serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    let machine_process = format!("{};{}", presets[0], presets[1]);
    let filaments = presets[2..].join(";");
    fs::write(
        directory.join("cube10.stl"),
        placed_cube(&fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap()),
    )
    .unwrap();
    stages_run(
        &runner,
        &directory,
        &[
            "--slice",
            "0",
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "--arrange",
            "0",
            "--outputdir",
            "native-output",
            "cube10.stl",
        ],
    );
    let native = fs::read(directory.join("native-output/plate_1.gcode")).unwrap();
    Some(SliceCase {
        directory,
        machine_process,
        filaments,
        native,
    })
}

fn footer_value(gcode: &[u8]) -> &str {
    let prefix = format!("; {KEY} = ");
    let value = gcode
        .split(|&byte| byte == b'\n')
        .find_map(|line| line.strip_prefix(prefix.as_bytes()))
        .expect("missing start_end_points footer setting");
    str::from_utf8(value).unwrap()
}

fn compare_whole_file(point: &str, label: &str, expected_native: &str) {
    let Some(case) = slice_with_native(point, label) else {
        return;
    };
    let native = footer_value(&case.native);
    assert_eq!(
        native,
        expected_native,
        "artifacts {}",
        case.directory.display()
    );
    let output = cli_command()
        .current_dir(&case.directory)
        .args([
            "slice",
            "--load-settings",
            &case.machine_process,
            "--load-filaments",
            &case.filaments,
            "-o",
            "ares.gcode",
            "cube10.stl",
        ])
        .output()
        .unwrap();
    fs::write(case.directory.join("ares.stdout"), &output.stdout).unwrap();
    fs::write(case.directory.join("ares.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "Ares rejected {KEY}={point:?}; artifacts {}: {}",
        case.directory.display(),
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(case.directory.join("ares.gcode")).unwrap();
    assert!(
        banner_normalized(&case.native) == banner_normalized(&ares),
        "ordered G-code differs for {KEY}={point:?}; Native stored {native:?}, Ares stored {:?}; artifacts {}",
        footer_value(&ares),
        case.directory.display(),
    );
}

#[test]
fn nbsp_padded_point_vector_matches_native() {
    compare_whole_file(NBSP_POINT, "point-wire-nbsp-", "0x0");
}

#[test]
fn ascii_padded_point_vector_matches_native() {
    compare_whole_file(" 1.25 x 0 ", "point-wire-ascii-", "1.25x0");
}

#[test]
fn nbsp_padded_point_vector_codec_matches_native_footer() {
    let Some(case) = slice_with_native(NBSP_POINT, "point-wire-codec-") else {
        return;
    };
    let native = footer_value(&case.native);
    let decoded = decode_config_value_by_key(KEY, NBSP_POINT).unwrap();
    let encoded = encode_config_value_by_key(KEY, &decoded).unwrap();
    fs::write(
        case.directory.join("codec.txt"),
        format!("native={native}\ndecoded={decoded}\nencoded={encoded}\n"),
    )
    .unwrap();
    assert_eq!(
        encoded,
        native,
        "point-vector codec differs from runtime Native footer; artifacts {}",
        case.directory.display(),
    );
}
