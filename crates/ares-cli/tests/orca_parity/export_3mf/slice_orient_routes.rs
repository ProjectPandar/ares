//! Saved sliced orient and plain sliced min-save route comparisons.
use std::fs;
use std::path::Path;

use super::super::OrcaRunner;
use super::plain_multi_support::{export, matches_native, plain_b, presets, saved_asymmetric};
use crate::case_support::export_3mf_sliced::compare_sliced_archives;
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;

#[test]
fn saved_slice_orient_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let saved = saved_asymmetric(&runner, root);
    let files: &[(&str, &[u8])] = &[("saved.3mf", &saved)];
    for selector in ["1", "0"] {
        let base = root.join(format!("saved-orient-{selector}"));
        let argv = [
            "--slice",
            selector,
            "--orient",
            "1",
            "--export-3mf",
            "out.3mf",
            "saved.3mf",
        ];
        let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
        let (ares, ares_dir) = export(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert!(
            native.status.success(),
            "Native saved orient {selector}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares saved orient {selector}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json saved orient {selector}"
        );
        compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
    }
}

#[test]
fn plain_slice_zero_min_save_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = plain_b();
    let (settings, filament) = presets(root);
    let files: &[(&str, &[u8])] = &[("model.3mf", &input)];
    let base = root.join("plain-min-save");
    let argv = [
        "--slice",
        "0",
        "--min-save",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
        "--export-3mf",
        "out.3mf",
        "model.3mf",
    ];
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        native.status.success(),
        "Native plain min-save: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert!(
        ares.status.success(),
        "Ares plain min-save: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json plain min-save"
    );
    compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
}

#[test]
fn plain_range_orient_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = plain_b();
    let (settings, filament) = presets(root);
    matches_native(
        root,
        &runner,
        "plain-range-orient",
        &[
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "--slice",
            "2",
            "--orient",
            "1",
        ],
        &[("model.3mf", &input)],
    );
}

#[test]
fn saved_slice_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let saved = fs::read(
        repo_root().join("tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf"),
    )
    .unwrap();
    let files: &[(&str, &[u8])] = &[("two.3mf", &saved)];
    for (case, args) in [
        (
            "saved-arrange-slice-1",
            vec!["--slice", "1", "--arrange", "1"],
        ),
        (
            "saved-arrange-orient-rotations",
            vec![
                "--slice",
                "1",
                "--arrange",
                "1",
                "--orient",
                "1",
                "--allow-rotations",
            ],
        ),
        (
            "saved-arrange-slice-0",
            vec!["--slice", "0", "--arrange", "1"],
        ),
    ] {
        let base = root.join(case);
        let argv: Vec<&str> = args
            .iter()
            .copied()
            .chain(["--export-3mf", "out.3mf", "two.3mf"])
            .collect();
        let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
        assert!(
            native.status.success(),
            "Native {case}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let (ares, ares_dir) = export(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert!(
            ares.status.success(),
            "Ares {case}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {case}"
        );
        compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
    }
}
