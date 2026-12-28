//! Loose presets on saved projects (`OrcaSlicer.cpp:1819-1856,2205-2260`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const SAVED: &[u8] =
    include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf");
const MACHINE: &[u8] =
    include_bytes!("../../../../tests/parity/cli-saved-project-family/machine.json");

fn machine(from: &str) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(MACHINE).unwrap();
    value["name"] = json!("Loose Ender 3 0.4 nozzle");
    value["from"] = json!(from);
    serde_json::to_vec(&value).unwrap()
}

fn project(mut edit: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(SAVED)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            edit(&mut settings);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn compare(label: &str, input: &[u8], machine: &[u8]) {
    compare_route(
        label,
        input,
        Some(("machine.json", machine)),
        &["--slice", "0", "--outputdir", "out"],
    );
}

fn compare_route(label: &str, input: &[u8], preset: Option<(&str, &[u8])>, route: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("loose-preset-saved-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input_path = root.join("input.3mf");
    fs::write(&input_path, input).unwrap();
    let mut args = vec!["--debug".to_owned(), "0".to_owned()];
    args.extend(route.iter().map(|arg| (*arg).to_owned()));
    if let Some((name, bytes)) = preset {
        let path = root.join(name);
        fs::write(&path, bytes).unwrap();
        args.push("--load-settings".to_owned());
        args.push(path.to_string_lossy().into_owned());
    }
    args.push(input_path.to_string_lossy().into_owned());
    let native = run(runner.bin(), root.join("native"), &args);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.join("ares"),
        &args,
    );
    let context = format!("{label}; {root:?}");
    assert_eq!(
        fs::read(native.join("exit")).unwrap(),
        fs::read(ares.join("exit")).unwrap(),
        "exit: {context}"
    );
    for channel in ["stdout", "stderr"] {
        assert_eq!(
            fs::read(native.join(channel)).unwrap(),
            fs::read(ares.join(channel)).unwrap(),
            "{channel}: {context}"
        );
    }
    let inventory = |cwd: &Path| {
        let mut files = Vec::new();
        walk(cwd, &cwd.join("out"), &mut files);
        for name in ["result.json", "s.json", "x.3mf"] {
            if cwd.join(name).exists() {
                files.push(name.to_owned());
            }
        }
        files.sort_unstable();
        files
    };
    assert_eq!(inventory(&native), inventory(&ares), "inventory: {context}");
    for dir in [&native, &ares] {
        let report = fs::read(dir.join("out/result.json"))
            .ok()
            .or_else(|| fs::read(dir.join("result.json")).ok());
        if let Some(report) = report {
            let other = if dir == &native {
                fs::read(ares.join("out/result.json"))
                    .ok()
                    .or_else(|| fs::read(ares.join("result.json")).ok())
            } else {
                None
            };
            if let Some(other) = other {
                assert_eq!(
                    result_comparison_bytes(&other),
                    result_comparison_bytes(&report),
                    "result.json: {context}"
                );
            }
        }
    }
    for (name, native_file, ares_file) in [
        (
            "plate_1.gcode",
            native.join("out/plate_1.gcode"),
            ares.join("out/plate_1.gcode"),
        ),
        ("s.json", native.join("out/s.json"), ares.join("out/s.json")),
        ("s.json", native.join("s.json"), ares.join("s.json")),
        ("x.3mf", native.join("out/x.3mf"), ares.join("out/x.3mf")),
        ("x.3mf", native.join("x.3mf"), ares.join("x.3mf")),
    ] {
        let (Ok(native_bytes), Ok(ares_bytes)) = (fs::read(&native_file), fs::read(&ares_file))
        else {
            continue;
        };
        if name.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(&native_bytes, &ares_bytes)
                .unwrap_or_else(|error| panic!("{name}: {context}: {error}"));
        } else if name.ends_with(".3mf") {
            let native = project_settings(&native_bytes);
            let ares = project_settings(&ares_bytes);
            assert_eq!(ares, native, "{name} settings: {context}");
        } else {
            let native: Value = serde_json::from_slice(&native_bytes).unwrap();
            let ares: Value = serde_json::from_slice(&ares_bytes).unwrap();
            assert_eq!(ares, native, "{name}: {context}");
        }
    }
}

fn run(bin: &Path, cwd: PathBuf, args: &[String]) -> PathBuf {
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .args(args)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY"),
    );
    fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
    fs::write(cwd.join("stdout"), &output.stdout).unwrap();
    fs::write(cwd.join("stderr"), &output.stderr).unwrap();
    cwd
}

fn walk(root: &Path, dir: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(root, &path, files);
            continue;
        }
        files.push(
            path.strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        );
    }
}

