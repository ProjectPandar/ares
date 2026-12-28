#![cfg(target_os = "linux")]
//! Multi-input `--export-3mf` file-list table against Native.
#[path = "mixed_inputs/cases.rs"]
mod cases;
#[path = "mixed_inputs/support.rs"]
mod support;

use std::{ffi::OsString, fs, path::Path};

use crate::{artifacts, case_support::cli_no_check::run, runner::OrcaRunner};
use cases::{CASES, fixture, name};
use support::{box_obj, box_stl, collect, presets};

#[test]
fn mixed_input_lists_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("mixed-input-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let big_stl = box_stl(90.0);
    let big_obj = box_obj(90.0);
    for (index, case) in CASES.iter().enumerate() {
        let case_root = root.join(format!("case-{index:02}"));
        let (machine, process, filament) = presets(case.printer);
        let names: Vec<String> = case
            .files
            .iter()
            .enumerate()
            .map(|(i, key)| name(*key, i))
            .collect();
        let mut argv: Vec<OsString> =
            if matches!(case.files[0], cases::Key::Saved | cases::Key::Two) {
                Vec::new()
            } else {
                vec![
                    "--load-settings".into(),
                    format!("{};{}", machine.display(), process.display()).into(),
                    "--load-filaments".into(),
                    filament.into_os_string(),
                ]
            };
        if let Some(arrange) = case.arrange {
            argv.extend(["--arrange".into(), arrange.into()]);
        }
        if let Some(slice) = case.slice {
            argv.extend(["--slice".into(), slice.into()]);
        }
        argv.extend([
            "--outputdir".into(),
            "out".into(),
            "--export-3mf".into(),
            "out.3mf".into(),
        ]);
        argv.extend(names.iter().map(Into::into));
        let mut outputs = Vec::new();
        for (who, bin) in [
            ("native", runner.bin().as_path()),
            ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
        ] {
            let side = case_root.join(who);
            let cwd = side.join("cwd");
            fs::create_dir_all(&cwd).unwrap();
            for (name, key) in names.iter().zip(case.files) {
                let bytes = match key {
                    cases::Key::BigStl => big_stl.clone(),
                    cases::Key::BigObj => big_obj.clone(),
                    _ => fs::read(fixture(*key)).unwrap(),
                };
                fs::write(cwd.join(name), bytes).unwrap();
            }
            let output = run(bin, &side, "run", &argv);
            let cwd = side.join("run/cwd");
            outputs.push((output, collect(&cwd, &names)));
        }
        let ((native, native_files), (ares, ares_files)) = (&outputs[0], &outputs[1]);
        let label = format!(
            "{case:?} native={:?} ares={:?}",
            native.status.code(),
            ares.status.code()
        );
        assert_eq!(native.status.code(), ares.status.code(), "{label}");
        assert!(
            native_files.contains_key("out/result.json")
                && ares_files.contains_key("out/result.json"),
            "missing result.json: {label}"
        );
        let keys: std::collections::BTreeSet<_> =
            native_files.keys().chain(ares_files.keys()).collect();
        for key in keys {
            let (expected, actual) = (native_files.get(key), ares_files.get(key));
            assert_eq!(expected, actual, "{key} differs: {label}");
        }
    }
}
