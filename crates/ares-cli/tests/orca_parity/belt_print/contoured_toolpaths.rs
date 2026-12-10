use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::json;

use super::{ARGS, OrcaRunner, golden, run_ares, stages};

const CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-contoured-toolpaths/control.3mf");
const CONTOURED: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-contoured-toolpaths/contoured.3mf");
const STOCK_CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-contoured-toolpaths/stock-control.3mf");
const STOCK_CONTOURED: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-contoured-toolpaths/stock-contoured.3mf");
const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/by-object.3mf");

#[test]
fn matches_contoured_belt_toolpaths_and_changes_the_standard_motion_stream() {
    compare_pair("standard", CONTROL, CONTOURED);
}

#[test]
fn matches_contoured_belt_toolpaths_and_changes_the_stock_motion_stream() {
    compare_pair("stock", STOCK_CONTROL, STOCK_CONTOURED);
}

#[tokio::test]
async fn matches_one_placement_contoured_belt_toolpaths_through_cli_and_api() {
    compare_one_placement("one-placement-contoured", true).await;
}

#[tokio::test]
async fn matches_one_placement_belt_toolpaths_control_through_cli_and_api() {
    compare_one_placement("one-placement-control", false).await;
}

#[tokio::test]
async fn matches_multipart_contoured_belt_toolpaths_through_cli_and_api() {
    compare_multipart("multipart-contoured", true).await;
}

#[tokio::test]
async fn matches_multipart_belt_toolpaths_control_through_cli_and_api() {
    compare_multipart("multipart-control", false).await;
}

#[tokio::test]
async fn matches_two_object_contoured_belt_toolpaths_through_cli_and_api() {
    compare_two_objects("two-objects-contour-both", false).await;
}

#[tokio::test]
async fn matches_single_two_object_contoured_belt_toolpath_through_cli_and_api() {
    compare_two_objects("two-objects-contour-one-object", true).await;
}

async fn compare_one_placement(label: &str, contoured: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "one-placement contour parity requires Native OrcaSlicer",
        );
        return;
    };
    let input = one_placement_project(contoured);
    let work = runner
        .work_dir()
        .join(format!("contoured-toolpaths-{label}"));
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    fs::create_dir(&out).unwrap();
    let result = run_ares(&work);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let cli = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &cli)
        .unwrap_or_else(|error| panic!("CLI: {error}; {work:?}"));
    let api = crate::runner::application::slice_project_plate_validated(
        &input,
        GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_or_else(|error| panic!("public API: {error:?}; {work:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("public API: {error}; {work:?}"));
}

fn one_placement_project(contoured: bool) -> Vec<u8> {
    const FIXTURE: &[u8] =
        include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");
    super::rewrite_project(FIXTURE, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        for (key, value) in [
            ("zaa_enabled", if contoured { "1" } else { "0" }),
            ("zaa_minimize_perimeter_height", "0"),
            ("zaa_min_z", "0.01"),
            ("zaa_dont_alternate_fill_direction", "0"),
            ("wall_loops", "1"),
            ("bottom_shell_layers", "2"),
            ("top_shell_layers", "0"),
            ("sparse_infill_density", "0%"),
            ("enable_support", "0"),
            ("brim_type", "no_brim"),
            ("brim_width", "0"),
        ] {
            config.insert(key.to_owned(), json!(value));
        }
        serde_json::to_vec(&config).unwrap()
    })
}

async fn compare_two_objects(label: &str, one_object_override: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("two-object contour parity requires Native OrcaSlicer");
        return;
    };
    let input = two_object_project(one_object_override);
    let work = runner
        .work_dir()
        .join(format!("contoured-toolpaths-{label}"));
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    fs::create_dir(&out).unwrap();
    let result = run_ares(&work);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let cli = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &cli)
        .unwrap_or_else(|error| panic!("CLI: {error}; {work:?}"));
    let api = crate::runner::application::slice_project_plate_validated(
        &input,
        GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_or_else(|error| panic!("public API: {error:?}; {work:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("public API: {error}; {work:?}"));
}

fn two_object_project(one_object_override: bool) -> Vec<u8> {
    super::rewrite_project(TWO_OBJECTS, |member, bytes| match member {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&bytes).unwrap();
            for (key, value) in [
                ("zaa_enabled", if one_object_override { "0" } else { "1" }),
                ("zaa_minimize_perimeter_height", "0"),
                ("zaa_min_z", "0.01"),
                ("zaa_dont_alternate_fill_direction", "0"),
                ("print_sequence", "by layer"),
                ("wall_loops", "1"),
                ("bottom_shell_layers", "2"),
                ("top_shell_layers", "0"),
                ("sparse_infill_density", "0%"),
                ("enable_support", "0"),
                ("enforce_support_layers", "0"),
                ("detect_thin_wall", "0"),
                ("overhang_reverse", "0"),
                ("timelapse_type", "0"),
                ("enable_wrapping_detection", "0"),
                ("skirt_loops", "0"),
                ("skirt_height", "0"),
                ("enable_prime_tower", "0"),
                ("enable_belt_purge_tower", "0"),
                ("brim_type", "no_brim"),
                ("brim_width", "0"),
                ("leading_brim_length", "0"),
                ("extra_brim_width", "0"),
            ] {
                config.insert(key.to_owned(), serde_json::json!(value));
            }
            serde_json::to_vec(&config).unwrap()
        }
        "Metadata/model_settings.config" if one_object_override => {
            let xml = String::from_utf8(bytes).unwrap();
            xml.replacen(
                "  <object id=\"4\">",
                "  <object id=\"4\">\n    <metadata key=\"zaa_enabled\" value=\"1\"/>",
                1,
            )
            .into_bytes()
        }
        _ => bytes,
    })
}

