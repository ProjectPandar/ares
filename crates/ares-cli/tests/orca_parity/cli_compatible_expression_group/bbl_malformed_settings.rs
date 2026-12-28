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
fn mixed_array_reset_exports_settings_from_native_valid_counterpart() {
    check_reset(
        "upward_compatible_machine",
        r#"["ok",1]"#,
        json!(["ok", 1]),
        false,
    );
}

#[test]
fn unclosed_string_vector_reset_exports_settings_from_native_valid_counterpart() {
    check_reset(
        "different_settings_to_system",
        "\"unclosed",
        json!("\"unclosed"),
        true,
    );
}

fn check_reset(key: &str, old_wire: &str, malformed: Value, compare_malformed: bool) {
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
    let truncated = truncated.as_object().unwrap();
    let reference = if compare_malformed {
        truncated
    } else {
        expected
    };
    let differences: BTreeSet<_> = reference
        .keys()
        .chain(actual.keys())
        .filter(|name| actual.get(*name) != reference.get(*name))
        .collect();
    assert!(
        differences.is_empty(),
        "settings differ from Native counterpart: {differences:?}; {root:?}"
    );
    if compare_malformed {
        assert_no_reset_warning(&ares, key, old_wire);
    } else {
        assert_reset_warning(&ares, key, old_wire);
    }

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
    let ares_values = if compare_malformed {
        truncated
    } else {
        expected
    };
    for (dir, values) in [(&native_slice, expected), (&ares_slice, ares_values)] {
        let gcode = fs::read_to_string(dir.join("output/plate_1.gcode")).unwrap();
        for name in ["bottom_shell_layers", "wall_loops"] {
            let value = values[name].as_str().unwrap();
            let line = format!("; {name} = {value}");
            assert!(gcode.lines().any(|entry| entry == line), "{line}: {dir:?}");
        }
    }
    if compare_malformed {
        assert_no_reset_warning(&ares_slice_output, key, old_wire);
    } else {
        assert_reset_warning(&ares_slice_output, key, old_wire);
    }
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

fn assert_no_reset_warning(dir: &Path, key: &str, old_wire: &str) {
    let diagnostic = format!(r#"value "{old_wire}" for {key} is not valid, using "" instead"#);
    let stderr = fs::read_to_string(dir.join("stderr")).unwrap();
    assert_eq!(stderr.matches(&diagnostic).count(), 0, "{stderr}; {dir:?}");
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
        assert_eq!(warnings.len(), 0, "{report}; {dir:?}");
    }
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
