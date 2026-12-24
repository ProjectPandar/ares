#![cfg(target_os = "linux")]

use std::{collections::BTreeSet, ffi::OsString, fs, path::Path};

use super::OrcaRunner;
use crate::{case_support::cli_run as run, golden, native_wall_clock::result_comparison_bytes};

pub(super) fn compare_cli(root: &Path, argv: &[OsString], runner: &OrcaRunner) {
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native exit at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    for cwd in [&native_cwd, &ares_cwd] {
        assert!(
            cwd.join("out/plate_1.gcode").is_file(),
            "missing G-code in {cwd:?}"
        );
        assert!(
            cwd.join("out/result.json").is_file(),
            "missing report in {cwd:?}"
        );
    }
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result report differs at {root:?}"
    );
    let [native_plates, ares_plates] = [&native_cwd, &ares_cwd].map(|cwd| gcode_files(cwd));
    assert_eq!(ares_plates, native_plates, "plates differ at {root:?}");
    for plate in native_plates {
        let native_gcode = fs::read(native_cwd.join("out").join(&plate)).unwrap();
        let ares_gcode = fs::read(ares_cwd.join("out").join(&plate)).unwrap();
        assert!(!native_gcode.is_empty(), "empty Native G-code at {root:?}");
        golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
            .unwrap_or_else(|difference| panic!("{plate:?} differs at {root:?}: {difference}"));
    }
}

fn gcode_files(cwd: &Path) -> BTreeSet<OsString> {
    fs::read_dir(cwd.join("out"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|ext| ext == "gcode")
        })
        .collect()
}
