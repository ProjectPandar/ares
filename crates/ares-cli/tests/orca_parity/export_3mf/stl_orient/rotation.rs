use std::fs;

use super::{
    STL, ares_bin, args, artifacts_dir, assert_pose_change, compare_members, presets, run_success,
};
use crate::OrcaRunner;

#[test]
fn cli_export_3mf_unsliced_stl_rotation_matches_native_pose() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let cases = [
        ("omitted", &[][..]),
        ("rotate-z-30", &["--rotate", "30"][..]),
        ("rotate-z-90", &["--rotate", "90"][..]),
    ];
    let mut native = Vec::new();
    for (label, extra) in cases {
        let argv = args(
            Some("0"),
            Some("0"),
            Some((&settings, &filament)),
            extra,
            &[&model],
        );
        native.push(run_success(
            runner.bin(),
            &root,
            &format!("native-{label}"),
            &argv,
        ));
    }
    assert_pose_change(&native[0], &native[1], &root);
    assert_pose_change(&native[0], &native[2], &root);

    for ((label, extra), expected) in cases.into_iter().zip(native) {
        let argv = args(
            Some("0"),
            Some("0"),
            Some((&settings, &filament)),
            extra,
            &[&model],
        );
        let run_name = format!("ares-{label}");
        let actual = run_success(ares_bin(), &root, &run_name, &argv);
        compare_members(&expected.0, &actual.0, &root.join(run_name));
        assert_eq!(expected.1, actual.1, "{root:?}");
        assert_eq!(expected.2, actual.2, "{root:?}");
    }
}
