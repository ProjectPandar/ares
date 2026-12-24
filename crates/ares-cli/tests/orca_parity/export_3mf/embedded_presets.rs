//! Project-embedded preset members are parsed into configs and written back
//! through the shared `save_to_json` path (`bbs_3mf.cpp:2060-2082,2824-2918,8208-8245`).
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::{export, saved_base, zip_members, zip_write};
use crate::case_support::export_3mf_sliced::compare_sliced_archives;
use crate::native_wall_clock::result_comparison_bytes;

const METADATA: &str = "Metadata/";

fn fil(name: &str) -> Value {
    json!({
        "filament_settings_id": [name],
        "name": name,
        "version": "2.5.0.0",
        "from": "project"
    })
}

fn pro(name: &str) -> Value {
    json!({
        "print_settings_id": name,
        "name": name,
        "version": "2.5.0.0",
        "from": "project"
    })
}

fn mac(name: &str) -> Value {
    json!({
        "printer_settings_id": name,
        "name": name,
        "version": "2.5.0.0",
        "from": "project"
    })
}

fn with(mut value: Value, fields: Value) -> Value {
    let object = value.as_object_mut().unwrap();
    for (key, item) in fields.as_object().unwrap() {
        object.insert(key.clone(), item.clone());
    }
    value
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn json_bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

fn archive(base: &[(String, Vec<u8>)], extra: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut members = base.to_vec();
    members.extend(
        extra
            .iter()
            .map(|(name, bytes)| ((*name).to_owned(), bytes.clone())),
    );
    zip_write(&members)
}

type Case = (&'static str, Vec<(&'static str, Vec<u8>)>);

fn cases() -> Vec<Case> {
    let process = |name: &str| format!("{METADATA}process_settings_{name}.config");
    let filament = |name: &str| format!("{METADATA}filament_settings_{name}.config");
    let machine = |name: &str| format!("{METADATA}machine_settings_{name}.config");
    vec![
        (
            "one",
            vec![(
                leak(process("1")),
                json_bytes(&with(pro("P1"), json!({ "layer_height": "0.2" }))),
            )],
        ),
        (
            "unsorted-keys",
            vec![(
                leak(process("1")),
                json_bytes(&json!({
                    "version": "2.5.0.0",
                    "wall_loops": "3",
                    "print_settings_id": "P1",
                    "name": "Other",
                    "layer_height": "0.20",
                    "from": "User"
                })),
            )],
        ),
        (
            "substitute",
            vec![(
                leak(process("1")),
                json_bytes(&with(
                    pro("P1"),
                    json!({
                        "layer_height": "0.2",
                        "seam_position": "bogus",
                        "no_such_key": "1",
                        "inherits": "X"
                    }),
                )),
            )],
        ),
        (
            "legacy",
            vec![(
                leak(process("1")),
                json_bytes(&with(
                    pro("P1"),
                    json!({
                        "wall_infill_order": "inner wall/outer wall/infill",
                        "support_type": "hybrid(auto)"
                    }),
                )),
            )],
        ),
        (
            "mixed-array-before-id",
            vec![(
                leak(process("1")),
                json_bytes(&with(pro("P1"), json!({ "post_process": ["a", 3] }))),
            )],
        ),
        (
            "mixed-array-after-id",
            vec![(
                leak(process("1")),
                json_bytes(&with(
                    pro("P1"),
                    json!({
                        "layer_height": "0.2",
                        "wipe": ["1", 0],
                        "z_hop": ["0.6"]
                    }),
                )),
            )],
        ),
        (
            "order",
            vec![
                (leak(filament("2")), json_bytes(&fil("F2"))),
                (leak(filament("1")), json_bytes(&fil("F1"))),
            ],
        ),
        (
            "twelve",
            (1..=12)
                .map(|index| {
                    let name = format!("F{index}");
                    (
                        leak(filament(&index.to_string())),
                        json_bytes(&with(fil(&name), json!({ "filament_type": ["PLA"] }))),
                    )
                })
                .collect(),
        ),
        (
            "all",
            vec![
                (leak(machine("1")), json_bytes(&mac("M1"))),
                (leak(filament("1")), json_bytes(&fil("F1"))),
                (leak(process("1")), json_bytes(&pro("P1"))),
            ],
        ),
        (
            "badjson",
            vec![
                (leak(process("1")), b"{oops".to_vec()),
                (leak(filament("1")), json_bytes(&fil("F1"))),
            ],
        ),
        (
            "noname",
            vec![(
                leak(process("1")),
                json_bytes(&json!({ "layer_height": "0.2" })),
            )],
        ),
        (
            "emptyname",
            vec![(leak(process("1")), json_bytes(&pro("")))],
        ),
        ("empty", vec![(leak(process("1")), Vec::new())]),
        (
            "ini",
            vec![(
                leak(format!("{METADATA}print_setting_1.config")),
                b"; x\nprint_settings_id = P1\nlayer_height = 0.2\n".to_vec(),
            )],
        ),
        (
            "section-before",
            vec![(
                leak(format!("{METADATA}print_setting_1.config")),
                b"[foo]\nprint_settings_id = P1\nlayer_height = 0.2\n".to_vec(),
            )],
        ),
        (
            "section-after",
            vec![(
                leak(format!("{METADATA}print_setting_1.config")),
                b"print_settings_id = P1\nlayer_height = 0.2\n[foo]\nwall_loops = 3\n".to_vec(),
            )],
        ),
        (
            "noversion",
            vec![(
                leak(process("1")),
                json_bytes(&json!({
                    "print_settings_id": "P1",
                    "layer_height": "0.2"
                })),
            )],
        ),
        (
            "case",
            vec![(
                leak("metadata/PROCESS_settings_1.config".to_owned()),
                json_bytes(&pro("P1")),
            )],
        ),
        (
            "scalarfil",
            vec![(
                leak(filament("1")),
                json_bytes(&json!({
                    "filament_settings_id": "F1",
                    "version": "2.5.0.0",
                    "filament_type": "PLA"
                })),
            )],
        ),
    ]
}

