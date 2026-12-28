//! `--downward-settings` warnings on every route, standalone action,
//! native list syntax, name/type/newline errors and nullable options.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::temp_root;
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const STOCK: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";

fn flat(root: &Path, name: &str, changes: Value) -> PathBuf {
    let mut document = json!({
        "type": "machine", "from": "system", "name": name,
        "printable_area": ["0x0", "100x0", "100x100", "0x100"],
        "printable_height": "120"
    });
    let fields = document.as_object_mut().unwrap();
    for (key, value) in changes.as_object().unwrap() {
        if value.is_null() {
            fields.remove(key);
        } else {
            fields.insert(key.clone(), value.clone());
        }
    }
    let path = root.join(format!("{name}.json"));
    fs::write(&path, document.to_string()).unwrap();
    path
}

fn assert_pair_parity(root: &Path, native: &std::process::Output, ares: &std::process::Output) {
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "status at {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    let native_out = root.join("native/cwd/out");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(
        inventory(&ares_out),
        inventory(&native_out),
        "inventory at {root:?}"
    );
    let (ares_result, native_result) =
        (ares_out.join("result.json"), native_out.join("result.json"));
    assert_eq!(
        ares_result.exists(),
        native_result.exists(),
        "result.json existence at {root:?}"
    );
    if ares_result.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_result).unwrap()),
            result_comparison_bytes(&fs::read(native_result).unwrap()),
            "result.json at {root:?}"
        );
    }
}

fn compare(runner: &OrcaRunner, label: &str, build: impl FnOnce(&Path) -> Vec<String>) {
    let root = temp_root(&format!("downward-routes-{label}-"));
    let input = root.join("in.3mf");
    fs::copy(repo_root().join(STOCK), &input).unwrap();
    let args = build(&root);
    let argv: Vec<OsString> = args
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_pair_parity(&root, &native, &ares);
}

fn route_args(settings: &Path, extra: &[&str]) -> Vec<String> {
    let mut args = vec![
        "--debug".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--downward-check".to_owned(),
        "--downward-settings".to_owned(),
        settings.display().to_string(),
    ];
    args.extend(extra.iter().map(|arg| (*arg).to_owned()));
    args
}

#[test]
fn downward_replacement_warnings_reach_every_route() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, extra) in [
        ("export-3mf", &["--export-3mf", "o.3mf"][..]),
        (
            "slice0-export-3mf",
            &["--slice", "0", "--export-3mf", "o.3mf"][..],
        ),
        ("export-stl", &["--export-stl"][..]),
        ("export-settings", &["--export-settings", "s.json"][..]),
        ("info", &["--info"][..]),
    ] {
        compare(&runner, label, |root| {
            let settings = flat(root, "subst", json!({"printer_structure": "nonsense"}));
            route_args(&settings, extra)
        });
    }
    compare(&runner, "subst2-export-stl", |root| {
        let settings = flat(
            root,
            "subst2",
            json!({"printer_structure": "nonsense", "nozzle_type": ["foo"]}),
        );
        route_args(&settings, &["--export-stl"])
    });
}

#[test]
fn downward_check_without_other_action_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&runner, "standalone", |root| {
        let settings = flat(root, "flat", json!({}));
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
            "--downward-check".to_owned(),
            "--downward-settings".to_owned(),
            settings.display().to_string(),
        ]
    });
    compare(&runner, "standalone-missing-settings", |root| {
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
            "--downward-check".to_owned(),
            "--downward-settings".to_owned(),
            root.join("nothere.json").display().to_string(),
        ]
    });
    compare(&runner, "standalone-missing-load", |root| {
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
            "--downward-check".to_owned(),
            "--load-settings".to_owned(),
            root.join("nothere.json").display().to_string(),
        ]
    });
    for (label, flag) in [
        ("standalone-rotate", "--rotate"),
        ("standalone-arrange", "--arrange"),
    ] {
        compare(&runner, label, |root| {
            let settings = flat(root, "flat", json!({}));
            let mut args = route_args(&settings, &[]);
            args.extend([
                flag.to_owned(),
                if flag == "--arrange" { "1" } else { "10" }.to_owned(),
            ]);
            args
        });
    }
}

#[test]
fn downward_list_syntax_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, make_list) in [
        (
            "trailing",
            (|p: String| format!("{p};")) as fn(String) -> String,
        ),
        ("leading", |p| format!(";{p}")),
        ("middle", |p| format!("{p};;{p}")),
        ("space", |p| format!("{p}; {p}")),
        ("quoted", |p| format!("\"{p}\"")),
    ] {
        compare(&runner, label, |root| {
            let settings = flat(root, "flat", json!({}));
            let list = make_list(settings.display().to_string());
            route_args(&root.join("unused"), &[])[..6]
                .iter()
                .cloned()
                .chain([list, "--slice".to_owned(), "1".to_owned()])
                .collect()
        });
    }
}

#[test]
fn downward_name_and_text_variants_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&runner, "numeric-name", |root| {
        let settings = flat(root, "numname", json!({"name": 5}));
        route_args(&settings, &["--slice", "1"])
    });
    compare(&runner, "type-inherits", |root| {
        let settings = flat(
            root,
            "typeinh",
            json!({"type": "printer", "inherits": "No such parent"}),
        );
        route_args(&settings, &["--slice", "1"])
    });
    compare(&runner, "typeq-load", |root| {
        let settings = flat(root, "typeq", json!({"type": "printer"}));
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
            "--load-settings".to_owned(),
            settings.display().to_string(),
            "--slice".to_owned(),
            "1".to_owned(),
        ]
    });
    compare(&runner, "typeq-load-3mf", |root| {
        let settings = flat(root, "typeq", json!({"type": "printer"}));
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
            "--load-settings".to_owned(),
            settings.display().to_string(),
            "--export-3mf".to_owned(),
            "o.3mf".to_owned(),
        ]
    });
    compare(&runner, "user-inherits", |root| {
        let settings = flat(
            root,
            "userinh",
            json!({
                "from": "User",
                "inherits": "Bambu Lab X1 Carbon 0.4 nozzle"
            }),
        );
        route_args(&settings, &["--slice", "1"])
    });
}

#[test]
fn nullable_extruder_height_load_settings_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&runner, "nil-load-settings", |root| {
        let settings = flat(
            root,
            "nilheads",
            json!({
                "printable_area": ["0x0", "300x0", "300x300", "0x300"],
                "printable_height": "300",
                "extruder_printable_area": [
                    "0x0,250x0,250x250,0x250",
                    "40x0,300x0,300x300,40x300"
                ],
                "extruder_printable_height": ["nil", "nil"]
            }),
        );
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
            "--load-settings".to_owned(),
            settings.display().to_string(),
            "--slice".to_owned(),
            "1".to_owned(),
        ]
    });
}
