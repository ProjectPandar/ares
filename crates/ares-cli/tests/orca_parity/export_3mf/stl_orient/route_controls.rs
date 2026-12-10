use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{
    Members, OrcaRunner, STL, Success, ares_bin, args, artifacts_dir, assert_pose_change,
    compare_members, presets, run_success,
};

const TINY_STL: &[u8] = include_bytes!("../../../../../../tests/parity/stl-export-orient/tiny.stl");
pub(super) const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";

#[test]
fn cli_export_3mf_unsliced_stl_auto_orient_accepts_the_same_export_route() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    let tiny = root.join("tiny.stl");
    fs::write(&model, STL).unwrap();
    fs::write(&tiny, TINY_STL).unwrap();
    let (settings, filament) = presets(&root);
    let machine = settings.split(';').next().unwrap();
    let second = second_filament(&root, &filament);
    let two_filaments = format!("{filament};{}", second.display());
    let files = Some((settings.as_str(), filament.as_str()));
    let route = |presets: Option<(&str, &str)>, extra: &[&str], input: &Path| {
        ["0", "1"].map(|mode| args(Some(mode), Some("0"), presets, extra, &[input]))
    };
    let cases = [
        (
            "two-filaments",
            route(Some((&settings, &two_filaments)), &[], &model),
        ),
        ("no-presets", route(None, &[], &model)),
        (
            "machine-only",
            route(None, &["--load-settings", machine], &model),
        ),
        (
            "explicit-refresh",
            route(
                files,
                &[
                    "--uptodate",
                    "--uptodate-settings",
                    &settings,
                    "--uptodate-filaments",
                    &filament,
                ],
                &model,
            ),
        ),
        (
            "allow-rotations",
            route(files, &["--allow-rotations"], &model),
        ),
        ("align-y", route(files, &["--align-to-y-axis"], &model)),
        ("convert", route(files, &["--convert-unit"], &tiny)),
    ];
    let native = cases
        .each_ref()
        .map(|(case, argvs)| run_pair(runner.bin(), &root, "native", case, argvs));
    for ((case, argvs), expected) in cases.iter().zip(&native) {
        assert_pose_change(&expected[0], &expected[1], &root);
        if *case == "convert" {
            assert!(
                str::from_utf8(member(&expected[1].0, "Metadata/model_settings.config"))
                    .unwrap()
                    .contains("source_in_meters")
            );
        }
        let ares = run_pair(ares_bin(), &root, "ares", case, argvs);
        assert_pose_change(&ares[0], &ares[1], &root);
        for (mode, (native, actual)) in expected.iter().zip(ares.iter()).enumerate() {
            compare_members(
                &native.0,
                &actual.0,
                &root.join(format!("ares-{case}-{mode}")),
            );
            assert_eq!(native.1, actual.1, "{case} {mode} {root:?}");
        }
        assert_eq!(expected[0].2, ares[0].2, "{case} {root:?}");
    }
}

fn run_pair(
    bin: &Path,
    root: &Path,
    engine: &str,
    case: &str,
    argvs: &[Vec<OsString>; 2],
) -> [Success; 2] {
    std::array::from_fn(|mode| {
        run_success(bin, root, &format!("{engine}-{case}-{mode}"), &argvs[mode])
    })
}

pub(super) fn member<'a>(members: &'a Members, name: &str) -> &'a [u8] {
    &members.iter().find(|(part, _)| part == name).unwrap().1
}

#[test]
fn cli_export_3mf_unsliced_stl_one_filament_settings_match_native() {
    compare_filament_settings(&[0]);
}

#[test]
fn cli_export_3mf_unsliced_stl_two_filament_settings_match_native() {
    compare_filament_settings(&[0, 1]);
}

#[test]
fn cli_export_3mf_unsliced_stl_reversed_filament_settings_match_native() {
    compare_filament_settings(&[1, 0]);
}

fn compare_filament_settings(slots: &[usize]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let input = root.join("fresh.stl");
    fs::write(&input, STL).unwrap();
    let (settings, filament) = presets(&root);
    let second = second_filament(&root, &filament);
    let files = [filament.as_str(), second.to_str().unwrap()];
    let filaments = slots
        .iter()
        .map(|&i| files[i])
        .collect::<Vec<_>>()
        .join(";");
    let argv = args(
        Some("0"),
        Some("0"),
        Some((&settings, &filaments)),
        &[],
        &[&input],
    );
    let (native, report, stdout) = run_success(runner.bin(), &root, "native-filaments", &argv);
    assert_eq!(native.len(), 9, "{root:?}");
    assert!(
        !native.iter().any(|(name, _)| name.contains(".gcode")),
        "{root:?}"
    );
    let config: Value = serde_json::from_slice(member(&native, PROJECT_SETTINGS)).unwrap();
    let types: Vec<_> = slots.iter().map(|&i| ["PLA", "PETG"][i]).collect();
    assert_eq!(config["filament_type"], json!(types), "{root:?}");
    assert_eq!(config["filament_map"], json!(["1"]), "{root:?}");
    let (palette, matrix): (&[&str], &[&str]) = if slots.len() == 1 {
        (&["#F2754E"], &["0"])
    } else {
        (&["#F2754E", "#FFFFFF"], &["0", "395", "166", "0"])
    };
    assert_eq!(config["filament_colour"], json!(palette), "{root:?}");
    assert_eq!(config["flush_volumes_matrix"], json!(matrix), "{root:?}");
    assert!(stdout.is_empty(), "{root:?}");
    let (actual, ares_report, ares_stdout) =
        run_success(ares_bin(), &root, "ares-filaments", &argv);
    assert_eq!(report, ares_report, "{root:?}");
    assert_eq!(stdout, ares_stdout, "{root:?}");
    compare_members(&native, &actual, &root.join("ares-filaments"));
}

pub(super) fn second_filament(root: &Path, filament: &str) -> PathBuf {
    let second = root.join("filament-1.json");
    let mut petg: Value = serde_json::from_slice(&fs::read(filament).unwrap()).unwrap();
    petg["name"] = json!("CR-PLA @Ender-3-all (second slot)");
    petg["filament_type"] = json!(["PETG"]);
    fs::write(&second, serde_json::to_vec_pretty(&petg).unwrap()).unwrap();
    second
}
