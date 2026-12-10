use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::route_controls::{PROJECT_SETTINGS, member};
use super::{
    OrcaRunner, STL, ares_bin, args, artifacts_dir, compare_members, presets, run_success,
};

#[test]
fn cli_export_3mf_unsliced_stl_refresh_without_loaded_filaments_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let cases = [
        (
            "refresh-alone",
            args(
                None,
                Some("0"),
                None,
                &["--load-settings", &settings, "--uptodate"],
                &[&model],
            ),
            json!([]),
        ),
        (
            "refresh-settings",
            args(
                None,
                Some("0"),
                None,
                &[
                    "--load-settings",
                    &settings,
                    "--uptodate",
                    "--uptodate-settings",
                    &settings,
                ],
                &[&model],
            ),
            json!([]),
        ),
        (
            "refresh-filaments",
            args(
                None,
                Some("0"),
                None,
                &[
                    "--load-settings",
                    &settings,
                    "--uptodate",
                    "--uptodate-settings",
                    &settings,
                    "--uptodate-filaments",
                    &filament,
                ],
                &[&model],
            ),
            json!([]),
        ),
    ];
    compare_cases(&runner, &root, &cases);
}

#[test]
fn cli_export_3mf_unsliced_stl_refresh_controls_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let files = Some((settings.as_str(), filament.as_str()));
    let cases = [
        (
            "omitted",
            args(
                None,
                Some("0"),
                None,
                &["--load-settings", &settings],
                &[&model],
            ),
            json!(["1"]),
        ),
        (
            "inactive-settings",
            args(
                None,
                Some("0"),
                None,
                &[
                    "--load-settings",
                    &settings,
                    "--uptodate-settings",
                    &settings,
                ],
                &[&model],
            ),
            json!(["1"]),
        ),
        (
            "loaded-refresh",
            args(None, Some("0"), files, &["--uptodate"], &[&model]),
            json!(["1"]),
        ),
    ];
    compare_cases(&runner, &root, &cases);
}

fn compare_cases(runner: &OrcaRunner, root: &Path, cases: &[(&str, Vec<OsString>, Value)]) {
    for (case, argv, expected_self_index) in cases {
        let native = run_success(runner.bin(), root, &format!("native-{case}"), argv);
        let config: Value = serde_json::from_slice(member(&native.0, PROJECT_SETTINGS)).unwrap();
        assert_eq!(
            config["filament_self_index"], *expected_self_index,
            "{case} {root:?}"
        );
        let ares = run_success(ares_bin(), root, &format!("ares-{case}"), argv);
        assert_eq!(native.1, ares.1, "{case} {root:?}");
        assert_eq!(native.2, ares.2, "{case} {root:?}");
        compare_members(&native.0, &ares.0, &root.join(format!("ares-{case}")));
    }
}
