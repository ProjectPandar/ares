#![cfg(target_os = "linux")]

use super::helpers::{base_argv, compare_argv, fixture, temp_root, write_project};
use crate::runner::OrcaRunner;

fn assert_invalid_plate(evidence: &super::helpers::NativeEvidence, root: &std::path::Path) {
    assert_eq!(evidence.code, Some(254), "{root:?}");
    assert_eq!(evidence.report["return_code"], -2, "{root:?}");
    assert_eq!(
        evidence.report["error_string"], "Invalid parameters to the slicer.",
        "{root:?}"
    );
}

#[test]
fn failed_export_3mf_reports_beside_outputdir() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, export_name, extra) in [
        ("folder", "nested/model.3mf", None),
        ("strict", "nested/model.3mf", Some("--strict")),
        ("no-check", "nested/model.3mf", Some("--no-check")),
        ("plain", "model.3mf", None),
    ] {
        let root = temp_root(&format!("cli-export-3mf-path-{label}-"));
        let input = write_project(&root, &fixture("seam-gap-fill-group-key/seam20.3mf"));
        let mut args = vec!["--outputdir", "out"];
        if let Some(flag) = extra {
            args.push(flag);
        }
        args.extend_from_slice(&[
            "--slice",
            "2",
            "--export-3mf",
            export_name,
            input.to_str().unwrap(),
        ]);
        let argv = base_argv(&args);
        let dirs: &[&str] = if label == "plain" {
            &[]
        } else {
            &["out/nested"]
        };
        let evidence = compare_argv(&runner, &root, &argv, dirs);
        assert_invalid_plate(&evidence, &root);
        assert!(
            evidence.inventory.contains(&"out/result.json".to_owned()),
            "{root:?}"
        );
        assert!(
            evidence
                .inventory
                .iter()
                .all(|path| !path.ends_with("nested/result.json")),
            "{root:?}"
        );
    }

    let root = temp_root("cli-export-3mf-path-absolute-");
    let input = write_project(&root, &fixture("seam-gap-fill-group-key/seam20.3mf"));
    let absolute = root.join("cwd/abs/model.3mf");
    let argv = base_argv(&[
        "--slice",
        "2",
        "--export-3mf",
        absolute.to_str().unwrap(),
        input.to_str().unwrap(),
    ]);
    let evidence = compare_argv(&runner, &root, &argv, &["abs"]);
    assert_invalid_plate(&evidence, &root);
    assert!(
        evidence.inventory.contains(&"result.json".to_owned()),
        "{root:?}"
    );
    assert!(
        evidence
            .inventory
            .iter()
            .all(|path| !path.ends_with("abs/result.json")),
        "{root:?}"
    );
}
