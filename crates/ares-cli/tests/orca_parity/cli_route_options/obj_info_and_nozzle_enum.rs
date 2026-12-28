use crate::runner::native_command::Command;
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

use super::support::{case_root, compare_orient_parity, compare_parity, saved_input};

const CUBE_OBJ: &str = "tests/parity/export-stl-direct/cube.obj";
const CUBE_AMF: &str = "tests/parity/export-stl-direct/cube.amf";
const MULTI_AMF: &str = "tests/parity/export-stl-direct/multi.amf";
const NAMED_AMF: &str = "tests/parity/export-stl-direct/named.amf";
const SHIFTED_AMF: &str = "tests/parity/export-stl-direct/shifted.amf";
const INCH_OBJ: &str = "tests/parity/convert-unit-inputs/inch.obj";
const TINY_AMF: &str = "tests/parity/convert-unit-inputs/tiny.amf";
const EXTRUDER_IDLER_OBJ: &str = "tests/parity/spiral-vase-witness/extruder_idler.obj";
const MIXED_FLOW_3MF: &str = "tests/parity/cli-nozzle-volume-type/h2c-mixed-flow.3mf";

#[test]
fn obj_and_amf_info_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube_obj = saved_input(CUBE_OBJ);
    let cube_amf = saved_input(CUBE_AMF);
    let multi_amf = saved_input(MULTI_AMF);
    let named_amf = saved_input(NAMED_AMF);
    let shifted_amf = saved_input(SHIFTED_AMF);
    let inch_obj = saved_input(INCH_OBJ);
    let tiny_amf = saved_input(TINY_AMF);

    for (label, input) in [
        ("obj-basic", &cube_obj),
        ("amf-basic", &cube_amf),
        ("amf-multi", &multi_amf),
        ("amf-named", &named_amf),
        ("amf-shifted", &shifted_amf),
    ] {
        compare_parity(
            &runner,
            label,
            (&["--info"], &[]),
            std::slice::from_ref(input),
            0,
        );
    }

    let xform = &["--rotate", "45", "--scale", "2", "--ensure-on-bed"];
    compare_parity(
        &runner,
        "obj-info-transforms",
        (&["--info"], xform),
        std::slice::from_ref(&cube_obj),
        0,
    );
    compare_parity(
        &runner,
        "amf-info-transforms",
        (&["--info"], xform),
        std::slice::from_ref(&cube_amf),
        0,
    );
    compare_parity(
        &runner,
        "obj-info-convert-unit",
        (&["--info"], &["--convert-unit"]),
        std::slice::from_ref(&inch_obj),
        0,
    );
    compare_parity(
        &runner,
        "amf-info-convert-unit",
        (&["--info"], &["--convert-unit"]),
        std::slice::from_ref(&tiny_amf),
        0,
    );
    compare_parity(
        &runner,
        "obj-info-ground",
        (&["--info"], &["--ground-largest-face"]),
        std::slice::from_ref(&cube_obj),
        0,
    );
    compare_orient_parity(
        &runner,
        "obj-info-orient",
        (&["--info"], &["--orient", "1"]),
        std::slice::from_ref(&cube_obj),
        0,
    );
    compare_parity(
        &runner,
        "obj-export-stl-info",
        (&["--export-stl", "--info", "--outputdir", "out"], &[]),
        std::slice::from_ref(&cube_obj),
        0,
    );
    compare_parity(
        &runner,
        "amf-export-stl-info",
        (&["--export-stl", "--info", "--outputdir", "out"], &[]),
        std::slice::from_ref(&cube_amf),
        0,
    );

    let preset_root = case_root("obj-info-presets-src");
    let presets = preset_files(&preset_root, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    compare_parity(
        &runner,
        "obj-info-with-presets",
        (
            &["--info"],
            &["--load-settings", &settings, "--load-filaments", &filaments],
        ),
        std::slice::from_ref(&cube_obj),
        0,
    );
}