fn actions(case: &str) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut actions = vec![("exp", vec![]), ("s1", vec!["--slice", "1"])];
    if matches!(case, "one" | "all") {
        actions.extend([("upt", vec!["--uptodate"]), ("min", vec!["--min-save"])]);
    }
    actions
}

fn check(runner: &OrcaRunner, base: &[u8], case: &str, action: &str, extra_args: &[&str]) {
    let Some((_, extra)) = cases().into_iter().find(|(name, _)| *name == case) else {
        unreachable!("missing case {case}");
    };
    let input = archive(
        &zip_members(base),
        &extra
            .iter()
            .map(|(name, bytes)| (*name, bytes.clone()))
            .collect::<Vec<_>>(),
    );
    let label = format!("embedded-{case}-{action}");
    let root = runner.work_dir().join("embedded-presets");
    let files: &[(&str, &[u8])] = &[("in.3mf", &input)];
    let argv: Vec<&str> = extra_args
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf", "in.3mf"])
        .collect();
    let (native, native_dir) = export(&root.join(&label), "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native {label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &root.join(&label),
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares {label}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {label}"
    );
    if extra_args.contains(&"--slice") {
        compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
    } else {
        compare_archive_members(
            &archive_members(&native_dir.join("out.3mf")),
            &archive_members(&ares_dir.join("out.3mf")),
            &ares_dir.join("out.3mf"),
        );
    }
}

#[test]
fn embedded_presets_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().to_owned();
    let base = saved_base(&runner, &root);
    for (case, _) in cases() {
        for (action, args) in actions(case) {
            check(&runner, &base, case, action, &args);
        }
    }
}

#[test]
fn embedded_empty_filament_settings_id_is_a_typed_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("embedded-empty-filament-id");
    let base = saved_base(&runner, runner.work_dir());
    let input = archive(
        &zip_members(&base),
        &[(
            "Metadata/filament_settings_1.config",
            br#"{"filament_settings_id":[],"version":"2.5.0.0"}"#.to_vec(),
        )],
    );
    let files: &[(&str, &[u8])] = &[("in.3mf", &input)];
    let (ares, ares_dir) = export(
        &root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &["--export-3mf", "out.3mf", "in.3mf"],
        files,
    );
    assert!(!ares.status.success(), "Ares accepted empty filament id");
    assert!(!ares_dir.join("out.3mf").exists(), "Ares wrote an archive");
    let stderr = String::from_utf8_lossy(&ares.stderr);
    assert!(
        stderr.contains("filament_settings_id"),
        "missing typed detail: {stderr}"
    );
}
