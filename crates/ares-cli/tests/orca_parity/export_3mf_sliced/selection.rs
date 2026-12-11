use std::{fs, path::Path};

use serde_json::Value;

use super::{
    OrcaRunner, compare_members, invoke, read_members, repo_root,
    uptodate::{installed_ares, report},
};

const ARCHIVE: &str = "exported.3mf";

#[test]
fn all_saved_plates_are_embedded_in_one_archive() {
    run(0, &[1, 2]);
}

#[test]
fn first_saved_plate_does_not_embed_the_second() {
    run(1, &[1]);
}

#[test]
fn second_saved_plate_keeps_its_original_number() {
    run(2, &[2]);
}

#[test]
fn resaved_first_saved_plate_does_not_embed_the_second() {
    run_resaved(1, &[1]);
}

#[test]
fn resaved_second_saved_plate_keeps_its_original_number() {
    run_resaved(2, &[2]);
}

fn run(selector: u32, expected: &[u32]) {
    run_inner(selector, expected, false);
}

fn run_resaved(selector: u32, expected: &[u32]) {
    run_inner(selector, expected, true);
}

fn run_inner(selector: u32, expected: &[u32], resaved: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let fixture = repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf");
    let input = if resaved {
        let resave = root.join("resave/cwd");
        fs::create_dir_all(&resave).unwrap();
        fs::copy(&fixture, resave.join("saved.3mf")).unwrap();
        assert_eq!(
            invoke(
                runner.bin(),
                &resave,
                &["--arrange", "0", "--export-3mf", "resaved.3mf", "saved.3mf",]
            ),
            Some(0),
            "Native resave in {resave:?}"
        );
        resave.join("resaved.3mf")
    } else {
        fixture
    };
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd).unwrap();
        fs::copy(&input, cwd.join("saved.3mf")).unwrap();
    }
    let argv = [
        "--debug",
        "0",
        "--slice",
        &selector.to_string(),
        "--export-3mf",
        ARCHIVE,
        "saved.3mf",
    ];
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "Native exit in {native:?}"
    );
    assert_selection(&native, selector, expected);
    assert_eq!(
        invoke(&installed_ares(root), &ares, &argv),
        Some(0),
        "Ares exit in {ares:?}"
    );
    assert_selection(&ares, selector, expected);
    assert_eq!(report(&native), report(&ares), "reports in {root:?}");
    let native = read_members(&native.join(ARCHIVE));
    let ares = read_members(&ares.join(ARCHIVE));
    assert_eq!(native.len(), ares.len(), "member count in {root:?}");
    for (native, ares) in native.iter().zip(&ares) {
        assert_eq!(native.name, ares.name, "member order in {root:?}");
    }
    compare_members(native, ares);
}

fn assert_selection(cwd: &Path, selector: u32, expected: &[u32]) {
    let result: Value = serde_json::from_slice(&report(cwd)).unwrap();
    assert_eq!(result["return_code"], 0, "report in {cwd:?}");
    assert_eq!(result["plate_index"], selector, "report in {cwd:?}");
    let ids = result["sliced_plates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|plate| plate["id"].as_u64().unwrap() as u32)
        .collect::<Vec<_>>();
    assert_eq!(ids, expected, "report in {cwd:?}");

    let members = read_members(&cwd.join(ARCHIVE));
    let gcode = members
        .iter()
        .filter_map(|member| {
            member
                .name
                .strip_prefix("Metadata/plate_")?
                .strip_suffix(".gcode")?
                .parse::<u32>()
                .ok()
        })
        .collect::<Vec<_>>();
    assert_eq!(gcode, expected, "archive in {cwd:?}");
    for entry in fs::read_dir(cwd).unwrap() {
        assert_ne!(entry.unwrap().path().extension(), Some("gcode".as_ref()));
    }
}
