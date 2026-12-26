use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::{comparator::Member, invoke, read_members, resaved};
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes};

const TWO_PLATES: &str = "validation/print-bed-two-plates.3mf";
const SINGLE_PLATE: &[u8] =
    include_bytes!("../../../../../tests/parity/ordered-brim-owner/ids-rev.3mf");
const BOTH_PLATES_IMAGES: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-many-plates/images-on-both-plates.3mf");

fn names(entries: &[Member]) -> Vec<&str> {
    entries.iter().map(|e| e.name.as_str()).collect()
}

fn strip_plate1_tags(text: &str, drop_plate1_tags: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut plate = 0u32;
    for line in text.split_inclusive('\n') {
        if line.contains("key=\"plater_id\"") {
            plate = if line.contains("value=\"1\"") { 1 } else { 2 };
        }
        let drop_line = plate == 1
            && drop_plate1_tags
                .iter()
                .any(|key| line.contains(&format!("key=\"{key}\"")));
        if !drop_line {
            out.push_str(line);
        }
    }
    out
}

fn set_pre_159_version(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if line.contains("<metadata name=\"Application\">") {
            out.push_str(" <metadata name=\"Application\">BambuStudio-01.04.02.13</metadata>\n");
        } else if !line.contains("<metadata name=\"OrcaSlicer\">") {
            out.push_str(line);
        }
    }
    out
}

fn patch_partial(
    base: &[u8],
    drop_members: &[&str],
    drop_plate1_tags: &[&str],
    pre_159: bool,
) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        if drop_members.contains(&name.as_str()) {
            continue;
        }
        let compression = member.compression();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/model_settings.config" && !drop_plate1_tags.is_empty() {
            let text = String::from_utf8(data).unwrap();
            data = strip_plate1_tags(&text, drop_plate1_tags).into_bytes();
        } else if name == "3D/3dmodel.model" && pre_159 {
            let text = String::from_utf8(data).unwrap();
            data = set_pre_159_version(&text).into_bytes();
        }
        let options = zip::write::SimpleFileOptions::default().compression_method(compression);
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn compare_partial_matrix(cases: &[(&str, Vec<u8>)], rows: &[(&str, &str, &[&str])]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let inputs = root.join("in");
    fs::create_dir_all(&inputs).unwrap();
    for (label, bytes) in cases {
        fs::write(inputs.join(format!("{label}.3mf")), bytes).unwrap();
    }
    for (label, route, extra) in rows {
        let input = inputs.join(format!("{label}.3mf"));
        let mut args = extra.to_vec();
        args.extend(["--export-3mf", "out.3mf", input.to_str().unwrap()]);
        let run = |bin: &Path, engine: &str| {
            let cwd = root
                .join(format!("{label}__{route}"))
                .join(engine)
                .join("cwd");
            fs::create_dir_all(&cwd).unwrap();
            assert_eq!(
                invoke(bin, &cwd, &args),
                Some(0),
                "{engine} failed on {label}/{route} in {cwd:?}"
            );
            let result = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
            (result, read_members(&cwd.join("out.3mf")))
        };
        let (native_res, mut native) = run(runner.bin(), "native");
        let (ares_res, mut ares) = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
        assert_eq!(native_res, ares_res, "{label}/{route} result.json");
        super::comparator::sort_object_models(&mut native);
        super::comparator::sort_object_models(&mut ares);
        assert_eq!(names(&native), names(&ares), "{label}/{route} members");
        for (expected, actual) in native.iter().zip(&ares) {
            if expected.name.ends_with(".png")
                || matches!(
                    expected.name.as_str(),
                    "Metadata/model_settings.config"
                        | "_rels/.rels"
                        | "[Content_Types].xml"
                        | "Metadata/slice_info.config"
                )
            {
                assert!(
                    expected.bytes == actual.bytes
                        || super::super::export_3mf_model_settings::object_record_permutation(
                            &expected.name,
                            &expected.bytes,
                            &actual.bytes,
                        ),
                    "{label}/{route} diff in {}",
                    expected.name
                );
            }
        }
    }
}

#[test]
fn unsliced_export_copies_second_plate_images_and_map() {
    resaved::compare_exports(TWO_PLATES, &[], |native, ares| {
        assert_eq!(names(native), names(ares));
        for (expected, actual) in native.iter().zip(ares) {
            assert!(expected.bytes == actual.bytes, "{}", expected.name);
        }
    });
}

#[test]
fn selecting_second_plate_regenerates_its_small_cover() {
    resaved::compare_exports(TWO_PLATES, &["--slice", "2"], |native, ares| {
        assert_eq!(names(native), names(ares));
        for (expected, actual) in native.iter().zip(ares) {
            if expected.name.ends_with(".png")
                || matches!(
                    expected.name.as_str(),
                    "Metadata/model_settings.config" | "_rels/.rels"
                )
            {
                assert!(expected.bytes == actual.bytes, "{}", expected.name);
            }
        }
    });
}

