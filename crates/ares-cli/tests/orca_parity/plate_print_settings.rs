//! Plate Settings window's own bed type and print sequence
//! (`PartPlate::set_bed_type` / `set_print_seq`, `PartPlate.cpp:286-358`;
//! `bbs_3mf.cpp:8440-8482`).

use std::io::{Cursor, Read};

use ares_core::{ConfigOverrides, PlaterSession, ProcessPrintSequence, ProjectBedType};

use super::load;

const TWO_PLATES: &str = "tests/parity/object-list-range/list.3mf";

fn plate_metadata(saved: &[u8], plater_id: u32) -> Vec<(String, String)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut text = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    let id = format!("<metadata key=\"plater_id\" value=\"{plater_id}\"/>");
    let block = text
        .split("<plate>")
        .skip(1)
        .find(|block| block.contains(&id))
        .unwrap();
    let head = block.split("<model_instance>").next().unwrap();
    let mut entries = Vec::new();
    let mut rest = head;
    while let Some(pos) = rest.find("<metadata key=\"") {
        rest = &rest[pos + "<metadata key=\"".len()..];
        let (key, after) = rest.split_once("\" value=\"").unwrap();
        let (value, tail) = after.split_once("\"/>").unwrap();
        entries.push((key.to_owned(), value.to_owned()));
        rest = tail;
    }
    entries
}

fn metadata_value<'a>(entries: &'a [(String, String)], key: &str) -> Option<&'a str> {
    entries
        .iter()
        .find(|(entry_key, _)| entry_key == key)
        .map(|(_, value)| value.as_str())
}

#[test]
fn plate_print_settings_set_erase_and_real_change() {
    let mut session = load(TWO_PLATES);
    assert_eq!(session.plates()[0].bed_type, None);
    assert_eq!(session.plates()[0].print_sequence, None);
    assert!(!session.plate_has_settings(0));

    assert!(
        session
            .set_plate_print_settings(
                0,
                Some(ProjectBedType::TexturedPeiPlate),
                Some(ProcessPrintSequence::ByObject)
            )
            .unwrap()
    );
    let plate = &session.plates()[0];
    assert_eq!(plate.bed_type.as_deref(), Some("Textured PEI Plate"));
    assert_eq!(plate.print_sequence, Some(ProcessPrintSequence::ByObject));
    assert!(plate.has_plate_settings);
    assert!(!session.plates()[1].has_plate_settings);

    assert!(
        !session
            .set_plate_print_settings(
                0,
                Some(ProjectBedType::TexturedPeiPlate),
                Some(ProcessPrintSequence::ByObject)
            )
            .unwrap()
    );
    assert!(
        !session
            .set_plate_print_settings(
                1,
                Some(ProjectBedType::CoolPlate),
                Some(ProcessPrintSequence::ByLayer)
            )
            .unwrap()
    );
    assert_eq!(session.plates()[1].bed_type.as_deref(), Some("Cool Plate"));
    assert_eq!(
        session.plates()[1].print_sequence,
        Some(ProcessPrintSequence::ByLayer)
    );

    assert!(session.set_plate_print_settings(0, None, None).unwrap());
    assert_eq!(session.plates()[0].bed_type, None);
    assert_eq!(session.plates()[0].print_sequence, None);
    assert!(!session.plate_has_settings(0));
    assert!(!session.set_plate_print_settings(0, None, None).unwrap());
}

