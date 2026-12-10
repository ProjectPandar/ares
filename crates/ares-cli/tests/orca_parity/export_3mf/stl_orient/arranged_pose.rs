use std::fs;

use super::{
    OrcaRunner, STL, ares_bin, args, artifacts_dir, compare_members, presets,
    route_controls::second_filament, run_success,
};

#[test]
fn cli_unsliced_stl_arranged_pose_control() {
    compare(&[]);
}

#[test]
fn cli_unsliced_stl_arranged_pose_modifiers() {
    compare(&["--allow-rotations", "--align-to-y-axis=0"]);
}

#[test]
fn cli_unsliced_stl_arranged_pose_grounded() {
    compare(&["--ground-largest-face"]);
}

fn compare(extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let second = second_filament(&root, &filament);
    let filaments = format!("{filament};{}", second.display());
    let argv = |extra| {
        args(
            None,
            Some("1"),
            Some((&settings, &filaments)),
            extra,
            &[&model],
        )
    };
    let native = run_success(runner.bin(), &root, "native", &argv(extra));
    assert_eq!(native.0.len(), 9, "{root:?}");
    assert!(native.0.iter().all(|(name, _)| !name.contains(".gcode")));
    if !extra.is_empty() {
        let control = run_success(runner.bin(), &root, "native-control", &argv(&[]));
        assert_eq!(control.0.len(), native.0.len(), "{root:?}");
        assert_eq!(control.1, native.1, "{root:?}");
        assert_eq!(control.2, native.2, "{root:?}");
        let changed: Vec<_> = control
            .0
            .iter()
            .zip(&native.0)
            .filter_map(|((name, before), (after_name, after))| {
                assert_eq!(name, after_name, "{root:?}");
                (before != after).then_some(name.as_str())
            })
            .collect();
        assert_eq!(changed, ["3D/3dmodel.model"], "{root:?}");
    }
    let actual = run_success(ares_bin(), &root, "ares", &argv(extra));
    assert_eq!(native.1, actual.1, "{root:?}");
    assert_eq!(native.2, actual.2, "{root:?}");
    compare_members(&native.0, &actual.0, &root.join("ares"));
}
