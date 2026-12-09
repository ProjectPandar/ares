use std::fs;

use super::{
    OrcaRunner, STL, ares_bin, args, artifacts_dir, cli_inventory, compare_members, invoke,
    presets, result_comparison_bytes, run_success,
};

#[test]
fn cli_unsliced_stl_ground_control() {
    compare_ground_pose(&[]);
}

#[test]
fn cli_unsliced_stl_ground_largest() {
    compare_ground_pose(&["--ground-largest-face"]);
}

#[test]
fn cli_unsliced_stl_ground_normal() {
    compare_ground_pose(&["--ground-face-normal=1,0,0"]);
}

fn compare_ground_pose(selector: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let argv = |extra| {
        args(
            None,
            Some("0"),
            Some((&settings, &filament)),
            extra,
            &[&model],
        )
    };
    let expected = run_success(runner.bin(), &root, "native", &argv(selector));
    assert_eq!(expected.0.len(), 9, "{root:?}");
    assert!(expected.0.iter().all(|(name, _)| !name.contains(".gcode")));
    if !selector.is_empty() {
        let control = run_success(runner.bin(), &root, "native-control", &argv(&[]));
        assert_eq!(control.0.len(), expected.0.len(), "{root:?}");
        let changed: Vec<_> = control
            .0
            .iter()
            .zip(&expected.0)
            .filter_map(|((name, before), (other, after))| {
                assert_eq!(name, other, "{root:?}");
                (before != after).then_some(name.as_str())
            })
            .collect();
        assert_eq!(changed, ["3D/3dmodel.model"], "{root:?}");
    }
    let actual = run_success(ares_bin(), &root, "ares", &argv(selector));
    assert_eq!(expected.1, actual.1, "{root:?}");
    assert_eq!(expected.2, actual.2, "{root:?}");
    compare_members(&expected.0, &actual.0, &root.join("ares"));
}

#[test]
fn cli_unsliced_stl_ground_point_miss() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let argv = args(
        None,
        Some("0"),
        Some((&settings, &filament)),
        &["--ground-face-point=100,100,100"],
        &[&model],
    );
    let expected = invoke(runner.bin(), &root, "native", &argv);
    let native = root.join("native/cwd");
    assert_eq!(expected.status.code(), Some(254), "{root:?}");
    assert_eq!(cli_inventory(&native.join("out")), ["result.json"]);
    let report = |cwd: &std::path::Path| {
        result_comparison_bytes(&fs::read(cwd.join("out/result.json")).unwrap())
    };
    let diagnose = |cwd: &std::path::Path| {
        let log = fs::read_to_string(cwd.join("diagnostics.log")).unwrap();
        assert!(
            log.contains("ground_face_point: no face of any object contains the point"),
            "{cwd:?}"
        );
    };
    let native_report = report(&native);
    let parsed: serde_json::Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(parsed["return_code"], -2, "{root:?}");
    diagnose(&native);

    let actual = invoke(ares_bin(), &root, "ares", &argv);
    let ares = root.join("ares/cwd");
    assert_eq!(actual.status.code(), expected.status.code(), "{root:?}");
    assert_eq!(actual.stdout, expected.stdout, "{root:?}");
    assert_eq!(actual.stderr, expected.stderr, "{root:?}");
    assert_eq!(cli_inventory(&ares.join("out")), ["result.json"]);
    assert_eq!(report(&ares), native_report, "{root:?}");
    diagnose(&ares);
}
