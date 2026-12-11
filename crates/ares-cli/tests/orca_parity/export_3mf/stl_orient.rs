use std::{ffi::OsString, fs, path::Path, process::Output};

use serde_json::{Value, json};

use super::archive_members;
use crate::{
    OrcaRunner, artifacts,
    case_support::{cli_inventory, cli_no_check::run},
    golden::first_difference,
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
};

const STL: &[u8] = include_bytes!("../../../../../tests/parity/stl-export-orient/fresh.stl");

#[path = "stl_orient/arrange_modifiers.rs"]
mod arrange_modifiers;
#[path = "stl_orient/arranged_pose.rs"]
mod arranged_pose;
#[path = "stl_orient/ground.rs"]
mod ground;
#[path = "stl_orient/multi_transform.rs"]
mod multi_transform;
#[path = "stl_orient/refresh.rs"]
mod refresh;
#[path = "stl_orient/rotation.rs"]
mod rotation;
#[path = "stl_orient/route_controls.rs"]
mod route_controls;
#[path = "stl_orient/scale.rs"]
mod scale;
#[path = "stl_orient/settings_overlay.rs"]
mod settings_overlay;

type Members = Vec<(String, Vec<u8>)>;
type Success = (Members, Vec<u8>, Vec<u8>);

#[test]
fn cli_export_3mf_unsliced_stl_auto_orient_matches_native_pose() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let cases = [
        ("omitted", None),
        ("disabled", Some("0")),
        ("forced", Some("1")),
    ];
    let mut native = Vec::new();
    for (label, mode) in cases {
        let argv = args(
            mode,
            Some("0"),
            Some((&settings, &filament)),
            &[],
            &[&model],
        );
        native.push(run_success(
            runner.bin(),
            &root,
            &format!("native-{label}"),
            &argv,
        ));
    }
    compare_members(&native[0].0, &native[1].0, &root);
    assert_pose_change(&native[0], &native[2], &root);

    for ((label, mode), (members, report, stdout)) in cases.into_iter().zip(native) {
        let argv = args(
            mode,
            Some("0"),
            Some((&settings, &filament)),
            &[],
            &[&model],
        );
        let run_name = format!("ares-{label}");
        let (actual, ares_report, ares_stdout) = run_success(ares_bin(), &root, &run_name, &argv);
        compare_members(&members, &actual, &root.join(run_name));
        assert_eq!(report, ares_report, "{root:?}");
        if mode != Some("1") {
            assert_eq!(stdout, ares_stdout, "{root:?}");
        }
    }
}

#[test]
fn cli_export_3mf_unsliced_stl_ground_then_auto_orient_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let cases = [
        ("ground-orient", ["--ground-largest-face", "--orient", "1"]),
        ("orient-ground", ["--orient", "1", "--ground-largest-face"]),
    ];
    let native = cases.map(|(label, order)| {
        let argv = composed_args(&order, &settings, &filament, &model);
        run_success(runner.bin(), &root, &format!("native-{label}"), &argv)
    });
    compare_members(&native[0].0, &native[1].0, &root);
    assert_eq!(native[0].1, native[1].1, "{root:?}");
    assert_eq!(native[0].2, native[1].2, "{root:?}");

    for ((label, order), (members, report, _stdout)) in cases.into_iter().zip(native) {
        let argv = composed_args(&order, &settings, &filament, &model);
        let run_name = format!("ares-{label}");
        let (actual, ares_report, _ares_stdout) = run_success(ares_bin(), &root, &run_name, &argv);
        compare_members(&members, &actual, &root.join(run_name));
        assert_eq!(report, ares_report, "{root:?}");
    }
}

fn assert_pose_change(before: &Success, after: &Success, root: &Path) {
    assert_eq!(before.0.len(), 9, "{root:?}");
    assert_eq!(after.0.len(), 9, "{root:?}");
    assert!(
        before
            .0
            .iter()
            .any(|(name, _)| name.starts_with("3D/Objects/")),
        "{root:?}"
    );
    assert_eq!(before.1, after.1, "{root:?}");
    let changed: Vec<_> = before
        .0
        .iter()
        .zip(&after.0)
        .filter_map(|((name, bytes), (other, actual))| {
            assert_eq!(name, other, "{root:?}");
            (bytes != actual).then_some(name.as_str())
        })
        .collect();
    assert_eq!(
        changed,
        ["3D/3dmodel.model", "Metadata/model_settings.config"],
        "{root:?}"
    );
}

