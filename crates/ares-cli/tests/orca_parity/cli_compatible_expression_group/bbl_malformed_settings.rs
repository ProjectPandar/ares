use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};

use super::{OrcaRunner, Stage, prepare_export_cube, stage_installed_cli, stages};

const EXPORT: [&str; 5] = [
    "--export-settings",
    "settings.json",
    "--load-filaments",
    "flow.json;petg.json",
    "input.3mf",
];

#[test]
fn mixed_array_ends_settings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("bbl-mixed-array-cutoff-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    prepare_export_cube(&root, &runner);
    let carrier = root.join("input.3mf");
    let native = root.join("native");
    let ares = root.join("ares");
    for dir in [&native, &ares] {
        fs::create_dir(dir).unwrap();
        for name in ["flow.json", "petg.json"] {
            fs::copy(root.join(name), dir.join(name)).unwrap();
        }
    }
    rewrite_option(
        &carrier,
        &native.join("input.3mf"),
        "upward_compatible_machine",
        &json!(["ok", 1]),
    );
    fs::copy(native.join("input.3mf"), ares.join("input.3mf")).unwrap();
    stages::run_live(
        runner.bin(),
        EXPORT.map(str::to_owned),
        Stage::Export,
        &native,
    )
    .unwrap_or_else(|error| panic!("Native export: {error}; {native:?}"));
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&ares)
        .args(EXPORT)
        .output()
        .unwrap();
    assert!(output.status.success(), "Ares export: {output:?}; {ares:?}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    let expected = read_json(&native.join("settings.json"));
    let actual = read_json(&ares.join("settings.json"));
    assert_eq!(expected["bottom_shell_layers"], "6");
    assert_eq!(expected["wall_loops"], "2");
    assert_eq!(expected, actual);
}

