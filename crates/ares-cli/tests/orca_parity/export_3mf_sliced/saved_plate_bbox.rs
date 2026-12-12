use std::{fs, path::Path};

use super::super::export_3mf_sliced::{comparator, invoke};
use super::super::export_3mf_sliced_rejection::{rewrite_project, xml_element};
use crate::OrcaRunner;

const SLICED_ARGV: [&str; 7] = [
    "--slice",
    "1",
    "--arrange",
    "0",
    "--export-3mf",
    "export.3mf",
    "input.3mf",
];

// Canonicalize a tracked fixture through an unsliced Native re-export so
// the measured input is Native-written, exactly like the other saved
// sliced match tests. Returns the seed bytes.
fn write_resaved_input(runner: &OrcaRunner, root: &Path, label: &str, fixture: &[u8]) -> Vec<u8> {
    let resave = root.join(format!("{label}-resave/cwd"));
    fs::create_dir_all(resave.join("out")).unwrap();
    fs::write(resave.join("fixture.3mf"), fixture).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--arrange", "0", "--export-3mf", "saved.3mf", "fixture.3mf"],
        ),
        Some(0),
        "{label} resave failed"
    );
    let input = fs::read(resave.join("saved.3mf")).unwrap();
    let _project = ares_core::load_project(&input).unwrap();
    input
}

// Seed a second copy into the Native-resaved bridge input by duplicating
// its build item and model_instance record (the pair the accepted
// multi-instance test duplicates), optionally switching the brim off in
// project settings, then re-export unsliced through Native so the
// measured input is Native-written with two instances.
fn write_two_copy_input(runner: &OrcaRunner, root: &Path, label: &str, no_brim: bool) -> Vec<u8> {
    let fixture = include_bytes!(
        "../../../../../tests/parity/saved-sliced-plate-bbox/bridge-support-enabled.3mf"
    );
    let base = write_resaved_input(runner, root, &format!("{label}-base"), fixture);
    let seed = rewrite_project(&base, |name, xml| match name {
        "3D/3dmodel.model" => {
            let item = xml.lines().find(|line| line.contains("<item ")).unwrap();
            let copy = item
                .replace("00000002-", "00000003-")
                .replace(" 128 128 5\"", " 176 128 5\"");
            assert_ne!(copy, item, "{}", item);
            xml.replace(item, &format!("{item}\n{copy}"))
        }
        "Metadata/model_settings.config" => {
            let instance = xml_element(xml, "model_instance", ">");
            let copy = instance.replace(
                "key=\"instance_id\" value=\"0\"",
                "key=\"instance_id\" value=\"1\"",
            );
            assert_ne!(copy, instance);
            xml.replace(instance, &format!("{instance}\n{copy}"))
        }
        "Metadata/project_settings.config" if no_brim => {
            assert!(xml.contains("\"brim_type\": \"auto_brim\""));
            xml.replace("\"brim_type\": \"auto_brim\"", "\"brim_type\": \"no_brim\"")
        }
        _ => xml.to_owned(),
    });
    let resave = root.join(format!("{label}-resave/cwd"));
    fs::create_dir_all(resave.join("out")).unwrap();
    fs::write(resave.join("dup-seed.3mf"), &seed).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &[
                "--arrange",
                "0",
                "--export-3mf",
                "saved.3mf",
                "dup-seed.3mf"
            ],
        ),
        Some(0),
        "{label} two-copy resave failed"
    );
    let input = fs::read(resave.join("saved.3mf")).unwrap();
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(object.instances().len(), 2);
    assert_eq!(project.plates().len(), 1);
    input
}

fn assert_sliced_match(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) {
    let native_cwd = root.join(format!("{label}-native/cwd"));
    let ares_cwd = root.join(format!("{label}-ares/cwd"));
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    assert_eq!(invoke(runner.bin(), &native_cwd, &SLICED_ARGV), Some(0));
    let native = comparator::read_members(&native_cwd.join("export.3mf"));
    assert_eq!(native.len(), 13);
    assert_eq!(
        invoke(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_cwd,
            &SLICED_ARGV
        ),
        Some(0),
        "sliced export failed"
    );
    let actual = comparator::read_members(&ares_cwd.join("export.3mf"));
    let plate_json = |members: &[comparator::Member]| {
        members
            .iter()
            .position(|entry| entry.name == "Metadata/plate_1.json")
            .unwrap()
    };
    assert_eq!(
        native[plate_json(&native)].bytes,
        actual[plate_json(&actual)].bytes,
        "plate JSON bytes differ"
    );
    comparator::compare_members(native, actual);
    for cwd in [&native_cwd, &ares_cwd] {
        assert!(!cwd.join("plate_1.gcode").exists());
        assert_eq!(fs::read_dir(cwd.join("out")).unwrap().count(), 0);
    }
}

#[test]
fn cli_saved_sliced_3mf_two_copies_without_brim_match_native_plate_bbox() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = write_two_copy_input(&runner, root, "plate-bbox-two-nobrim", true);
    assert_sliced_match(&runner, root, "plate-bbox-two-nobrim", &input);
}

#[test]
fn cli_saved_sliced_3mf_two_copies_with_brim_match_native_plate_bbox() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = write_two_copy_input(&runner, root, "plate-bbox-two-brim", false);
    assert_sliced_match(&runner, root, "plate-bbox-two-brim", &input);
}

#[test]
fn cli_saved_sliced_3mf_support_beyond_object_footprint_matches_native_plate_bbox() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture = include_bytes!(
        "../../../../../tests/parity/saved-sliced-plate-bbox/bridge-support-enabled.3mf"
    );
    let input = write_resaved_input(&runner, root, "plate-bbox", fixture);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "plate-bbox", &input);
}

#[test]
fn cli_saved_sliced_3mf_support_inside_object_footprint_matches_native_plate_bbox() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture = include_bytes!(
        "../../../../../tests/parity/support-enforcer-sliced/x1c-wedge-support-enabled.3mf"
    );
    let input = write_resaved_input(&runner, root, "plate-bbox-control", fixture);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    assert_sliced_match(&runner, root, "plate-bbox-control", &input);
}
