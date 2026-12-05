use std::{fs, path::PathBuf, str};

use ares_core::{decode_config_value_by_key, encode_config_value_by_key};
use serde_json::{Value, json};

use super::{banner_normalized, preset_files, stages_run};
use crate::runner::{OrcaRunner, application::cli_command, placed_cube, repo_root};

const KEY: &str = "small_support_perimeter_speed";

struct SliceCase {
    directory: PathBuf,
    machine_process: String,
    filaments: String,
    native: Vec<u8>,
}

fn slice_with_native(token: &str, label: &str) -> Option<SliceCase> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let directory = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&directory, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut process: Value = serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    // Support remains disabled, so slicing never uses the extreme speed.
    assert_eq!(process["enable_support"], "0");
    process[KEY] = json!([token]);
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
        .expect("missing union-vector footer setting");
    str::from_utf8(value).unwrap()
}

fn compare_whole_file(token: &str, label: &str) {
    let Some(case) = slice_with_native(token, label) else {
        return;
    };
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
        "Ares rejected {KEY}={token:?} (Native stored {:?}); artifacts {}: {}",
        footer_value(&case.native),
        case.directory.display(),
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(case.directory.join("ares.gcode")).unwrap();
    assert!(
        banner_normalized(&case.native) == banner_normalized(&ares),
        "ordered G-code differs for {KEY}={token:?}; Native stored {:?}, Ares stored {:?}; artifacts {}",
        footer_value(&case.native),
        footer_value(&ares),
        case.directory.display(),
    );
}

#[test]
fn positive_float_or_percent_vector_overflow_matches_native() {
    compare_whole_file("1e999%", "union-vector-positive-overflow");
}

#[test]
fn negative_float_or_percent_vector_overflow_matches_native() {
    compare_whole_file("-1e999%", "union-vector-negative-overflow");
}

#[test]
fn nbsp_padded_float_or_percent_vector_matches_native() {
    compare_whole_file("\u{a0}1.25\u{a0}%", "union-vector-nbsp");
}

#[test]
fn finite_float_or_percent_vector_matches_native() {
    compare_whole_file("75%", "union-vector-finite");
}

#[test]
fn float_or_percent_vector_underflow_matches_native() {
    compare_whole_file("1e-999%", "union-vector-underflow");
}

#[test]
fn float_or_percent_vector_codec_preserves_native_saturated_serialization() {
    let token = "1e999%";
    let Some(case) = slice_with_native(token, "union-vector-codec") else {
        return;
    };
    let native = footer_value(&case.native);
    let decoded = decode_config_value_by_key(KEY, token);
    let encoded = match &decoded {
        Ok(json) => encode_config_value_by_key(KEY, json),
        Err(error) => Err(error.clone()),
    };
    fs::write(
        case.directory.join("codec.txt"),
        format!("token={token:?}\nnative={native:?}\ndecoded={decoded:?}\nencoded={encoded:?}\n"),
    )
    .unwrap();
    assert_eq!(
        encoded.as_deref(),
        Ok(native),
        "union-vector codec must match runtime Native serialization; artifacts {}",
        case.directory.display(),
    );
}
