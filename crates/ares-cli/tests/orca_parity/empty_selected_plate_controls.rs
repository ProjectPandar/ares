//! Populated selection and later volume rejection must not migrate channels.
use crate::runner::{OrcaRunner, stages};

#[path = "print_volume_printable.rs"]
mod printable;
use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;
use std::fs;

const OUTSIDE: &str = "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume.";

#[cfg(target_os = "linux")]
mod cli {
    use super::OrcaRunner;
    use crate::empty_selected_plate::cli::compare_rejection;
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    const OFF_BED: &[u8] = include_bytes!(
        "../../../../.generated-fixtures/tests/parity/validation/print-volume-kobra3-off-bed.3mf"
    );

    #[test]
    fn unlisted_off_bed_object_fails_during_selected_import() {
        if let Some(runner) = OrcaRunner::from_env().unwrap() {
            compare_rejection(&runner, OFF_BED, "1", -6);
        }
    }

    #[test]
    fn all_plates_import_reaches_the_print_volume_check() {
        if let Some(runner) = OrcaRunner::from_env().unwrap() {
            compare_rejection(&runner, OFF_BED, "0", -50);
        }
    }

    #[test]
    fn listed_off_bed_object_reaches_the_print_volume_check() {
        if let Some(runner) = OrcaRunner::from_env().unwrap() {
            compare_rejection(&runner, &listed(2, 0), "1", -50);
        }
    }

    #[test]
    fn stale_instance_index_still_imports_the_listed_object() {
        if let Some(runner) = OrcaRunner::from_env().unwrap() {
            compare_rejection(&runner, &listed(2, 1), "1", -50);
        }
    }

    #[test]
    fn plate_listing_only_an_unknown_object_fails_during_import() {
        if let Some(runner) = OrcaRunner::from_env().unwrap() {
            compare_rejection(&runner, &listed(99, 0), "1", -6);
        }
    }

    fn listed(object: u32, instance: u32) -> Vec<u8> {
        let mut source = ZipArchive::new(Cursor::new(OFF_BED)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            if entry.name() != "Metadata/model_settings.config" {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let record = format!(
                r#"<model_instance><metadata key="object_id" value="{object}"/><metadata key="instance_id" value="{instance}"/><metadata key="identify_id" value="133"/></model_instance>"#
            );
            xml.insert_str(xml.find("</plate>").unwrap(), &record);
            output
                .start_file(entry.name(), SimpleFileOptions::default())
                .unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        }
        output.finish().unwrap().into_inner()
    }
}

#[test]
fn empty_selected_plate_control_populated_plate_two_preserves_native_stream() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = include_bytes!("../../../../tests/parity/validation/print-bed-two-plates-min.3mf");
    let root = crate::artifacts::root_from_env().unwrap();
    let directory = tempfile::Builder::new()
        .prefix("empty-plate-populated-")
        .tempdir_in(root)
        .unwrap()
        .keep();
    let path = directory.join("input.3mf");
    let output = directory.join("native");
    fs::write(&path, input).unwrap();
    fs::create_dir(&output).unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice",
            "2",
            "--outputdir",
            output.to_str().unwrap(),
            path.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    let native = fs::read(output.join("plate_2.gcode")).unwrap();
    #[cfg(target_os = "linux")]
    {
        let cli = directory.join("cli");
        fs::create_dir(&cli).unwrap();
        stages::run_exact_with_env(
            std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
            ["--slice", "2", "--outputdir", "cli", "input.3mf"].map(str::to_owned),
            &[],
            stages::Stage::Slice,
            &directory,
        )
        .unwrap();
        let stream = fs::read(cli.join("plate_2.gcode")).unwrap();
        crate::golden::compare_ordered_bytes_generator_only(&native, &stream).unwrap();
    }
    let actual = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project_plate(
            input.as_slice(),
            GenerationMetadata::default(),
            Some(2),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap();
    fs::write(directory.join("ares.gcode"), &actual).unwrap();
    fs::write(directory.join("orca.gcode"), &native).unwrap();
    let compared = crate::golden::compare_ordered_bytes_generator_only(&native, &actual);
    fs::write(directory.join("result.json"), serde_json::to_vec_pretty(&json!({
        "label": "empty-plate-control/plate2", "input": path,
        "status": if compared.is_ok() { "PASS" } else { "DIVERGENT" }, "difference": compared.as_ref().err(),
    })).unwrap()).unwrap();
    compared.unwrap();
}

#[test]
fn empty_selected_plate_control_nonempty_outside_volume_keeps_later_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = include_bytes!(
        "../../../../.generated-fixtures/tests/parity/validation/print-volume-kobra3-off-bed.3mf"
    );
    let root = crate::artifacts::root_from_env().unwrap();
    let directory = tempfile::Builder::new()
        .prefix("empty-plate-outside-")
        .tempdir_in(root)
        .unwrap()
        .keep();
    let path = directory.join("input.3mf");
    let output = directory.join("native");
    fs::write(&path, input).unwrap();
    fs::create_dir(&output).unwrap();
    // Import all plates as in the original off-bed O6 control; explicit plate1
    // would instead hit this fixture's importer membership/read boundary.
    let error = stages::run(
        runner.bin(),
        [
            "--slice",
            "0",
            "--outputdir",
            output.to_str().unwrap(),
            path.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
        stages::Stage::Slice,
        &directory,
    )
    .unwrap_err();
    let captured = error.captured.as_ref().unwrap();
    assert_eq!(captured.code, Some(if cfg!(unix) { 206 } else { -50 }));
    assert!(captured.stderr.is_empty());
    let native: serde_json::Value =
        serde_json::from_slice(&fs::read(output.join("result.json")).unwrap()).unwrap();
    assert_eq!(native["return_code"], -50);
    assert_eq!(native["error_string"], OUTSIDE);
    let actual = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project_plate(
            input.as_slice(),
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    fs::write(directory.join("result.json"), serde_json::to_vec_pretty(&json!({
        "label": "empty-plate-control/outside", "native": native, "ares": actual.as_ref().err().map(ToString::to_string),
        "ares_debug": format!("{actual:?}"), "source": "OrcaSlicer.cpp:5710-5724; unchanged print volume gate",
    })).unwrap()).unwrap();
    assert!(matches!(actual, Err(SliceError::NoSuitableObjects(ref text)) if text == OUTSIDE));
}
