use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::Value;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) use super::project_preset_support::{
    artifact_root, compare_settings_json, native_environment, repo, run,
};
use super::project_preset_support::{compare_archive, compare_gcode};

pub(super) fn preset(rel: &str) -> String {
    repo()
        .join("target/resources/profiles")
        .join(rel)
        .display()
        .to_string()
}

pub(super) fn profile(prefix: &str) -> (String, String, String) {
    let base = match prefix {
        "core" => (
            "Prusa",
            "Prusa CORE One 0.4 nozzle.json",
            "0.20mm SOLUBLE FULL @CORE One 0.4.json",
            "Prusament PLA @CORE One 0.6.json",
        ),
        "en" => (
            "Creality",
            "Creality Ender-3 0.4 nozzle.json",
            "0.20mm Standard @Creality Ender3 0.4.json",
            "CR-PLA @CR-10-all.json",
        ),
        "x1" => (
            "BBL",
            "Bambu Lab X1 Carbon 0.4 nozzle.json",
            "0.20mm Standard @BBL X1C.json",
            "Bambu PLA Basic @BBL X1C.json",
        ),
        "h2d" => (
            "BBL",
            "Bambu Lab H2D 0.4 nozzle.json",
            "0.20mm Standard @BBL H2D.json",
            "Bambu PLA Basic @BBL H2D.json",
        ),
        _ => unreachable!(),
    };
    (
        preset(&format!("{}/machine/{}", base.0, base.1)),
        preset(&format!("{}/process/{}", base.0, base.2)),
        preset(&format!("{}/filament/{}", base.0, base.3)),
    )
}

pub(super) fn fixture(name: &str) -> std::path::PathBuf {
    repo().join("tests/parity").join(name)
}

pub(super) fn args_for(action: &str, loaded: &[String]) -> Vec<String> {
    let mut args: Vec<String> = match action {
        "set" => vec!["--export-settings".into(), "s.json".into()],
        "e3" => vec!["--export-3mf".into(), "x.3mf".into()],
        "sl3" => vec![
            "--slice".into(),
            "1".into(),
            "--outputdir".into(),
            "out".into(),
            "--export-3mf".into(),
            "x.3mf".into(),
        ],
        "slice" => vec![
            "--slice".into(),
            "1".into(),
            "--outputdir".into(),
            "out".into(),
        ],
        "up" => vec![
            "--slice".into(),
            "1".into(),
            "--outputdir".into(),
            "out".into(),
            "--uptodate".into(),
        ],
        "upset" => vec![
            "--uptodate".into(),
            "--export-settings".into(),
            "s.json".into(),
        ],
        "upe3" => vec!["--uptodate".into(), "--export-3mf".into(), "x.3mf".into()],
        _ => unreachable!(),
    };
    args.extend(loaded.iter().cloned());
    args
}

pub(super) fn check(
    root: &Path,
    (label, action, loaded, input, compare): (&str, &str, &[String], &Path, bool),
) {
    let args = args_for(action, loaded);
    let native = run(root, "native", &args, input);
    let ares = run(root, "ares", &args, input);
    let tag = format!("{label} {action} {root:?}");
    assert_eq!(ares.0, native.0, "exit {tag}");
    assert_eq!(ares.1, native.1, "stdout {tag}");
    assert_eq!(
        normalized_resource_path(&ares.2),
        normalized_resource_path(&native.2),
        "stderr {tag}"
    );
    let result_path = if action == "sl3" {
        "out/result.json"
    } else {
        "result.json"
    };
    if native.3.join(result_path).exists() || ares.3.join(result_path).exists() {
        compare_result_json(&tag, &native.3.join(result_path), &ares.3.join(result_path));
    }
    if !compare {
        return;
    }
    let label_path = root.join(format!("{label}-{action}"));
    std::fs::create_dir_all(&label_path).unwrap();
    match action {
        "set" => compare_settings_json(
            &label_path,
            &native.3.join("s.json"),
            &ares.3.join("s.json"),
        ),
        "e3" => compare_archive(&label_path, &native.3.join("x.3mf"), &ares.3.join("x.3mf")),
        "sl3" => {
            compare_gcode(
                &label_path,
                &native.3.join("out/plate_1.gcode"),
                &ares.3.join("out/plate_1.gcode"),
            );
            compare_archive(
                &label_path,
                &native.3.join("out/x.3mf"),
                &ares.3.join("out/x.3mf"),
            );
        }
        _ => compare_gcode(
            &label_path,
            &native.3.join("out/plate_1.gcode"),
            &ares.3.join("out/plate_1.gcode"),
        ),
    }
}

fn compare_result_json(label: &str, native: &Path, ares: &Path) {
    let expected =
        crate::native_wall_clock::result_comparison_bytes(&std::fs::read(native).unwrap());
    let actual = crate::native_wall_clock::result_comparison_bytes(&std::fs::read(ares).unwrap());
    assert!(
        expected == actual,
        "result.json differs: {label}\nN:{}\nA:{}",
        String::from_utf8_lossy(&expected),
        String::from_utf8_lossy(&actual)
    );
}

pub(super) fn normalized_resource_path(bytes: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    match text.split_once("/profiles/BBL/") {
        Some((_, rest)) => format!("@/profiles/BBL/{rest}").into_bytes(),
        None => bytes.to_vec(),
    }
}

pub(super) fn presets(prefix: &str, mode: &str, count: usize) -> Vec<String> {
    let (machine, process, filament) = profile(prefix);
    let mut args = Vec::new();
    match mode {
        "mach" => args.extend(["--load-settings".into(), machine]),
        "mp" => args.extend(["--load-settings".into(), format!("{machine};{process}")]),
        "proc" => args.extend(["--load-settings".into(), process]),
        "all" | "all2" => {
            let repeated = std::iter::repeat_n(filament, count)
                .collect::<Vec<_>>()
                .join(";");
            args.extend([
                "--load-settings".into(),
                format!("{machine};{process}"),
                "--load-filaments".into(),
                repeated,
            ]);
        }
        "fil" => args.extend(["--load-filaments".into(), filament]),
        _ => unreachable!(),
    }
    args
}

pub fn rewrite_project_settings(
    root: &Path,
    name: &str,
    source: &Path,
    edit: impl FnOnce(&mut serde_json::Map<String, Value>),
) -> PathBuf {
    let out = root.join(name);
    let mut edit = Some(edit);
    let mut source = ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut writer = ZipWriter::new(fs::File::create(&out).unwrap());
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let member_name = member.name().to_string();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if member_name == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&data).unwrap();
            edit.take().unwrap()(value.as_object_mut().unwrap());
            data = serde_json::to_vec(&value).unwrap();
        }
        writer
            .start_file(member_name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap();
    out
}