#[test]
fn extruder_idler_obj_info_matches_native_volume() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let extruder_obj = saved_input(EXTRUDER_IDLER_OBJ);
    compare_parity(
        &runner,
        "obj-extruder-idler-info",
        (&["--info"], &[]),
        std::slice::from_ref(&extruder_obj),
        0,
    );
    compare_orient_parity(
        &runner,
        "obj-extruder-idler-info-orient",
        (&["--info"], &["--orient", "1"]),
        std::slice::from_ref(&extruder_obj),
        0,
    );
}

#[test]
fn invalid_nozzle_volume_type_matches_native_across_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube_obj = saved_input(CUBE_OBJ);
    let saved = saved_input(MIXED_FLOW_3MF);
    let missing = PathBuf::from("/nonexistent/missing-model.stl");

    let routes: [(&str, &[&str], &Path); 6] = [
        ("info-obj", &["--info"], &cube_obj),
        ("inspect-obj", &["--inspect-mesh"], &cube_obj),
        (
            "export-stl-obj",
            &["--export-stl", "--outputdir", "out"],
            &cube_obj,
        ),
        ("export-stls-obj", &["--export-stls", "out"], &cube_obj),
        (
            "slice-saved",
            &["--slice", "1", "--outputdir", "out"],
            &saved,
        ),
        ("info-missing", &["--info"], &missing),
    ];

    for (route_label, action, input) in routes {
        for (val_label, value) in [
            ("bogus", "bogus"),
            ("nil", "nil"),
            ("partial-bogus", "Standard,bogus"),
        ] {
            compare_parse_failure(
                &runner,
                &format!("nvt-{route_label}-{val_label}"),
                action,
                &["--nozzle-volume-type", value],
                input,
            );
        }
    }
}

#[test]
fn repeated_and_spaced_nozzle_volume_type_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = saved_input(MIXED_FLOW_3MF);
    let cube_obj = saved_input(CUBE_OBJ);

    compare_parity(
        &runner,
        "nvt-repeat-saved-settings",
        (
            &["--export-settings", "-"],
            &[
                "--nozzle-volume-type",
                "Standard",
                "--nozzle-volume-type",
                "High Flow",
            ],
        ),
        std::slice::from_ref(&saved),
        0,
    );
    compare_parity(
        &runner,
        "nvt-spaced-info-obj",
        (
            &["--info"],
            &["--nozzle-volume-type", " Standard , High Flow "],
        ),
        std::slice::from_ref(&cube_obj),
        0,
    );
    compare_parity(
        &runner,
        "nvt-trailing-comma-info-obj",
        (&["--info"], &["--nozzle-volume-type", "Standard,"]),
        std::slice::from_ref(&cube_obj),
        0,
    );
}

fn compare_parse_failure(
    runner: &OrcaRunner,
    name: &str,
    action: &[&str],
    options: &[&str],
    input: &Path,
) {
    let root = case_root(name);
    let mut argv: Vec<OsString> = vec!["--debug".into(), "0".into()];
    argv.extend(action.iter().map(OsString::from));
    argv.extend(options.iter().map(OsString::from));
    argv.push(input.as_os_str().to_owned());

    let run = |bin: &Path, side: &str| {
        Command::new(bin)
            .current_dir(root.join(side))
            .args(&argv)
            .output()
            .unwrap()
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");

    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();

    assert_eq!(
        native.status.code(),
        Some(254),
        "{name} Native exit ({root:?}): stderr={}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{name} Ares exit ({root:?}): stderr={}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{name} stderr differs ({root:?})"
    );
    assert!(
        !ares.stdout.is_empty() && !native.stdout.is_empty(),
        "{name} expected usage text on stdout ({root:?})"
    );

    let files = |side: &str| -> BTreeSet<String> {
        let base = root.join(side);
        let mut out = BTreeSet::new();
        collect_files(&base, &base, &mut out);
        out
    };
    assert_eq!(
        files("ares"),
        files("native"),
        "{name} files differ ({root:?})"
    );
}

fn collect_files(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(&path, base, out);
        } else {
            out.insert(
                path.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
}
