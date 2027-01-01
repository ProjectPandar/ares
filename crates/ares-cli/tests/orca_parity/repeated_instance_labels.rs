//! `bbs_3mf.cpp:2466-2500`, `Model.hpp:1433-1448`, `GCode.cpp:4286`: the command line
//! enables `use_loaded_id_for_label`, so a repeated saved `identify_id` stays repeated in
//! the labels and the whole G-code must still match both lanes.

#![cfg(target_os = "linux")]

use std::io::{Cursor, Read, Write};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use zip::write::SimpleFileOptions;

const X1C_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");

fn duplicate_x1c() -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(X1C_TWO_SLOTS)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replace(
                    "key=\"identify_id\" value=\"69\"",
                    "key=\"identify_id\" value=\"88\"",
                )
                .into_bytes();
        }
        output.start_file(entry.name(), options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn repeated_saved_instance_label_matches_native_complete_output() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let project = duplicate_x1c();
            let runner = OrcaRunner::from_env().unwrap().unwrap();
            let case = NativeCase::slice_live(&runner, &project, "repeated-instance-label-cli-");
            assert!(
                case.native
                    .lines()
                    .any(|line| line == "; model label id: 88,88"),
                "Native CLI must keep the repeated loaded label: {:?}",
                case.root
            );
            assert!(
                case.native
                    .lines()
                    .any(|line| line == "; start printing object, unique label id: 88"),
                "Native CLI labels keep loaded_id 88: {:?}",
                case.root
            );
            case.compare(ares_core::GenerationMetadata::deterministic(
                2026, 12, 31, 0, 0, 0,
            ));
        })
        .unwrap()
        .join()
        .unwrap();
}
