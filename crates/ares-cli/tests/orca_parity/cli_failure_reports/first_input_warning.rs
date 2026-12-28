#![cfg(target_os = "linux")]

use std::fs;

use serde_json::json;

use super::helpers::{base_argv, compare_argv, fixture, temp_root};
use crate::runner::OrcaRunner;

fn write_named(root: &std::path::Path, name: &str, rel: &str) -> String {
    let path = root.join(name);
    fs::write(&path, fixture(rel)).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn first_project_substitutions_survive_second_input_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, extra, expect_strict) in [
        ("witness", &[][..], false),
        ("strict", &["--strict"][..], true),
        ("no-check", &["--no-check"][..], false),
    ] {
        let root = temp_root(&format!("cli-first-warning-{label}-"));
        let first = write_named(&root, "first.3mf", "project-settings/target-rearseam.3mf");
        let second = write_named(&root, "second.3mf", "arachne-fuzzy-f1/perlin-extrusion.3mf");
        let mut args = vec!["--outputdir", "out"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&[
            "--top-shell-layers",
            "5",
            "--print-sequence",
            "by layer",
            "--filament-colour",
            "#112233;#445566;#778899",
            "--min-save",
            &first,
            &second,
        ]);
        let argv = base_argv(&args);
        let evidence = compare_argv(&runner, &root, &argv, &[]);
        assert_eq!(evidence.code, Some(252), "{root:?}");
        assert_eq!(evidence.report["return_code"], -4, "{root:?}");
        assert_eq!(
            evidence.report["error_string"],
            "File list order to the slicer is invalid. Please make sure the 3mf in the first place.",
            "{root:?}"
        );
        assert_eq!(evidence.report["strict_mode"], expect_strict, "{root:?}");
        let warnings = evidence.report["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{root:?}");
        assert_eq!(warnings[0]["class"], "config_value_substituted");
        assert_eq!(warnings[0]["key"], "seam_position");
        assert_eq!(warnings[0]["old_value"], "rear");
        assert_eq!(warnings[0]["new_value"], "aligned");
        let stderr = String::from_utf8_lossy(&evidence.stderr);
        assert!(
            stderr.contains(
                "value \"rear\" for seam_position is not valid, using \"aligned\" instead"
            ),
            "{root:?}"
        );
        assert_eq!(evidence.inventory, ["out/", "out/result.json"], "{root:?}");
    }

    let root = temp_root("cli-first-warning-neighbour-");
    let first = write_named(&root, "first.3mf", "mesh-edge-pairing/cube-control.3mf");
    let second = write_named(&root, "second.3mf", "arachne-fuzzy-f1/perlin-extrusion.3mf");
    let argv = base_argv(&["--outputdir", "out", "--min-save", &first, &second]);
    let evidence = compare_argv(&runner, &root, &argv, &[]);
    assert_eq!(evidence.code, Some(252), "{root:?}");
    assert_eq!(evidence.report["return_code"], -4, "{root:?}");
    assert_eq!(evidence.report["warnings"], json!([]), "{root:?}");
    assert!(evidence.stderr.is_empty(), "{root:?}");
}
