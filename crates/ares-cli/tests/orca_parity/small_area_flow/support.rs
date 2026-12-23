use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    case_support::{
        cli_no_check::{inventory, run},
        direct_stl_slice::normalized_gcode,
    },
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

use super::{ARES, ENABLE, MODEL, SETTINGS};

pub(super) fn patched(base: &[u8], enabled: &str, model: &Value) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == SETTINGS {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings[ENABLE] = json!(enabled);
            settings[MODEL] = model.clone();
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

pub(super) struct Case<'a> {
    pub(super) name: &'a str,
    pub(super) base: &'a [u8],
    pub(super) enabled: &'a str,
    pub(super) model: Value,
    pub(super) extra: &'a [&'a str],
    pub(super) code: i32,
    pub(super) stdout: &'a str,
    pub(super) stderr: &'a str,
    pub(super) files: &'a [&'a str],
}

pub(super) fn run_case(case: &Case<'_>) -> PathBuf {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return PathBuf::new();
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("native-saf-{}-", case.name))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, patched(case.base, case.enabled, &case.model)).unwrap();
    let mut argv: Vec<OsString> = ["--debug", "0", "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .collect();
    if !case.extra.contains(&"--slice") {
        argv.extend(["--slice", "1"].map(OsString::from));
    }
    argv.extend(case.extra.iter().map(OsString::from));
    argv.push(input.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(ARES), &root, "ares", &argv);
    for (label, output) in [("native", &native), ("ares", &ares)] {
        assert_eq!(
            output.status.code(),
            Some(case.code),
            "{label} {}: {}",
            case.name,
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            std::str::from_utf8(&output.stdout).unwrap(),
            case.stdout,
            "{label} stdout {}",
            case.name
        );
        assert_eq!(
            std::str::from_utf8(&output.stderr).unwrap(),
            case.stderr,
            "{label} stderr {}",
            case.name
        );
    }
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&native_cwd), case.files, "{}", case.name);
    assert_eq!(inventory(&ares_cwd), case.files, "{}", case.name);
    let native_result = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_result = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_result) == result_comparison_bytes(&native_result),
        "complete result.json differs for {} at {root:?}",
        case.name
    );
    if case.files.contains(&"out/plate_1.gcode") {
        assert!(
            normalized_gcode(&ares_cwd.join("out/plate_1.gcode"))
                == normalized_gcode(&native_cwd.join("out/plate_1.gcode")),
            "complete G-code differs for {} at {root:?}",
            case.name
        );
    }
    root
}
