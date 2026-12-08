use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::archive_members;
use crate::{
    OrcaRunner,
    case_support::{
        cli_no_check::{inventory, run},
        cli_uptodate_refresh::partial_filament::fixture,
    },
    native_wall_clock::result_comparison_bytes,
};

#[path = "retained_refresh/skip_modified_gcodes.rs"]
mod skip_modified_gcodes;

const SETTINGS: &str = "Metadata/project_settings.config";
const DENSITY: &str = "filament_density";
const START: &str = "filament_start_gcode";
const END: &str = "filament_end_gcode";

#[test]
fn export_refreshes_unlisted_filament_without_overwriting_replacement() {
    compare(true, ["9.81", "9.92"], ["9.81", "1.32"]);
}

#[test]
fn export_refreshes_all_retained_filaments_without_replacements() {
    compare(false, ["9.91", "9.92"], ["1.26", "1.32"]);
}

fn compare(replace: bool, saved: [&str; 2], refreshed: [&str; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture();
    let cases: [(&str, &[&str]); 2] = [("control", &[]), ("refresh", &["--uptodate"])];
    let [native_control, native_refresh] =
        cases.map(|case| export(runner.bin(), &root, "native", replace, case));
    let [ares_control, ares_refresh] = cases.map(|case| {
        export(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root,
            "ares",
            replace,
            case,
        )
    });
    for (case, native, ares, density) in [
        ("control", &native_control, &ares_control, saved),
        ("refresh", &native_refresh, &ares_refresh, refreshed),
    ] {
        compare_output(native, ares, &root, case);
        assert_eq!(
            native.settings[DENSITY],
            json!(density),
            "Native: {root:?} {case}"
        );
        assert_eq!(
            ares.settings[DENSITY], native.settings[DENSITY],
            "density: {root:?} {case}"
        );
        for key in [START, END] {
            assert_eq!(
                ares.settings[key], native.settings[key],
                "{key}: {root:?} {case}"
            );
        }
    }
    for key in [START, END] {
        assert_ne!(
            native_control.settings[key][1],
            native_refresh.settings[key][1]
        );
        assert_eq!(
            native_control.settings[key][0] == native_refresh.settings[key][0],
            replace
        );
    }
}

fn compare_output(native: &Export, ares: &Export, root: &Path, case: &str) {
    assert_eq!(native.report, ares.report, "result report: {root:?} {case}");
    assert!(
        native
            .members
            .iter()
            .map(|(name, _)| name)
            .eq(ares.members.iter().map(|(name, _)| name)),
        "member order: {root:?} {case}"
    );
    for ((name, expected), (_, actual)) in native.members.iter().zip(&ares.members) {
        if name != SETTINGS && name != "3D/3dmodel.model" {
            assert!(expected == actual, "member {name}: {root:?} {case}");
        }
    }
}

struct Export {
    members: Vec<(String, Vec<u8>)>,
    settings: Value,
    report: Vec<u8>,
}

fn export(
    bin: &Path,
    root: &Path,
    engine: &str,
    replace: bool,
    (label, flags): (&str, &[&str]),
) -> Export {
    let mut args = [
        "--debug",
        "0",
        "--arrange",
        "0",
        "--export-3mf",
        "exported.3mf",
        "--outputdir",
        "out",
    ]
    .map(OsString::from)
    .to_vec();
    if replace {
        args.extend([
            "--load-filaments".into(),
            root.join("replacement.json").into_os_string(),
        ]);
    }
    args.extend(flags.iter().map(OsString::from));
    args.push(root.join("project.3mf").into_os_string());
    let case = format!("{engine}-{label}");
    let folder = root.join(&case);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("argv.json"), serde_json::to_vec(&args).unwrap()).unwrap();
    let result = run(bin, root, &case, &args);
    assert_eq!(result.status.code(), Some(0), "{folder:?}");
    let out = folder.join("cwd/out");
    let inventory = inventory(&out);
    fs::write(folder.join("inventory"), inventory.join("\n")).unwrap();
    assert_eq!(inventory, ["exported.3mf", "result.json"], "{folder:?}");
    let report = result_comparison_bytes(&fs::read(out.join("result.json")).unwrap());
    fs::write(folder.join("result.normalized.json"), &report).unwrap();
    let members = archive_members(&out.join("exported.3mf"));
    let (_, config) = members.iter().find(|(name, _)| name == SETTINGS).unwrap();
    fs::write(folder.join("project_settings.config"), config).unwrap();
    let settings = serde_json::from_slice(config).unwrap();
    Export {
        members,
        settings,
        report,
    }
}