#[test]
fn saved_plate_print_settings_write_and_reopen() {
    let mut session = load(TWO_PLATES);
    assert!(
        session
            .set_plate_print_settings(
                0,
                Some(ProjectBedType::HighTempPlate),
                Some(ProcessPrintSequence::ByObject)
            )
            .unwrap()
    );
    assert!(
        !session
            .set_plate_print_settings(1, Some(ProjectBedType::CoolPlate), None)
            .unwrap()
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let first = plate_metadata(&saved, 1);
    assert_eq!(metadata_value(&first, "bed_type"), Some("High Temp Plate"));
    assert_eq!(metadata_value(&first, "print_sequence"), Some("by object"));
    let second = plate_metadata(&saved, 2);
    assert_eq!(metadata_value(&second, "bed_type"), Some("Cool Plate"));
    assert_eq!(metadata_value(&second, "print_sequence"), None);

    let reopened = PlaterSession::load(saved).unwrap();
    assert_eq!(
        reopened.plates()[0].bed_type.as_deref(),
        Some("High Temp Plate")
    );
    assert_eq!(
        reopened.plates()[0].print_sequence,
        Some(ProcessPrintSequence::ByObject)
    );
    assert_eq!(reopened.plates()[1].bed_type.as_deref(), Some("Cool Plate"));
    assert_eq!(reopened.plates()[1].print_sequence, None);
}

#[test]
fn duplicate_and_delete_plate_keep_the_right_values() {
    let mut session = load(TWO_PLATES);
    session
        .set_plate_print_settings(
            0,
            Some(ProjectBedType::TexturedPeiPlate),
            Some(ProcessPrintSequence::ByObject),
        )
        .unwrap();
    session
        .set_plate_print_settings(
            1,
            Some(ProjectBedType::EngineeringPlate),
            Some(ProcessPrintSequence::ByLayer),
        )
        .unwrap();
    let new_index = session.duplicate_plate().unwrap();
    assert_eq!(new_index, 2);
    assert_eq!(
        session.plates()[0].bed_type.as_deref(),
        Some("Textured PEI Plate")
    );
    assert_eq!(
        session.plates()[0].print_sequence,
        Some(ProcessPrintSequence::ByObject)
    );
    assert_eq!(
        session.plates()[1].bed_type.as_deref(),
        Some("Engineering Plate")
    );
    assert_eq!(
        session.plates()[1].print_sequence,
        Some(ProcessPrintSequence::ByLayer)
    );
    assert_eq!(session.plates()[2].bed_type, None);
    assert_eq!(session.plates()[2].print_sequence, None);
    assert!(!session.plate_has_settings(2));

    assert!(session.delete_plate(0));
    assert_eq!(
        session.plates()[0].bed_type.as_deref(),
        Some("Engineering Plate")
    );
    assert_eq!(
        session.plates()[0].print_sequence,
        Some(ProcessPrintSequence::ByLayer)
    );
    assert_eq!(session.plates()[1].bed_type, None);
    assert_eq!(session.plates()[1].print_sequence, None);
}

const TWO_FILAMENTS: &str = "tests/parity/print-order-as-obj-list/class-default.3mf";
const IDEX: &str = "{\"is_imex\": \"1\", \"imex_gantry_count\": \"1\", \"imex_tools_per_gantry\": \"2\", \"imex_nozzle_clearance_x\": \"5\", \"imex_nozzle_clearance_y\": \"5\", \"imex_mode_names\": [\"primary\", \"parallel\"], \"imex_mode_active_tools\": [\"\", \"0:P,1:M\"],";

fn idex_session(sequence: Option<ProcessPrintSequence>) -> PlaterSession {
    let input = std::fs::read(crate::runner::repo_root().join(TWO_FILAMENTS)).unwrap();
    let bytes = super::rewrite_archive(&input, |name, text| match name {
        "Metadata/project_settings.config" => Some(text.replacen(
            '{',
            &format!("{IDEX}\"imex_parallel_mode\": \"parallel\","),
            1,
        )),
        "3D/3dmodel.model" => Some(
            text.replace("110 116 5", "50 116 5")
                .replace("110 104 5", "50 104 5"),
        ),
        _ => None,
    });
    let mut session = PlaterSession::load(bytes).unwrap();
    if let Some(sequence) = sequence {
        session
            .set_plate_print_settings(0, None, Some(sequence))
            .unwrap();
    }
    session
}

#[test]
fn by_object_plate_with_two_filaments_does_not_count_the_prime_tower() {
    let validate = |sequence| {
        let session = idex_session(sequence);
        let overrides = ConfigOverrides::default();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(ares_core::validate_plater_plate(
                &session,
                ares_core::PlaterValidation {
                    plate: Some(1),
                    overrides: &overrides,
                },
                ares_core::SlicerContext::new(0),
            ))
    };
    let imex =
        |result: Result<ares_core::PlateValidationOutcome, ares_core::SliceError>| match result {
            Ok(outcome) => outcome.placement.imex_error,
            Err(error) => error
                .validation_placement()
                .and_then(|placement| placement.imex_error.clone()),
        };
    let by_layer = imex(validate(None));
    assert!(
        by_layer
            .as_deref()
            .is_some_and(|text| text.contains("prime tower")),
        "ByLayer prints the tower, which must collide with the mirror zone: {by_layer:?}"
    );
    let by_object = imex(validate(Some(ProcessPrintSequence::ByObject)));
    assert_eq!(by_object, None, "ByObject must not count the tower");
}

#[test]
fn saved_plate_bed_type_and_sequence_slice_both_plates_like_native() {
    use crate::case_support::cli_no_check::{inventory, run};
    use crate::golden::compare_ordered_bytes_generator_only;
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("plate print settings Native unavailable");
        return;
    };
    let mut session = load(TWO_PLATES);
    assert!(
        session
            .set_plate_print_settings(
                1,
                Some(ProjectBedType::TexturedPeiPlate),
                Some(ProcessPrintSequence::ByObject),
            )
            .unwrap()
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    for plate in ["1", "2"] {
        let root = tempfile::Builder::new()
            .prefix(&format!("plate-print-settings-{plate}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("input.3mf");
        std::fs::write(&input, &saved).unwrap();
        let argv = [
            "--debug".into(),
            "0".into(),
            "--slice".into(),
            plate.into(),
            "--outputdir".into(),
            "out".into(),
            input.clone().into_os_string(),
        ];
        let native = run(runner.bin(), &root, "native", &argv);
        let ares = run(
            std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
            &root,
            "ares",
            &argv,
        );
        let native_cwd = root.join("native/cwd");
        let ares_cwd = root.join("ares/cwd");
        assert_eq!(
            native.status.code(),
            Some(0),
            "plate {plate}: Native failed: {root:?}"
        );
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "plate {plate}: exit: {root:?}"
        );
        assert_eq!(
            ares.stderr, native.stderr,
            "plate {plate}: stderr: {root:?}"
        );
        assert_eq!(
            ares.stdout, native.stdout,
            "plate {plate}: stdout: {root:?}"
        );
        assert_eq!(
            inventory(&ares_cwd),
            inventory(&native_cwd),
            "plate {plate}: inventory: {root:?}"
        );
        let native_gcode =
            std::fs::read(native_cwd.join(format!("out/plate_{plate}.gcode"))).unwrap();
        let ares_gcode = std::fs::read(ares_cwd.join(format!("out/plate_{plate}.gcode"))).unwrap();
        compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
            .unwrap_or_else(|error| panic!("plate {plate}: G-code differs: {error}: {root:?}"));
    }
}