async fn compare_multipart(label: &str, contoured: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("multipart contour parity requires Native OrcaSlicer");
        return;
    };
    let input = multipart_project(contoured);
    let work = runner
        .work_dir()
        .join(format!("contoured-toolpaths-{label}"));
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    fs::create_dir(&out).unwrap();
    let result = run_ares(&work);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let cli = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &cli)
        .unwrap_or_else(|error| panic!("CLI: {error}; {work:?}"));
    let api = crate::runner::application::slice_project_plate_validated(
        &input,
        GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_or_else(|error| panic!("public API: {error:?}; {work:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("public API: {error}; {work:?}"));
}

fn multipart_project(contoured: bool) -> Vec<u8> {
    const FIXTURE: &[u8] =
        include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-multipart-two-slots.3mf");
    super::rewrite_project(FIXTURE, |member, bytes| match member {
        "Metadata/project_settings.config" => {
            let mut config: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&bytes).unwrap();
            for (key, value) in [
                ("zaa_enabled", if contoured { "1" } else { "0" }),
                ("zaa_minimize_perimeter_height", "0"),
                ("zaa_min_z", "0.01"),
                ("zaa_dont_alternate_fill_direction", "0"),
                ("wall_loops", "1"),
                ("bottom_shell_layers", "2"),
                ("top_shell_layers", "0"),
                ("sparse_infill_density", "0%"),
                ("enable_support", "0"),
                ("brim_type", "no_brim"),
                ("brim_width", "0"),
            ] {
                config.insert(key.to_owned(), json!(value));
            }
            serde_json::to_vec(&config).unwrap()
        }
        "Metadata/model_settings.config" => String::from_utf8(bytes)
            .unwrap()
            .replacen(
                "<part id=\"3\" subtype=\"normal_part\">",
                "<part id=\"3\" subtype=\"normal_part\"><metadata key=\"wall_loops\" value=\"2\"/>",
                1,
            )
            .into_bytes(),
        _ => bytes,
    })
}

fn compare_pair(label: &str, control: &[u8], contoured: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("contoured belt toolpaths require Native OrcaSlicer");
        return;
    };
    let control_output = slice_native(&runner, &format!("{label}-control"), control);
    let contoured_output = slice_native(&runner, &format!("{label}-contoured"), contoured);
    assert_ne!(
        motion_stream(&control_output),
        motion_stream(&contoured_output),
        "Native contouring must change the motion stream for {label}"
    );
    compare_ares(
        &runner,
        &format!("{label}-control"),
        control,
        &control_output,
    );
    compare_ares(
        &runner,
        &format!("{label}-contoured"),
        contoured,
        &contoured_output,
    );
}

fn slice_native(runner: &OrcaRunner, label: &str, project: &[u8]) -> Vec<u8> {
    let work = runner
        .work_dir()
        .join(format!("contoured-toolpaths-{label}"));
    fs::create_dir_all(work.join("out")).unwrap();
    fs::write(work.join("input.3mf"), project).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    let native = fs::read(work.join("out/plate_1.gcode")).unwrap();
    fs::rename(work.join("out"), work.join("native")).unwrap();
    native
}

fn compare_ares(runner: &OrcaRunner, label: &str, project: &[u8], native: &[u8]) {
    let work = runner
        .work_dir()
        .join(format!("contoured-toolpaths-{label}"));
    fs::create_dir_all(work.join("out")).unwrap();
    fs::write(work.join("input.3mf"), project).unwrap();
    let result = run_ares(&work);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let actual = fs::read(work.join("out/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(native, &actual)
        .unwrap_or_else(|error| panic!("{error}; {work:?}"));
}

fn motion_stream(gcode: &[u8]) -> Vec<&[u8]> {
    gcode
        .split(|&byte| byte == b'\n')
        .filter(|line| {
            line.starts_with(b"G0 ")
                || line.starts_with(b"G1 ")
                || line.starts_with(b"G2 ")
                || line.starts_with(b"G3 ")
        })
        .collect()
}
