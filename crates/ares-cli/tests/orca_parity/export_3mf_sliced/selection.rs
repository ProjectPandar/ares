use std::{fs, io::Cursor, path::Path};

use serde_json::Value;

use super::{
    OrcaRunner, compare_members, invoke, read_members, repo_root,
    uptodate::{installed_ares, report},
};

#[path = "selection/custom_skip_gcodes.rs"]
mod custom_skip_gcodes;
#[path = "selection/many_plates.rs"]
mod many_plates;
#[path = "selection/normative_downward.rs"]
mod normative_downward;
#[path = "selection/options_support.rs"]
mod options_support;
#[path = "selection/slicedata_export.rs"]
mod slicedata_export;
#[path = "selection/slicedata_load.rs"]
mod slicedata_load;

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

#[test]
fn resaved_all_saved_plates_are_embedded_in_one_archive() {
    run_resaved(0, &[1, 2]);
}

#[test]
fn plate_settings_all_plates_keep_their_values() {
    run_plate_settings(0, &[1, 2]);
}

#[test]
fn plate_settings_first_plate_keeps_both_plates_values() {
    run_plate_settings(1, &[1]);
}

#[test]
fn plate_settings_second_plate_keeps_both_plates_values() {
    run_plate_settings(2, &[2]);
}

fn run(selector: u32, expected: &[u32]) {
    run_inner(selector, expected, false, false);
}

fn run_resaved(selector: u32, expected: &[u32]) {
    run_inner(selector, expected, true, false);
}

fn run_plate_settings(selector: u32, expected: &[u32]) {
    run_inner(selector, expected, true, true);
}

fn run_inner(selector: u32, expected: &[u32], resaved: bool, seeded_plate_settings: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let fixture = repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf");
    let input = if seeded_plate_settings {
        let resave = root.join("resave/cwd");
        fs::create_dir_all(&resave).unwrap();
        seed_plate_settings(&fixture, &resave.join("seeded.3mf"));
        fs::copy(resave.join("seeded.3mf"), resave.join("saved.3mf")).unwrap();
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
    } else if resaved {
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
    // The object-model and plate-G-code spans are staged in parallel
    // (`bbs_3mf.cpp:9005-9026`), so their relative order is not a
    // property to compare; the comparator sorts those spans. Compare
    // the member name sets here.
    let mut native_names: Vec<_> = native.iter().map(|member| member.name.clone()).collect();
    let mut ares_names: Vec<_> = ares.iter().map(|member| member.name.clone()).collect();
    native_names.sort();
    ares_names.sort();
    assert_eq!(native_names, ares_names, "member names in {root:?}");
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
    let mut gcode = members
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
    // Plate G-code members are staged in parallel (`bbs_3mf.cpp:9005-9026`);
    // compare the plate set, not the archive order.
    gcode.sort_unstable();
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(gcode, expected, "archive in {cwd:?}");
    for entry in fs::read_dir(cwd).unwrap() {
        assert_ne!(entry.unwrap().path().extension(), Some("gcode".as_ref()));
    }
}

/// Seed distinct per-plate `bed_type` / `print_sequence` records into the
/// fixture's `model_settings.config`; the caller resaves the result
/// through Native unsliced export before slicing.
fn seed_plate_settings(fixture: &Path, output: &Path) {
    use std::io::{Read, Write};
    let archive = fs::read(fixture).unwrap();
    let mut input = zip::ZipArchive::new(Cursor::new(&archive)).unwrap();
    let mut writer = zip::ZipWriter::new(fs::File::create(output).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        drop(member);
        if name == "Metadata/model_settings.config" {
            bytes = seed_model_settings(&bytes).into_bytes();
        }
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
}

fn seed_model_settings(bytes: &[u8]) -> String {
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    let locked = "<metadata key=\"locked\" value=\"false\"/>";
    let parts: Vec<&str> = text.splitn(3, locked).collect();
    assert_eq!(parts.len(), 3, "two plate locked records");
    format!(
        "{0}{locked}\n    <metadata key=\"bed_type\" value=\"Textured PEI Plate\"/>\n    <metadata key=\"print_sequence\" value=\"by object\"/>{1}{locked}\n    <metadata key=\"bed_type\" value=\"Engineering Plate\"/>\n    <metadata key=\"print_sequence\" value=\"by layer\"/>{2}",
        parts[0], parts[1], parts[2]
    )
}
