#![cfg(target_os = "linux")]

use std::path::Path;

use super::helpers::{base_argv, compare_argv, fixture, temp_root, write_project};
use crate::runner::OrcaRunner;

const MESSAGE: &str = "No object can be printed. It may be too small.";

#[test]
fn by_object_without_first_extruder_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, extra) in [
        ("witness", &[][..]),
        ("strict", &["--strict"][..]),
        ("no-check", &["--no-check"][..]),
    ] {
        let root = temp_root(&format!("cli-object-too-small-{label}-"));
        let input = write_project(&root, &fixture("cli-failure-reports/object-too-small.3mf"));
        let mut args = vec!["--outputdir", "out", "--slice", "0"];
        args.extend_from_slice(extra);
        let input_str = input.to_str().unwrap();
        let mut argv = base_argv(&args);
        argv.push(input_str.to_owned());
        let evidence = compare_argv(&runner, &root, &argv, &[]);
        assert_eq!(evidence.code, Some(156), "{root:?}");
        assert_eq!(evidence.report["return_code"], -100, "{root:?}");
        assert_eq!(evidence.report["plate_index"], 1, "{root:?}");
        assert_eq!(
            String::from_utf8_lossy(&evidence.stderr).trim_end(),
            MESSAGE,
            "{root:?}"
        );
        assert_eq!(evidence.inventory, ["out/", "out/result.json"], "{root:?}");
    }

    let root = temp_root("cli-object-too-small-neighbour-");
    let input = write_project(
        &root,
        &fixture("belt-placement/ir3-v2-two-part-copies-by-object-slot2.3mf"),
    );
    let argv = base_argv(&[
        "--outputdir",
        "out",
        "--slice",
        "0",
        input.to_str().unwrap(),
    ]);
    let evidence = compare_argv(&runner, &root, &argv, &[]);
    assert_eq!(evidence.code, Some(0), "{root:?}");
    assert_eq!(evidence.report["return_code"], 0, "{root:?}");
    assert!(
        evidence.inventory.contains(&"out/plate_1.gcode".to_owned()),
        "{root:?}"
    );
    assert!(Path::new(&root).join("ares/cwd/out/result.json").exists());
}
