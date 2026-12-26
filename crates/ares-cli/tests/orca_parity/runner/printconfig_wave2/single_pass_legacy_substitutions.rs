use std::{ffi::OsString, fs};

use serde_json::json;

use super::{
    PROJECT_SETTINGS, SAVED_PROJECT, STL_DIR, edit_project_settings_json,
    normalize_stderr_warnings, read_json_map, rewrite_3mf_member, run_both, work_root,
    write_edited_presets,
};
use crate::runner::{OrcaRunner, repo_root};

fn argv(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn project_settings_ironing_direction_negative_does_not_chain() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let base = repo_root().join(SAVED_PROJECT);
    for (label, remove) in [
        ("with-existing-angle", &[][..]),
        ("without-existing-angle", &["ironing_angle"][..]),
    ] {
        let project = rewrite_3mf_member(&base, PROJECT_SETTINGS, |bytes| {
            edit_project_settings_json(
                bytes.unwrap(),
                &[("ironing_direction", json!("-45"))],
                remove,
            )
        });
        for (mode, args, check_settings) in [
            (
                "slice",
                &["--slice", "0", "--outputdir", "out", "input.3mf"][..],
                false,
            ),
            (
                "export-settings",
                &[
                    "--export-settings",
                    "out/settings.json",
                    "--outputdir",
                    "out",
                    "input.3mf",
                ][..],
                true,
            ),
        ] {
            let root = work_root(&format!("pcw2-ironing-{label}-{mode}-"));
            let (native, ares) = run_both(&runner, &root, &argv(args), "out/result.json", |cwd| {
                fs::write(cwd.join("input.3mf"), &project).unwrap();
            });
            assert_eq!(
                ares.code, native.code,
                "{label}/{mode} exit code in {root:?}"
            );
            assert_eq!(
                normalize_stderr_warnings(&ares.stderr),
                normalize_stderr_warnings(&native.stderr),
                "{label}/{mode} stderr in {root:?}"
            );
            assert_eq!(
                ares.result_json, native.result_json,
                "{label}/{mode} result.json in {root:?}"
            );
            if check_settings && native.code == Some(0) {
                let n_map = read_json_map(&native.cwd.join("out/settings.json"));
                let a_map = read_json_map(&ares.cwd.join("out/settings.json"));
                assert_eq!(
                    a_map.get("ironing_angle"),
                    n_map.get("ironing_angle"),
                    "{label}/{mode} exported ironing_angle in {root:?}"
                );
            }
        }
    }
}

#[test]
fn load_settings_ironing_direction_negative_does_not_chain() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stl = repo_root().join(STL_DIR).join("cube10.stl");
    let stl_str = stl.to_str().unwrap();
    for (mode, args, check_settings) in [
        (
            "slice",
            vec![
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "--slice",
                "0",
                "--outputdir",
                "out",
                stl_str,
            ],
            false,
        ),
        (
            "export-settings",
            vec![
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "--export-settings",
                "out/settings.json",
                "--outputdir",
                "out",
                stl_str,
            ],
            true,
        ),
    ] {
        let root = work_root(&format!("pcw2-ls-ironing-{mode}-"));
        let (native, ares) = run_both(&runner, &root, &argv(&args), "out/result.json", |cwd| {
            write_edited_presets(
                cwd,
                &[("ironing_direction", json!("-45"))],
                &["ironing_angle"],
            );
        });
        assert_eq!(
            ares.code, native.code,
            "load-settings/{mode} exit code in {root:?}"
        );
        assert_eq!(
            normalize_stderr_warnings(&ares.stderr),
            normalize_stderr_warnings(&native.stderr),
            "load-settings/{mode} stderr in {root:?}"
        );
        assert_eq!(
            ares.result_json, native.result_json,
            "load-settings/{mode} result.json in {root:?}"
        );
        if check_settings && native.code == Some(0) {
            let n_map = read_json_map(&native.cwd.join("out/settings.json"));
            let a_map = read_json_map(&ares.cwd.join("out/settings.json"));
            assert_eq!(
                a_map.get("ironing_angle"),
                n_map.get("ironing_angle"),
                "load-settings/{mode} exported ironing_angle in {root:?}"
            );
        }
    }
}

#[test]
fn project_settings_legacy_preceding_modern_keeps_substitution() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let base = repo_root().join(SAVED_PROJECT);
    type PsSubCase<'a> = (&'a str, &'a [(&'a str, serde_json::Value)], &'a [&'a str]);
    let cases: &[PsSubCase<'_>] = &[
        (
            "counterbole-before-counterbore",
            &[
                ("counterbole_hole_bridging", json!("bridges")),
                ("counterbore_hole_bridging", json!("none")),
            ],
            &[],
        ),
        (
            "timelapse-no-toolhead-before-modern",
            &[
                ("timelapse_no_toolhead", json!("2")),
                ("timelapse_type", json!("0")),
            ],
            &[],
        ),
        (
            "timelapse-no-toolhead-standalone",
            &[("timelapse_no_toolhead", json!("2"))],
            &["timelapse_type"],
        ),
    ];
    for (label, set, remove) in cases {
        let project = rewrite_3mf_member(&base, PROJECT_SETTINGS, |bytes| {
            edit_project_settings_json(bytes.unwrap(), set, remove)
        });
        let root = work_root(&format!("pcw2-ps-sub-{label}-"));
        let args = argv(&[
            "--export-settings",
            "out/settings.json",
            "--outputdir",
            "out",
            "input.3mf",
        ]);
        let (native, ares) = run_both(&runner, &root, &args, "out/result.json", |cwd| {
            fs::write(cwd.join("input.3mf"), &project).unwrap();
        });
        assert_eq!(ares.code, native.code, "{label} exit code in {root:?}");
        assert_eq!(
            normalize_stderr_warnings(&ares.stderr),
            normalize_stderr_warnings(&native.stderr),
            "{label} stderr in {root:?}"
        );
        assert_eq!(
            ares.result_json, native.result_json,
            "{label} result.json in {root:?}"
        );
    }
}

#[test]
fn load_settings_legacy_preceding_modern_keeps_substitution() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stl = repo_root().join(STL_DIR).join("cube10.stl");
    let stl_str = stl.to_str().unwrap();
    for (mode, args) in [
        (
            "export-settings",
            vec![
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "--export-settings",
                "out/settings.json",
                "--outputdir",
                "out",
                stl_str,
            ],
        ),
        (
            "slice",
            vec![
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "--slice",
                "0",
                "--outputdir",
                "out",
                stl_str,
            ],
        ),
    ] {
        let root = work_root(&format!("pcw2-ls-sub-{mode}-"));
        let (native, ares) = run_both(&runner, &root, &argv(&args), "out/result.json", |cwd| {
            write_edited_presets(
                cwd,
                &[
                    ("counterbole_hole_bridging", json!("bridges")),
                    ("counterbore_hole_bridging", json!("none")),
                ],
                &[],
            );
        });
        assert_eq!(
            ares.code, native.code,
            "ls-sub/{mode} exit code in {root:?}"
        );
        assert_eq!(
            normalize_stderr_warnings(&ares.stderr),
            normalize_stderr_warnings(&native.stderr),
            "ls-sub/{mode} stderr in {root:?}"
        );
        assert_eq!(
            ares.result_json, native.result_json,
            "ls-sub/{mode} result.json in {root:?}"
        );
    }
}