#[test]
fn malformed_array_presets_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("bbl-malformed-presets-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(
        root.join("input.3mf"),
        include_bytes!(
            "../../../../../tests/parity/machine-acceleration-cache-rounding/stock-control.3mf"
        ),
    )
    .unwrap();
    let presets: [(&str, &[u8]); 3] = [
        (
            "machine.json",
            include_bytes!("../../../../../tests/parity/bbl-explicit-settings/machine.json"),
        ),
        (
            "process.json",
            include_bytes!("../../../../../tests/parity/bbl-explicit-settings/process.json"),
        ),
        (
            "pla.json",
            include_bytes!("../../../../../tests/parity/bbl-explicit-settings/pla.json"),
        ),
    ];
    for (name, bytes) in presets {
        fs::write(root.join(name), bytes).unwrap();
    }
    let base_input = root.join("input.3mf");
    let machine = read_json(&root.join("machine.json"));
    let process = read_json(&root.join("process.json"));
    let pla = read_json(&root.join("pla.json"));
    let cases = [
        (
            "printer",
            "machine.json",
            "nozzle_diameter",
            json!(["0.4", 1]),
            "max_layer_height",
            json!("0.31"),
            Some(("printable_height", json!("123"))),
        ),
        (
            "process",
            "process.json",
            "top_surface_pattern",
            json!(["monotonicline", 1]),
            "bottom_shell_layers",
            json!("6"),
            Some(("wall_loops", json!("7"))),
        ),
        (
            "filament",
            "pla.json",
            "filament_diameter",
            json!(["1.75", 1]),
            "filament_cooling_moves",
            json!("9"),
            Some(("filament_flow_ratio", json!(["0.88"]))),
        ),
    ];
    for (kind, file, key, value, before_key, before_value, after) in cases {
        for (label, chosen) in [
            ("mixed", value.clone()),
            ("object", json!({"a": 1})),
            ("nested", json!([["0.4"], ["0.4"]])),
        ] {
            let dir = root.join(format!("{kind}-{label}"));
            fs::create_dir(&dir).unwrap();
            for n in ["machine.json", "process.json", "pla.json"] {
                fs::copy(root.join(n), dir.join(n)).unwrap();
            }
            fs::copy(&base_input, dir.join("input.3mf")).unwrap();
            let mut preset = match kind {
                "printer" => machine.clone(),
                "process" => process.clone(),
                _ => pla.clone(),
            };
            let obj = preset.as_object_mut().unwrap();
            obj.insert(key.to_owned(), chosen);
            obj.insert(before_key.to_owned(), before_value.clone());
            if let Some((after_key, after_value)) = after.clone() {
                obj.insert(after_key.to_owned(), after_value);
            }
            fs::write(dir.join(file), serde_json::to_vec(&preset).unwrap()).unwrap();
            let load_args = "machine.json;process.json";
            let mut args = vec!["--export-settings", "settings.json"];
            args.extend_from_slice(&["--load-settings", load_args]);
            if kind == "filament" {
                args.extend_from_slice(&["--load-filaments", file]);
            }
            args.push("input.3mf");
            let native_dir = dir.join("native");
            let ares_dir = dir.join("ares");
            copy_case_files(&dir, &native_dir, file);
            copy_case_files(&dir, &ares_dir, file);
            let native_rc = match stages::run_live(
                runner.bin(),
                args.iter().copied().map(str::to_owned),
                Stage::Export,
                &native_dir,
            ) {
                Ok(()) => Some(0),
                Err(error) if error.kind == stages::FailureKind::Process => {
                    error.captured.unwrap().code
                }
                Err(error) => panic!("Native preset {kind}/{label}: {error}; {dir:?}"),
            };
            let output = Command::new(env!("CARGO_BIN_EXE_ares"))
                .current_dir(&ares_dir)
                .args(&args)
                .output()
                .unwrap();
            assert_eq!(native_rc, output.status.code(), "{kind}/{label}: {dir:?}");
            if native_rc == Some(0) {
                let native = read_json(&native_dir.join("settings.json"));
                let ares = read_json(&ares_dir.join("settings.json"));
                assert_eq!(native, ares, "{kind}/{label}: {dir:?}");
            } else {
                assert!(
                    !native_dir.join("settings.json").exists()
                        && !ares_dir.join("settings.json").exists(),
                    "{kind}/{label}: failed preset must not write settings: {dir:?}"
                );
            }
        }
    }
}

#[test]
fn unclosed_string_vector_reset_exports_settings_from_native_valid_counterpart() {
    check_reset(
        "different_settings_to_system",
        "\"unclosed",
        json!("\"unclosed"),
    );
}

