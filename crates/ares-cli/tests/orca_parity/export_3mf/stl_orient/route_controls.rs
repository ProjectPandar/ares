use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{
    Members, OrcaRunner, STL, Success, ares_bin, args, artifacts_dir, assert_pose_change,
    compare_members_except, presets, run_success,
};

const TINY_STL: &[u8] = include_bytes!("../../../../../../tests/parity/stl-export-orient/tiny.stl");
const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";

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
    let second = root.join("filament-1.json");
    let mut petg: Value = serde_json::from_slice(&fs::read(&filament).unwrap()).unwrap();
    petg["name"] = json!("CR-PLA @Ender-3-all (second slot)");
    petg["filament_type"] = json!(["PETG"]);
    fs::write(&second, serde_json::to_vec_pretty(&petg).unwrap()).unwrap();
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
        let settings_exception = (*case == "two-filaments").then_some(PROJECT_SETTINGS);
        if settings_exception.is_some() {
            assert_two_filament_baseline_gap(&expected[0].0, &ares[0].0, &root);
        }
        for (mode, (native, actual)) in expected.iter().zip(ares.iter()).enumerate() {
            compare_members_except(
                &native.0,
                &actual.0,
                &root.join(format!("ares-{case}-{mode}")),
                settings_exception,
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

fn member<'a>(members: &'a Members, name: &str) -> &'a [u8] {
    &members.iter().find(|(part, _)| part == name).unwrap().1
}

fn assert_two_filament_baseline_gap(native: &Members, ares: &Members, root: &Path) {
    let decode = |members| {
        serde_json::from_slice::<serde_json::Map<String, Value>>(member(members, PROJECT_SETTINGS))
            .unwrap()
    };
    let mut native = decode(native);
    let mut ares = decode(ares);
    assert_eq!(native["filament_type"], json!(["PLA", "PETG"]), "{root:?}");
    for (key, expected, actual) in [
        (
            "filament_colour",
            json!(["#F2754E", "#FFFFFF"]),
            json!(["#F2754E"]),
        ),
        ("filament_map", json!(["1"]), json!(["1", "1"])),
        (
            "flush_volumes_matrix",
            json!(["0", "395", "166", "0"]),
            json!([
                "0", "280", "280", "280", "280", "0", "280", "280", "280", "280", "0", "280",
                "280", "280", "280", "0"
            ]),
        ),
    ] {
        assert_eq!(native.remove(key), Some(expected), "{key} {root:?}");
        assert_eq!(ares.remove(key), Some(actual), "{key} {root:?}");
    }
    assert_eq!(native, ares, "{root:?}");
}
