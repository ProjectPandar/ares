use std::fs;

use crate::{OrcaRunner, golden, runner::stages};

const TWO_PART_CENTER: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/two-part-precise-center.3mf");
const SINGLE_PART: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");
const LATERAL_SLOT2: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-two-slots-slot2.3mf"
);
const BY_LAYER_SLOT2: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-layer-slot2.3mf"
);
const BY_OBJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-one-slot.3mf"
);
const MODIFIER_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-modifier-two-slots.3mf");

#[test]
fn adaptivecubic_on_two_part_center_matches_native() {
    compare(
        "belt-adaptive-twopart-center",
        TWO_PART_CENTER,
        &["--sparse-infill-pattern=adaptivecubic"],
    );
}

#[test]
fn supportcubic_on_two_part_center_matches_native() {
    compare(
        "belt-supportcubic-twopart-center",
        TWO_PART_CENTER,
        &["--sparse-infill-pattern=supportcubic"],
    );
}

#[test]
fn adaptivecubic_on_single_part_matches_native() {
    compare(
        "belt-adaptive-single-part",
        SINGLE_PART,
        &["--sparse-infill-pattern=adaptivecubic", "--scale=2"],
    );
}

#[test]
fn supportcubic_on_single_part_matches_native() {
    compare(
        "belt-supportcubic-single-part",
        SINGLE_PART,
        &["--sparse-infill-pattern=supportcubic", "--scale=2"],
    );
}

#[test]
fn adaptivecubic_modifier_override_matches_native() {
    compare(
        "belt-adaptive-modifier",
        &with_modifier_pattern("adaptivecubic"),
        &["--scale=2"],
    );
}

#[test]
fn supportcubic_modifier_override_matches_native() {
    compare(
        "belt-supportcubic-modifier",
        &with_modifier_pattern("supportcubic"),
        &["--scale=2"],
    );
}

#[test]
fn adaptivecubic_on_rotated_copies_matches_native() {
    compare(
        "belt-adaptive-rotated-copies",
        LATERAL_SLOT2,
        &[
            "--sparse-infill-pattern=adaptivecubic",
            "--scale=2",
            "--rotate=15",
        ],
    );
}

#[test]
fn supportcubic_on_scaled_copies_matches_native() {
    compare(
        "belt-supportcubic-scaled-copies",
        LATERAL_SLOT2,
        &["--sparse-infill-pattern=supportcubic", "--scale=2"],
    );
}

#[test]
fn adaptivecubic_on_by_layer_copies_matches_native() {
    compare(
        "belt-adaptive-by-layer-copies",
        BY_LAYER_SLOT2,
        &["--sparse-infill-pattern=adaptivecubic", "--scale=2"],
    );
}

#[test]
fn supportcubic_on_by_object_copies_matches_native() {
    compare(
        "belt-supportcubic-by-object-copies",
        BY_OBJECT,
        &["--sparse-infill-pattern=supportcubic", "--scale=2"],
    );
}

fn with_modifier_pattern(pattern: &str) -> Vec<u8> {
    super::rewrite_project(MODIFIER_TWO_SLOTS, |member, bytes| {
        if member != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let needle = "<part id=\"2\" subtype=\"modifier_part\">";
        assert_eq!(xml.matches(needle).count(), 1);
        let replacement =
            format!("{needle}<metadata key=\"sparse_infill_pattern\" value=\"{pattern}\"/>");
        xml.replacen(needle, &replacement, 1).into_bytes()
    })
}

fn compare(label: &str, input: &[u8], options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt adaptive infill requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(label);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let args = vec![
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]
    .into_iter()
    .chain(options.iter().map(|option| (*option).to_owned()))
    .chain(std::iter::once("input.3mf".to_owned()))
    .collect::<Vec<_>>();
    stages::run(runner.bin(), args.clone(), stages::Stage::Slice, &work).unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    fs::create_dir(&out).unwrap();
    let borrowed = args.iter().map(String::as_str).collect::<Vec<_>>();
    let result = super::run_ares_with_args(&work, &borrowed);
    assert!(
        result.status.success(),
        "Ares exited {} in {work:?}",
        result.status
    );
    let actual = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &actual)
        .unwrap_or_else(|error| panic!("{error}; {work:?}"));
}