#[test]
fn cli_export_3mf_unsliced_stl_auto_orient_keeps_other_rejections() {
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    let second_model = root.join("other.stl");
    let saved = root.join("input.3mf");
    fs::write(&model, STL).unwrap();
    fs::write(&second_model, STL).unwrap();
    fs::write(&saved, super::synthetic_3mf()).unwrap();
    let (settings, filament) = presets(&root);
    let files = Some((settings.as_str(), filament.as_str()));
    let cases = [
        (
            "default-arrange",
            args(Some("1"), None, files, &[], &[&model]),
        ),
        (
            "forced-arrange",
            args(Some("1"), Some("1"), files, &[], &[&model]),
        ),
        (
            "sliced",
            args(Some("1"), Some("0"), files, &["--slice", "0"], &[&model]),
        ),
        ("3mf", args(Some("1"), Some("0"), files, &[], &[&saved])),
        (
            "refresh-without-loads",
            args(
                Some("1"),
                Some("0"),
                None,
                &[
                    "--uptodate",
                    "--uptodate-settings",
                    &settings,
                    "--uptodate-filaments",
                    &filament,
                ],
                &[&model],
            ),
        ),
        ("auto", args(Some("2"), Some("0"), files, &[], &[&model])),
    ];
    for (case, argv) in cases {
        let output = invoke(ares_bin(), &root, case, &argv);
        let out = root.join(case).join("cwd/out");
        assert_eq!(output.status.code(), Some(254), "{out:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("unsupported 3MF export option --orient"),
            "{out:?}: {output:?}"
        );
        assert_eq!(cli_inventory(&out), ["result.json"], "{out:?}");
        let report: Value =
            serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], -2, "{out:?}");
    }
    for mode in ["0", "1"] {
        let case = format!("multiple-{mode}");
        let argv = args(Some(mode), Some("0"), files, &[], &[&model, &second_model]);
        let output = invoke(ares_bin(), &root, &case, &argv);
        let out = root.join(case).join("cwd/out");
        assert_eq!(output.status.code(), Some(243), "{out:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("3MF export requires exactly one input model"),
            "{out:?}: {output:?}"
        );
        assert_eq!(cli_inventory(&out), ["result.json"], "{out:?}");
    }
    let rotate = args(
        Some("1"),
        Some("0"),
        files,
        &["--rotate-x", "10"],
        &[&model],
    );
    let output = invoke(ares_bin(), &root, "rotate", &rotate);
    assert_eq!(output.status.code(), Some(2), "{root:?}: {output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(
            "--rotate-x requires a saved 3MF with --slice and --outputdir, without preset replacement, refresh, or export, or one STL with loaded presets, --slice 0 and --outputdir, without export, unit conversion, or ground-face selection"
        ),
        "{root:?}: {output:?}"
    );
    assert!(
        cli_inventory(&root.join("rotate/cwd/out")).is_empty(),
        "{root:?}"
    );
}

fn ares_bin() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_ares"))
}

fn artifacts_dir() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("unsliced-stl-export-orient-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn presets(root: &Path) -> (String, String) {
    let presets = preset_files(root, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut machine: Value = serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
    machine["printable_area"] = json!(["-110x-110", "110x-110", "110x110", "-110x110"]);
    fs::write(&presets[0], serde_json::to_vec_pretty(&machine).unwrap()).unwrap();
    (presets[..2].join(";"), presets[2].clone())
}

fn args(
    orient: Option<&str>,
    arrange: Option<&str>,
    presets: Option<(&str, &str)>,
    extra: &[&str],
    models: &[&Path],
) -> Vec<OsString> {
    let mut args = vec!["--debug", "3", "--logfile", "diagnostics.log"];
    if let Some(arrange) = arrange {
        args.extend(["--arrange", arrange]);
    }
    if let Some(orient) = orient {
        args.extend(["--orient", orient]);
    }
    if let Some((settings, filament)) = presets {
        args.extend(["--load-settings", settings, "--load-filaments", filament]);
    }
    args.extend_from_slice(extra);
    args.extend(["--outputdir", "out", "--export-3mf", "project.3mf"]);
    args.into_iter()
        .map(OsString::from)
        .chain(models.iter().map(OsString::from))
        .collect()
}

fn composed_args(order: &[&str; 3], settings: &str, filament: &str, model: &Path) -> Vec<OsString> {
    [
        [
            "--debug",
            "3",
            "--logfile",
            "diagnostics.log",
            "--arrange",
            "0",
        ]
        .as_slice(),
        order,
        [
            "--load-settings",
            settings,
            "--load-filaments",
            filament,
            "--outputdir",
            "out",
            "--export-3mf",
            "project.3mf",
        ]
        .as_slice(),
    ]
    .into_iter()
    .flatten()
    .copied()
    .map(OsString::from)
    .chain([model.as_os_str().to_owned()])
    .collect()
}

fn invoke(bin: &Path, root: &Path, case: &str, argv: &[OsString]) -> Output {
    let output = run(bin, root, case, argv);
    fs::write(root.join(case).join("argv"), format!("{bin:?} {argv:?}\n")).unwrap();
    output
}

fn run_success(bin: &Path, root: &Path, case: &str, argv: &[OsString]) -> Success {
    let output = invoke(bin, root, case, argv);
    let out = root.join(case).join("cwd/out");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{out:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{out:?}");
    assert_eq!(
        cli_inventory(&out),
        ["project.3mf", "result.json"],
        "{out:?}"
    );
    let report = result_comparison_bytes(&fs::read(out.join("result.json")).unwrap());
    let parsed: Value = serde_json::from_slice(&report).unwrap();
    assert_eq!(parsed["return_code"], 0, "{out:?}");
    assert_eq!(parsed["warnings"], json!([]), "{out:?}");
    (
        archive_members(&out.join("project.3mf")),
        report,
        output.stdout,
    )
}

fn compare_members(expected: &Members, actual: &Members, path: &Path) {
    assert_eq!(expected.len(), actual.len(), "{path:?}");
    for ((name, expected), (other, actual)) in expected.iter().zip(actual) {
        assert_eq!(name, other, "{path:?}");
        if let Some(diff) = first_difference(expected, actual) {
            panic!("{name} differs in {path:?}: {diff}");
        }
    }
}
