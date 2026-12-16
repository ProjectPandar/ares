use std::{ffi::OsString, fs, io::Cursor, io::Read, io::Write, path::Path};

use serde_json::Value;

use super::super::cli_no_check::{inventory, run};
use super::{PROJECT, compare, outputs};
use crate::{artifacts, runner::OrcaRunner};

const SINGLE: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/overview.3mf");
const MK4: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");

#[test]
fn saved_triangle_limit_rejects_a_later_plate_before_any_export() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "23", "--slice", "0"],
        Some(2),
        &[],
        Some("plate 2: triangle count 24 exceeds the limit:23\n"),
    );
}

#[test]
fn saved_triangle_limit_rejects_the_first_plate_before_recording_settings() {
    verify(
        PROJECT,
        &["--mtcpp", "11", "--slice", "0"],
        Some(1),
        &[],
        Some("plate 1: triangle count 12 exceeds the limit:11\n"),
    );
}

#[test]
fn saved_triangle_limit_allows_a_plate_at_the_limit() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "24", "--slice", "0"],
        None,
        &[12, 24],
        None,
    );
}

#[test]
fn saved_triangle_limit_after_slice_does_not_apply() {
    verify(
        &two_plates_with_extra_cube(),
        &["--slice", "0", "--mtcpp", "23"],
        None,
        &[12, 24],
        None,
    );
}

#[test]
fn saved_triangle_limit_omitted_keeps_single_plate_output() {
    verify(SINGLE, &["--slice", "0"], None, &[12], None);
}

#[test]
fn saved_triangle_limit_omitted_keeps_all_plate_outputs() {
    verify(PROJECT, &["--slice", "0"], None, &[12, 12], None);
}

#[test]
fn saved_triangle_limit_debug_zero_suppresses_log() {
    verify(
        PROJECT,
        &["--debug", "0", "--mtcpp", "11", "--slice", "0"],
        Some(1),
        &[],
        None,
    );
}

#[test]
fn saved_triangle_limit_precedes_validation_and_logs_only_triangle() {
    verify(
        MK4,
        &["--mtcpp", "1", "--bridge-line-width", "50%", "--slice", "0"],
        Some(1),
        &[],
        Some("plate 1: triangle count 696 exceeds the limit:1\n"),
    );
}

fn verify(
    input: &[u8],
    flags: &[&str],
    rejected_plate: Option<u32>,
    counts: &[u32],
    expected_log: Option<&str>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-triangle-limit-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source_path = root.join("project.3mf");
    fs::write(&source_path, input).unwrap();
    let save_args = [
        OsString::from("--export-3mf"),
        OsString::from("saved.3mf"),
        source_path.into_os_string(),
    ];
    let saved = run(runner.bin(), &root, "resave", &save_args);
    assert!(saved.status.success(), "{root:?}: {saved:?}");
    let input_path = root.join("resave/cwd/saved.3mf");
    let saved_input = fs::read(&input_path).unwrap();
    let mut argv: Vec<OsString> = flags.iter().map(OsString::from).collect();
    argv.extend([
        "--outputdir".into(),
        "out".into(),
        input_path.clone().into(),
    ]);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let names: Vec<_> = (1..=counts.len())
        .map(|id| format!("plate_{id}.gcode"))
        .collect();
    let gcode_names: Vec<_> = names.iter().map(String::as_str).collect();
    let mut expected_inventory = gcode_names.clone();
    expected_inventory.push("result.json");

    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(rejected_plate.map_or(0, |_| 197)),
        "{root:?}"
    );
    assert!(native.stderr.is_empty(), "{root:?}");
    assert_eq!(
        inventory(&native_cwd.join("out")),
        expected_inventory,
        "{root:?}"
    );
    let expected = outputs(&native_cwd, true, &gcode_names);
    let report: Value = serde_json::from_slice(&expected.1).unwrap();
    assert_eq!(
        report["plate_index"],
        rejected_plate.unwrap_or(0),
        "{root:?}"
    );
    if rejected_plate.is_some() {
        assert_eq!(report["return_code"], -59, "{root:?}");
        assert!(report.get("sliced_plates").is_none(), "{root:?}");
    } else {
        assert_eq!(report["return_code"], 0, "{root:?}");
        let plates = report["sliced_plates"].as_array().unwrap();
        assert_eq!(plates.len(), counts.len(), "{root:?}");
        for (index, (plate, &count)) in plates.iter().zip(counts).enumerate() {
            assert_eq!(plate["id"], index + 1, "{root:?}");
            assert_eq!(plate["triangle_count"], count, "{root:?}");
        }
    }

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(fs::read(&input_path).unwrap(), saved_input, "{root:?}");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        inventory(&ares_cwd.join("out")),
        expected_inventory,
        "{root:?}"
    );
    let native_log = fs::read(native_cwd.join("00000.log")).ok();
    let ares_log = fs::read(ares_cwd.join("00000.log")).ok();
    assert_eq!(ares_log, native_log, "{root:?}");
    match expected_log {
        Some(line) => {
            let log = native_log.as_deref().unwrap_or_default();
            assert!(log.ends_with(line.as_bytes()), "{root:?}");
            assert_eq!(
                log.windows(line.len())
                    .filter(|window| *window == line.as_bytes())
                    .count(),
                1,
                "{root:?}"
            );
        }
        None => {
            for log in [&native_log, &ares_log].into_iter().flatten() {
                assert!(
                    !log.windows(b"triangle count".len())
                        .any(|window| window == b"triangle count".as_slice()),
                    "{root:?}"
                );
            }
        }
    }
    compare(
        &expected,
        &outputs(&ares_cwd, true, &gcode_names),
        false,
        &root,
    );
}

pub(super) fn two_plates_with_extra_cube() -> Vec<u8> {
    const BUILD_ITEM: &str = r#"  <item objectid="3" p:UUID="00000004-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 374 110 5" printable="1" auto_drop="1"/>"#;
    const INSTANCE: &str = r#"    <model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="15"/>
    </model_instance>"#;
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let (old, extra) = match entry.name() {
            "3D/3dmodel.model" => (
                BUILD_ITEM,
                BUILD_ITEM
                    .replace("00000004-", "00000005-")
                    .replace("374 110 5", "404 110 5"),
            ),
            "Metadata/model_settings.config" => (
                INSTANCE,
                INSTANCE
                    .replace(
                        r#"key="instance_id" value="0""#,
                        r#"key="instance_id" value="1""#,
                    )
                    .replace(
                        r#"key="identify_id" value="15""#,
                        r#"key="identify_id" value="16""#,
                    ),
            ),
            _ => {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
        };
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        assert_eq!(xml.matches(old).count(), 1);
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(xml.replace(old, &format!("{old}\n{extra}")).as_bytes())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}
