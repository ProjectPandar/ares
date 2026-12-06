use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{inventory, normalized_gcode};
use crate::{
    artifacts, case_support::cli_no_check::run, load_settings_cli::preset_files, runner::OrcaRunner,
};

#[test]
fn cli_preserves_printer_option_from_process_file() {
    compare("process", Some(1), "1.25");
}

#[test]
fn cli_preserves_printer_option_from_machine_file() {
    compare("machine", Some(0), "1.25");
}

#[test]
fn cli_uses_default_printer_option_when_both_files_omit_it() {
    compare("omitted", None, "0");
}

fn compare(case: &str, source: Option<usize>, native_value: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-preset-overlay-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    for (index, path) in presets[..2].iter().enumerate() {
        let mut preset: serde_json::Map<String, Value> =
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(
            preset
                .get("inherits")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
        );
        preset.remove("preferred_orientation");
        if source == Some(index) {
            preset.insert("preferred_orientation".into(), json!("1.25"));
        }
        fs::write(path, serde_json::to_vec_pretty(&preset).unwrap()).unwrap();
    }
    let stl = root.join("cube10.stl");
    fs::write(
        &stl,
        include_bytes!("../../../../../tests/parity/counterbore-partiallybridge/solid-plate.stl"),
    )
    .unwrap();
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    let mut argv = [
        "--slice",
        "0",
        "--arrange",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--outputdir",
        "out",
    ]
    .map(OsString::from)
    .to_vec();
    argv.push(stl.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "Native exit at {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}"
    );

    let native = root.join("native/cwd/out");
    let ares = root.join("ares/cwd/out");
    let report = |dir: &Path| -> Value {
        assert_eq!(inventory(dir), ["plate_1.gcode", "result.json"], "{dir:?}");
        serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap()
    };
    let native_report = report(&native);
    assert_eq!(native_report["return_code"], 0, "Native report at {root:?}");
    assert_eq!(
        report(&ares),
        native_report,
        "result JSON differs at {root:?}"
    );

    let native = normalized_gcode(&native.join("plate_1.gcode"));
    let ares = normalized_gcode(&ares.join("plate_1.gcode"));
    assert!(
        !native.is_empty() && !ares.is_empty(),
        "empty G-code at {root:?}"
    );
    let expected = format!("; preferred_orientation = {native_value}\n");
    assert!(
        native
            .split_inclusive(|byte| *byte == b'\n')
            .any(|line| line == expected.as_bytes()),
        "Native omitted {expected:?} at {root:?}"
    );
    assert!(
        ares == native,
        "complete ordered G-code differs at {root:?}"
    );
}