fn check_reset(key: &str, old_wire: &str, malformed: Value) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("bbl-malformed-settings-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    prepare_export_cube(&root, &runner);
    let valid = root.join("native-valid");
    let cutoff = root.join("native-malformed");
    let ares = root.join("ares-malformed");
    for dir in [&valid, &cutoff, &ares] {
        fs::create_dir(dir).unwrap();
        for name in ["flow.json", "petg.json"] {
            fs::copy(root.join(name), dir.join(name)).unwrap();
        }
    }
    let carrier = root.join("input.3mf");
    rewrite_option(&carrier, &valid.join("input.3mf"), key, &json!([]));
    rewrite_option(&carrier, &cutoff.join("input.3mf"), key, &malformed);
    fs::copy(cutoff.join("input.3mf"), ares.join("input.3mf")).unwrap();

    for dir in [&valid, &cutoff] {
        stages::run_live(runner.bin(), EXPORT.map(str::to_owned), Stage::Export, dir)
            .unwrap_or_else(|error| panic!("Native settings export: {error}; {dir:?}"));
    }
    let expected = read_json(&valid.join("settings.json"));
    let truncated = read_json(&cutoff.join("settings.json"));
    assert_eq!(expected["bottom_shell_layers"], "6");
    assert_eq!(expected["wall_loops"], "7");
    assert_eq!(
        truncated["bottom_shell_layers"],
        expected["bottom_shell_layers"]
    );
    assert_eq!(truncated["wall_loops"], "2", "Native cutoff: {root:?}");

    let bin = stage_installed_cli(&root);
    run_ares(&bin, &ares, &ares, EXPORT);
    let actual = read_json(&ares.join("settings.json"));
    let actual = actual.as_object().unwrap();
    let expected = expected.as_object().unwrap();
    for (name, value) in truncated.as_object().unwrap() {
        // Unchanged by Native's cutoff and subsequent preset composition.
        if name.as_str() < key && expected.get(name) == Some(value) {
            assert_eq!(
                actual.get(name),
                Some(value),
                "Native prefix {name}: {root:?}"
            );
        }
    }
    let differences: BTreeSet<_> = expected
        .keys()
        .chain(actual.keys())
        .filter(|name| actual.get(*name) != expected.get(*name))
        .collect();
    assert!(
        differences.is_empty(),
        "settings differ from Native valid counterpart: {differences:?}; {root:?}"
    );
    assert_reset_warning(&ares, key, old_wire);

    let native_slice = root.join("native-slice");
    let ares_slice = root.join("ares-slice");
    for (source, dir) in [(&valid, &native_slice), (&ares, &ares_slice)] {
        fs::create_dir_all(dir.join("output")).unwrap();
        fs::copy(source.join("input.3mf"), dir.join("input.3mf")).unwrap();
    }
    let argv = ["--slice", "1", "--outputdir", "output", "input.3mf"];
    stages::run_live(
        runner.bin(),
        argv.map(str::to_owned),
        Stage::Slice,
        &native_slice,
    )
    .unwrap_or_else(|error| panic!("Native valid counterpart slice: {error}; {native_slice:?}"));
    let ares_slice_output = ares_slice.join("output");
    run_ares(&bin, &ares_slice, &ares_slice_output, argv);
    for dir in [&native_slice, &ares_slice] {
        let gcode = fs::read_to_string(dir.join("output/plate_1.gcode")).unwrap();
        for name in ["bottom_shell_layers", "wall_loops"] {
            let value = expected[name].as_str().unwrap();
            let line = format!("; {name} = {value}");
            assert!(gcode.lines().any(|entry| entry == line), "{line}: {dir:?}");
        }
    }
    assert_reset_warning(&ares_slice_output, key, old_wire);
}

fn run_ares(
    bin: &Path,
    dir: &Path,
    artifacts: &Path,
    argv: impl IntoIterator<Item = &'static str>,
) {
    let output = Command::new(bin)
        .args(argv)
        .current_dir(dir)
        .output()
        .unwrap();
    fs::write(artifacts.join("stdout"), output.stdout).unwrap();
    fs::write(artifacts.join("stderr"), output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(0), "Ares exit: {artifacts:?}");
}

fn assert_reset_warning(dir: &Path, key: &str, old_wire: &str) {
    let diagnostic = format!(r#"value "{old_wire}" for {key} is not valid, using "" instead"#);
    let stderr = fs::read_to_string(dir.join("stderr")).unwrap();
    assert_eq!(stderr.matches(&diagnostic).count(), 1, "{stderr}; {dir:?}");
    #[cfg(target_os = "linux")]
    {
        let report = read_json(&dir.join("result.json"));
        let warnings: Vec<_> = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|warning| {
                warning["class"] == "config_value_substituted" && warning["key"] == key
            })
            .collect();
        assert_eq!(warnings.len(), 1, "{report}; {dir:?}");
        assert_eq!(warnings[0]["old_value"], old_wire);
        assert_eq!(warnings[0]["new_value"], "");
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn rewrite_option(carrier: &Path, dest: &Path, key: &str, value: &Value) {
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
            settings["bottom_shell_layers"] = json!("6");
            settings["wall_loops"] = json!("7");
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

fn copy_case_files(source: &Path, target: &Path, file: &str) {
    fs::create_dir(target).unwrap();
    for name in ["input.3mf", file, "machine.json", "process.json"] {
        fs::copy(source.join(name), target.join(name)).unwrap();
    }
}
