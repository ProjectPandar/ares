//! GCode.cpp:3426,4310,4912: omit the configuration block at either placement.
use std::io::{Cursor, Write};

use ares_core::GenerationMetadata;
use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};

const H2S: &[u8] = include_bytes!("../../../../../tests/parity/gcode-skip-config-block/h2s.3mf");
const ENDER3: &[u8] =
    include_bytes!("../../../../../tests/parity/gcode-skip-config-block/ender3.3mf");
const KEY: &str = "gcode_skip_config_block";

fn without_config_block(base: &[u8]) -> Vec<u8> {
    let mut settings = application::settings(base).unwrap();
    assert_eq!(
        settings.insert(KEY.to_owned(), json!("1")),
        Some(json!("0"))
    );
    let mut source = ZipArchive::new(Cursor::new(base)).unwrap();
    let mut dest = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let entry = source.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            dest.start_file(entry.name(), SimpleFileOptions::default())
                .unwrap();
            dest.write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            dest.raw_copy_file(entry).unwrap();
        }
    }
    dest.finish().unwrap().into_inner()
}

fn assert_config_block(output: &str, skip: bool, bbl: bool) {
    let starts = output
        .match_indices("; CONFIG_BLOCK_START\n")
        .collect::<Vec<_>>();
    let ends = output
        .match_indices("; CONFIG_BLOCK_END\n")
        .collect::<Vec<_>>();
    if skip {
        assert!(
            starts.is_empty() && ends.is_empty(),
            "config block is still present"
        );
    } else {
        let [(start, _)] = starts.as_slice() else {
            panic!("expected one config block start")
        };
        let [(end, _)] = ends.as_slice() else {
            panic!("expected one config block end")
        };
        assert!(start < end);
        if bbl {
            assert!(*end < output.find("; EXECUTABLE_BLOCK_START\n").unwrap());
        } else {
            assert!(output.find("; EXECUTABLE_BLOCK_END\n").unwrap() < *start);
            assert!(*end < output.find("; filament used [mm]").unwrap());
        }
    }
}

fn check(label: &str, base: &[u8], bbl: bool, skip: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let patched;
    let input = if skip {
        patched = without_config_block(base);
        patched.as_slice()
    } else {
        base
    };
    assert_eq!(
        application::settings(input).unwrap()[KEY],
        if skip { "1" } else { "0" }
    );
    let native = NativeCase::slice_live(&runner, input, label);
    assert_config_block(&native.native, skip, bbl);
    let (api, cli) = native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
    assert_config_block(std::str::from_utf8(&api).unwrap(), skip, bbl);
    assert_config_block(std::str::from_utf8(&cli).unwrap(), skip, bbl);
}

#[test]
fn h2s_default_keeps_the_config_block_in_the_header() {
    check("h2s-config-block-default-", H2S, true, false);
}

#[test]
fn h2s_skip_omits_the_entire_header_config_block() {
    check("h2s-config-block-skip-", H2S, true, true);
}

#[test]
fn ender3_default_keeps_the_config_block_before_footer_statistics() {
    check("ender3-config-block-default-", ENDER3, false, false);
}

#[test]
fn ender3_skip_omits_the_entire_footer_config_block() {
    check("ender3-config-block-skip-", ENDER3, false, true);
}
