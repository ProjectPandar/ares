use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::OrcaRunner;

const HIGH_FLOW_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/filament-volume-map/high-flow.3mf");
const OVERLAP_MODS_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/modifier-top-shell/classic-overlap.3mf");

fn rewrite_3mf(base: &[u8], mut transform: impl FnMut(&str, Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        let rewritten = transform(&name, bytes);
        output
            .start_file(&name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&rewritten).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn slice_bytes(runner: &OrcaRunner, prefix: &str, bytes: &[u8]) {
    let root = temp_root(prefix);
    let project = root.join("input.3mf");
    fs::write(&project, bytes).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        project.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(runner, &root, &argv);
}

#[test]
fn support_cubic_uncentered_object_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_3mf(HIGH_FLOW_3MF, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let needle = "<metadata key=\"extruder\" value=\"1\"/>";
        let replacement = format!(
            "{needle}\n    <metadata key=\"sparse_infill_pattern\" value=\"supportcubic\"/>"
        );
        assert!(xml.contains(needle));
        xml.replacen(needle, &replacement, 1).into_bytes()
    });
    slice_bytes(&runner, "support-cubic-uncentered-object-", &project);
}

#[test]
fn support_cubic_off_center_modifier_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_3mf(OVERLAP_MODS_3MF, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let needle = "<part id=\"3\" subtype=\"modifier_part\">";
        let replacement =
            format!("{needle}<metadata key=\"sparse_infill_pattern\" value=\"supportcubic\"/>");
        assert!(xml.contains(needle));
        xml.replacen(needle, &replacement, 1).into_bytes()
    });
    slice_bytes(&runner, "support-cubic-off-center-modifier-", &project);
}

#[test]
fn support_cubic_two_instances_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_3mf(HIGH_FLOW_3MF, |name, bytes| match name {
        "Metadata/model_settings.config" => {
            let xml = String::from_utf8(bytes).unwrap();
            let obj_needle = "<metadata key=\"extruder\" value=\"1\"/>";
            let obj_rep = format!(
                "{obj_needle}\n    <metadata key=\"sparse_infill_pattern\" value=\"supportcubic\"/>"
            );
            assert!(xml.contains(obj_needle));
            let xml = xml.replacen(obj_needle, &obj_rep, 1);
            let plate_needle = "</model_instance>";
            let second_instance = "\n    <model_instance>\n      \
                <metadata key=\"object_id\" value=\"2\"/>\n      \
                <metadata key=\"instance_id\" value=\"1\"/>\n      \
                <metadata key=\"identify_id\" value=\"46\"/>\n    \
                </model_instance>";
            assert!(xml.contains(plate_needle));
            xml.replacen(plate_needle, &format!("{plate_needle}{second_instance}"), 1)
                .into_bytes()
        }
        "3D/3dmodel.model" => {
            let xml = String::from_utf8(bytes).unwrap();
            let item_needle = "</build>";
            let second_item = "  <item objectid=\"2\" \
                p:UUID=\"00000003-b1ec-4553-aec9-835e5b724bb4\" \
                transform=\"1 0 0 0 1 0 0 0 1 145 110 0\" printable=\"1\" auto_drop=\"1\"/>\n ";
            assert!(xml.contains(item_needle));
            xml.replacen(item_needle, &format!("{second_item}{item_needle}"), 1)
                .into_bytes()
        }
        _ => bytes,
    });
    slice_bytes(&runner, "support-cubic-two-instances-", &project);
}

#[test]
fn support_cubic_bridge_over_infill_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_3mf(HIGH_FLOW_3MF, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let needle = "<metadata key=\"extruder\" value=\"1\"/>";
        let replacement = format!(
            "{needle}\n    \
            <metadata key=\"sparse_infill_pattern\" value=\"supportcubic\"/>\n    \
            <metadata key=\"dont_filter_internal_bridges\" value=\"nofilter\"/>\n    \
            <metadata key=\"enable_extra_bridge_layer\" value=\"internal_bridge_only\"/>"
        );
        assert!(xml.contains(needle));
        xml.replacen(needle, &replacement, 1).into_bytes()
    });
    slice_bytes(&runner, "support-cubic-bridge-over-infill-", &project);
}
