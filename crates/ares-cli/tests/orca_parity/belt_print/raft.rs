use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::stages};

const RAFT: &str = "Raft is not compatible with belt printer mode.";
const SHIELD: &str = "Draft shield is not compatible with belt printer mode.";
const COPIES: &str =
    "Please select \"By object\" print sequence to print multiple objects in spiral vase mode.";

#[test]
fn rejects_belt_raft_from_process_settings() {
    rejects(
        "process-raft",
        project(&[("raft_layers", "2")], false),
        RAFT,
    );
}

#[test]
fn rejects_belt_raft_from_object_settings() {
    rejects("object-raft", project(&[], true), RAFT);
}

#[test]
fn rejects_belt_raft_before_spiral_copy_count() {
    let edits = [
        ("raft_layers", "2"),
        ("spiral_mode", "1"),
        ("wall_loops", "1"),
        ("bottom_shell_layers", "2"),
        ("top_shell_layers", "0"),
        ("sparse_infill_density", "0%"),
    ];
    rejects("raft-with-spiral-copies", project(&edits, false), RAFT);
}

#[test]
fn prints_belt_copies_when_raft_is_disabled() {
    super::compare_project("belt-zero-raft", project(&[], false));
}

#[test]
fn rejects_belt_draft_shield_when_raft_is_disabled() {
    rejects(
        "draft-shield-without-raft",
        project(&[("draft_shield", "enabled")], false),
        SHIELD,
    );
}

fn project(edits: &[(&str, &str)], object_raft: bool) -> Vec<u8> {
    const ACROSS: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across.3mf");
    super::rewrite_project(ACROSS, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, Value> =
                serde_json::from_slice(&bytes).unwrap();
            let defaults = [
                ("raft_layers", "0"),
                ("draft_shield", "disabled"),
                ("spiral_mode", "0"),
                ("enable_support", "0"),
                ("brim_type", "no_brim"),
            ];
            config.extend(
                defaults
                    .into_iter()
                    .chain(edits.iter().copied())
                    .map(|(key, value)| (key.to_owned(), json!(value))),
            );
            serde_json::to_vec(&config).unwrap()
        }
        "Metadata/model_settings.config" if object_raft => {
            let xml = String::from_utf8(bytes).unwrap();
            let (start, rest) = xml.split_once("<object id=\"2\">").unwrap();
            format!("{start}<object id=\"2\"><metadata key=\"raft_layers\" value=\"2\"/>{rest}")
                .into_bytes()
        }
        _ => bytes,
    })
}

fn rejects(name: &str, input: Vec<u8>, diagnostic: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt raft validation requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = stages::run(
        runner.bin(),
        super::ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(native.code, Some(205), "{work:?}");
    let check_diagnostic = |stderr: &[u8]| {
        let text = String::from_utf8_lossy(stderr);
        let matching: Vec<_> = text
            .lines()
            .filter(|line| [RAFT, SHIELD, COPIES].contains(line))
            .collect();
        assert_eq!(matching, [diagnostic], "{work:?}");
    };
    check_diagnostic(&native.stderr);
    let report = |folder: &Path| {
        assert!(!folder.join("plate_1.gcode").exists(), "{folder:?}");
        let bytes = fs::read(folder.join("result.json")).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap()["return_code"],
            -51
        );
        result_comparison_bytes(&bytes)
    };
    let expected = report(&out);
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = super::run_ares(&work);
    assert_eq!(actual.status.code(), Some(205), "{work:?}");
    check_diagnostic(&actual.stderr);
    assert_eq!(report(&out), expected, "{work:?}: validation report");
}