#[test]
fn single_plate_partial_previews_match_native() {
    const ONLY_PRIMARY_DROPS: &[&str] = &[
        "Metadata/plate_no_light_1.png",
        "Metadata/top_1.png",
        "Metadata/pick_1.png",
        "Metadata/plate_1_small.png",
    ];
    const ONLY_PRIMARY_TAGS: &[&str] = &["thumbnail_no_light_file", "top_file", "pick_file"];
    let cases = [
        (
            "only_primary_trimmed",
            patch_partial(SINGLE_PLATE, ONLY_PRIMARY_DROPS, ONLY_PRIMARY_TAGS, false),
        ),
        (
            "only_primary_kept",
            patch_partial(SINGLE_PLATE, ONLY_PRIMARY_DROPS, &[], false),
        ),
        (
            "missing_primary",
            patch_partial(
                SINGLE_PLATE,
                &["Metadata/plate_1.png", "Metadata/plate_1_small.png"],
                &["thumbnail_file"],
                false,
            ),
        ),
        (
            "three_no_pick",
            patch_partial(
                SINGLE_PLATE,
                &["Metadata/pick_1.png", "Metadata/plate_1_small.png"],
                &["pick_file"],
                false,
            ),
        ),
        (
            "pre_159_only_primary",
            patch_partial(SINGLE_PLATE, ONLY_PRIMARY_DROPS, ONLY_PRIMARY_TAGS, true),
        ),
    ];
    let rows: &[(&str, &str, &[&str])] = &[
        ("only_primary_trimmed", "unsliced", &[]),
        ("only_primary_trimmed", "slice_0", &["--slice", "0"]),
        ("only_primary_trimmed", "slice_1", &["--slice", "1"]),
        ("only_primary_trimmed", "arrange_1", &["--arrange", "1"]),
        ("only_primary_kept", "unsliced", &[]),
        ("only_primary_kept", "slice_1", &["--slice", "1"]),
        ("missing_primary", "unsliced", &[]),
        ("missing_primary", "slice_1", &["--slice", "1"]),
        ("three_no_pick", "unsliced", &[]),
        ("three_no_pick", "slice_1", &["--slice", "1"]),
        ("pre_159_only_primary", "unsliced", &[]),
        ("pre_159_only_primary", "slice_1", &["--slice", "1"]),
    ];
    compare_partial_matrix(&cases, rows);
}

#[test]
fn multi_plate_partial_previews_match_native() {
    const ONLY_PRIMARY_DROPS: &[&str] = &[
        "Metadata/plate_no_light_1.png",
        "Metadata/top_1.png",
        "Metadata/pick_1.png",
        "Metadata/plate_1_small.png",
    ];
    const ONLY_PRIMARY_TAGS: &[&str] = &["thumbnail_no_light_file", "top_file", "pick_file"];
    let cases = [
        (
            "p1_only_primary_trimmed",
            patch_partial(
                BOTH_PLATES_IMAGES,
                ONLY_PRIMARY_DROPS,
                ONLY_PRIMARY_TAGS,
                false,
            ),
        ),
        (
            "p1_only_primary_kept",
            patch_partial(BOTH_PLATES_IMAGES, ONLY_PRIMARY_DROPS, &[], false),
        ),
        (
            "p1_missing_primary_kept",
            patch_partial(
                BOTH_PLATES_IMAGES,
                &["Metadata/plate_1.png", "Metadata/plate_1_small.png"],
                &[],
                false,
            ),
        ),
        (
            "p1_two_primary_top",
            patch_partial(
                BOTH_PLATES_IMAGES,
                &[
                    "Metadata/plate_no_light_1.png",
                    "Metadata/pick_1.png",
                    "Metadata/plate_1_small.png",
                ],
                &["thumbnail_no_light_file", "pick_file"],
                false,
            ),
        ),
        (
            "pre_159_p1_only_primary",
            patch_partial(
                BOTH_PLATES_IMAGES,
                ONLY_PRIMARY_DROPS,
                ONLY_PRIMARY_TAGS,
                true,
            ),
        ),
    ];
    let rows: &[(&str, &str, &[&str])] = &[
        ("p1_only_primary_trimmed", "unsliced", &[]),
        ("p1_only_primary_trimmed", "slice_0", &["--slice", "0"]),
        ("p1_only_primary_trimmed", "slice_1", &["--slice", "1"]),
        ("p1_only_primary_trimmed", "slice_2", &["--slice", "2"]),
        ("p1_only_primary_trimmed", "orient_1", &["--orient", "1"]),
        ("p1_only_primary_trimmed", "arrange_1", &["--arrange", "1"]),
        ("p1_only_primary_kept", "unsliced", &[]),
        ("p1_only_primary_kept", "slice_1", &["--slice", "1"]),
        ("p1_only_primary_kept", "slice_2", &["--slice", "2"]),
        ("p1_missing_primary_kept", "unsliced", &[]),
        ("p1_missing_primary_kept", "slice_1", &["--slice", "1"]),
        ("p1_two_primary_top", "unsliced", &[]),
        ("p1_two_primary_top", "slice_0", &["--slice", "0"]),
        ("pre_159_p1_only_primary", "unsliced", &[]),
        ("pre_159_p1_only_primary", "slice_1", &["--slice", "1"]),
    ];
    compare_partial_matrix(&cases, rows);
}