fn project_settings(archive: &[u8]) -> Value {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn saved_project_empty_missing_or_wrong_type_process_id_slices_like_native() {
    for (label, edit) in [
        ("empty", json!("")),
        ("list", json!(["process"])),
        ("object", json!({"name": "process"})),
        ("number", json!(123)),
        ("null", Value::Null),
    ] {
        let input = project(|settings| {
            settings["print_settings_id"] = edit.clone();
        });
        compare(&format!("process-id-{label}"), &input, &machine("system"));
    }
    let missing = project(|settings| {
        settings
            .as_object_mut()
            .unwrap()
            .remove("print_settings_id");
    });
    compare("process-id-missing", &missing, &machine("system"));
    compare(
        "process-id-empty-user",
        &project(|s| s["print_settings_id"] = json!("")),
        &machine("User"),
    );
}

#[test]
fn saved_project_unsupported_preset_from_reports_like_native() {
    compare("from-project", SAVED, &machine("project"));
}

#[test]
fn saved_project_inherits_group_length_warning_matches_native() {
    let input = project(|settings| {
        settings["inherits_group"] = json!(["Parent process", "", ""]);
    });
    compare("inherits-warning", &input, &machine("system"));
}

#[test]
fn saved_project_mixed_array_keeps_the_other_settings() {
    const KEY: &str = "print_settings_id";
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("loose-preset-saved-mixed-id-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("machine.json"), machine("system")).unwrap();
    let args = "--debug 0 --slice 0 --outputdir out --load-settings ../machine.json input.3mf"
        .split(' ')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    let [valid, cut, ares] = [
        ("native-valid", runner.bin().as_path(), json!("")),
        ("native-damaged", runner.bin(), json!(["a", 3])),
        ("ares", ares, json!(["a", 3])),
    ]
    .map(|(name, bin, id)| {
        let cwd = root.join(name);
        fs::create_dir(&cwd).unwrap();
        let input = project(|settings| {
            settings[KEY] = id.clone();
            settings["wall_loops"] = json!("7");
        });
        fs::write(cwd.join("input.3mf"), input).unwrap();
        run(bin, cwd, &args)
    });
    let read = |cwd: &Path, name: &str| fs::read_to_string(cwd.join(name)).unwrap();
    // Native drops the damaged option and the later ones, so nothing is left to compare with.
    for (cwd, exit) in [(&valid, 0), (&cut, 239), (&ares, 0)] {
        assert_eq!(read(cwd, "exit"), format!("Some({exit})\n"), "{cwd:?}");
    }
    assert_eq!(read(&valid, "stdout"), read(&ares, "stdout"), "{root:?}");
    assert!(!cut.join("out/plate_1.gcode").exists(), "{root:?}");

    let expected = fs::read(valid.join("out/plate_1.gcode")).unwrap();
    let actual = fs::read(ares.join("out/plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&expected, &actual)
        .unwrap_or_else(|error| panic!("{root:?}: {error}"));
    let gcode = String::from_utf8(actual).unwrap();
    assert!(gcode.contains("\n; wall_loops = 7\n"), "{root:?}");

    assert_eq!(read(&valid, "stderr"), "", "{root:?}");
    assert_eq!(
        read(&ares, "stderr"),
        format!(
            "warning: {}: value \"[\"a\",3]\" for {KEY} is not valid, using \"\" instead\n",
            ares.join("input.3mf").display()
        ),
        "{root:?}"
    );
    let report = |cwd: &Path| -> Value {
        let bytes = fs::read(cwd.join("out/result.json")).unwrap();
        serde_json::from_slice(&result_comparison_bytes(&bytes)).unwrap()
    };
    let mut ares_report = report(&ares);
    let warnings = ares_report["warnings"].as_array_mut().unwrap();
    let reset = warnings.remove(
        warnings
            .iter()
            .position(|warning| warning["class"] == "config_value_substituted")
            .unwrap(),
    );
    assert_eq!(reset["key"], KEY, "{root:?}");
    assert_eq!(reset["old_value"], r#"["a",3]"#, "{root:?}");
    assert_eq!(reset["new_value"], "", "{root:?}");
    assert_eq!(ares_report, report(&valid), "{root:?}");
}

#[test]
fn saved_project_nested_and_object_settings_match_native() {
    let nested = project(|settings| {
        settings["printer_settings_id"] = json!([["a", "b"], ["c"]]);
    });
    compare("nested-id", &nested, &machine("system"));
    let object = project(|settings| settings["layer_height"] = json!({"value": 0.2}));
    compare("object-layer-height", &object, &machine("system"));
}

#[test]
fn saved_project_missing_filament_id_with_machine_slices_like_native() {
    let missing = project(|settings| {
        settings
            .as_object_mut()
            .unwrap()
            .remove("filament_settings_id");
    });
    compare("filament-id-missing", &missing, &machine("system"));
    for (label, value) in [("null", Value::Null), ("number", json!(123))] {
        let input = project(|settings| settings["filament_settings_id"] = value.clone());
        compare(&format!("filament-id-{label}"), &input, &machine("system"));
    }
}

#[test]
fn saved_project_from_variants_report_like_native() {
    for (label, from) in [
        ("missing", None),
        ("empty", Some("")),
        ("number", Some("3")),
    ] {
        let mut value: Value = serde_json::from_slice(MACHINE).unwrap();
        value["name"] = json!("Loose Ender 3 0.4 nozzle");
        match from {
            Some(from) => value["from"] = json!(from),
            None => {
                value.as_object_mut().unwrap().remove("from");
            }
        }
        let machine = serde_json::to_vec(&value).unwrap();
        for (route_name, route) in [
            ("slice", &["--slice", "0", "--outputdir", "out"][..]),
            (
                "settings",
                &["--export-settings", "out/s.json", "--outputdir", "out"][..],
            ),
            (
                "3mf",
                &["--export-3mf", "out/x.3mf", "--outputdir", "out"][..],
            ),
        ] {
            compare_route(
                &format!("from-{label}-{route_name}"),
                SAVED,
                Some(("machine.json", &machine)),
                route,
            );
        }
    }
}

#[test]
fn saved_project_short_inherits_group_uses_project_names() {
    let input = project(|settings| settings["inherits_group"] = json!(["process"]));
    compare_route(
        "short-inherits-group",
        &input,
        None,
        &["--slice", "0", "--outputdir", "out"],
    );
}
