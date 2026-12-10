use std::fs;

use super::{
    STL, ares_bin, args, artifacts_dir, assert_pose_change, compare_members, presets, run_success,
};
use crate::OrcaRunner;

fn run_ordered_transform_case(label: &str, extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let control = args(
        Some("0"),
        Some("0"),
        Some((&settings, &filament)),
        &[],
        &[&model],
    );
    let native_control = run_success(runner.bin(), &root, "native-omitted", &control);
    let transform = args(
        Some("0"),
        Some("0"),
        Some((&settings, &filament)),
        extra,
        &[&model],
    );
    let native_transform = run_success(runner.bin(), &root, &format!("native-{label}"), &transform);
    assert_pose_change(&native_control, &native_transform, &root);

    let run_name = format!("ares-{label}");
    let actual = run_success(ares_bin(), &root, &run_name, &transform);
    compare_members(&native_transform.0, &actual.0, &root.join(run_name));
    assert_eq!(native_transform.1, actual.1, "{root:?}");
    assert_eq!(native_transform.2, actual.2, "{root:?}");
}

#[test]
fn cli_export_3mf_unsliced_stl_rotate_then_scale_matches_native() {
    run_ordered_transform_case("rotate-scale", &["--rotate", "30", "--scale", "1.5"]);
}

#[test]
fn cli_export_3mf_unsliced_stl_scale_then_rotate_matches_native() {
    run_ordered_transform_case("scale-rotate", &["--scale", "1.5", "--rotate", "30"]);
}
