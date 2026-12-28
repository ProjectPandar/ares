#![cfg(target_os = "linux")]

use super::helpers::{base_argv, compare_argv, fixture, temp_root, write_project};
use crate::runner::OrcaRunner;

fn slicedata_argv(input: &str, extra: &[&str]) -> Vec<String> {
    let mut args = vec![
        "--outputdir",
        "out",
        "--skip-objects",
        "1",
        "--export-slicedata",
        "slicedata_dir",
        "--slice",
        "0",
        "--uptodate",
        "--filament-colour",
        "#FF0000",
        "--print-sequence",
        "by object",
    ];
    args.extend_from_slice(extra);
    args.push(input);
    base_argv(&args)
}

#[test]
fn slicedata_failure_keeps_plate_warnings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, extra) in [
        ("witness", &[][..]),
        ("strict", &["--strict"][..]),
        ("no-check", &["--no-check"][..]),
    ] {
        let root = temp_root(&format!("cli-slicedata-warning-{label}-"));
        let input = write_project(&root, &fixture("seam-gap-fill-group-key/seam20.3mf"));
        let argv = slicedata_argv(input.to_str().unwrap(), extra);
        let evidence = compare_argv(&runner, &root, &argv, &[]);
        if label == "witness" {
            assert_eq!(evidence.code, Some(203), "{root:?}");
            assert_eq!(evidence.report["return_code"], -53, "{root:?}");
            assert_eq!(
                evidence.report["error_string"],
                "Failed creating directory when exporting cache data.",
                "{root:?}"
            );
            let warnings = evidence.report["warnings"].as_array().unwrap();
            assert_eq!(warnings.len(), 1, "{root:?}");
            assert_eq!(warnings[0]["class"], "slicing_warning_non_critical");
            assert!(
                warnings[0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("floating cantilever"),
                "{root:?}"
            );
            assert_eq!(
                evidence.inventory,
                ["out/", "out/plate_1.gcode", "out/result.json"],
                "{root:?}"
            );
        } else if label == "strict" {
            let warnings = evidence.report["warnings"].as_array().unwrap();
            assert!(!warnings.is_empty(), "{root:?}");
            assert_eq!(evidence.report["strict_mode"], true, "{root:?}");
        } else {
            assert_eq!(evidence.code, Some(203), "{root:?}");
            assert_eq!(evidence.report["return_code"], -53, "{root:?}");
            assert_eq!(
                evidence.report["warnings"].as_array().unwrap().len(),
                1,
                "{root:?}"
            );
        }
    }

    let root = temp_root("cli-slicedata-warning-neighbour-");
    let input = write_project(&root, &fixture("seam-gap-fill-group-key/seam20.3mf"));
    let argv = base_argv(&[
        "--outputdir",
        "out",
        "--slice",
        "1",
        "--export-3mf",
        "missing-dir/model.3mf",
        input.to_str().unwrap(),
    ]);
    let evidence = compare_argv(&runner, &root, &argv, &[]);
    assert_eq!(evidence.code, Some(243), "{root:?}");
    assert_eq!(evidence.report["warnings"].as_array().unwrap().len(), 1);
}
