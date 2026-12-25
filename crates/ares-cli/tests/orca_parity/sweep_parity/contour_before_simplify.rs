use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::OrcaRunner;

const MODIFIER_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-nonordinary-volumes/modifier.3mf");
const DOME_3MF: &[u8] =
    include_bytes!("../../../../../tests/parity/object-layer-profiles/dome.3mf");

const HEIGHT_RANGE_XML: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
<objects><object id=\"1\"><range min_z=\"1.4\" max_z=\"9.2\">\
<option opt_key=\"layer_height\">0.28</option>\
</range></object></objects>\n";

fn rewrite_3mf(
    base: &[u8],
    extra: Option<(&str, &[u8])>,
    mut transform: impl FnMut(&str, Vec<u8>) -> Vec<u8>,
) -> Vec<u8> {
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
    if let Some((name, data)) = extra {
        output
            .start_file(name, zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(data).unwrap();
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
fn contour_before_simplify_zaa_ironing_modifier_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_3mf(
        MODIFIER_3MF,
        Some((
            "Metadata/layer_config_ranges.xml",
            HEIGHT_RANGE_XML.as_bytes(),
        )),
        |name, bytes| {
            if name != "Metadata/model_settings.config" {
                return bytes;
            }
            let xml = String::from_utf8(bytes).unwrap();
            let needle = "<part id=\"3\" subtype=\"modifier_part\">";
            let replacement = format!(
                "{needle}<metadata key=\"zaa_enabled\" value=\"1\"/>\
                 <metadata key=\"ironing_type\" value=\"top\"/>"
            );
            assert!(xml.contains(needle));
            xml.replacen(needle, &replacement, 1).into_bytes()
        },
    );
    slice_bytes(&runner, "contour-before-simplify-zaa-ironing-", &project);
}

#[test]
fn contour_before_simplify_zaa_perimeters_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_3mf(DOME_3MF, None, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let needle = "<metadata key=\"extruder\" value=\"1\" />";
        let replacement = format!(
            "{needle}\n    <metadata key=\"zaa_enabled\" value=\"1\" />\n    \
             <metadata key=\"wall_loops\" value=\"2\" />"
        );
        assert!(xml.contains(needle));
        xml.replacen(needle, &replacement, 1).into_bytes()
    });
    slice_bytes(&runner, "contour-before-simplify-zaa-perimeters-", &project);
}

#[test]
fn contour_before_simplify_zaa_without_ironing_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_3mf(
        MODIFIER_3MF,
        Some((
            "Metadata/layer_config_ranges.xml",
            HEIGHT_RANGE_XML.as_bytes(),
        )),
        |name, bytes| {
            if name != "Metadata/model_settings.config" {
                return bytes;
            }
            let xml = String::from_utf8(bytes).unwrap();
            let needle = "<part id=\"3\" subtype=\"modifier_part\">";
            let replacement = format!(
                "{needle}<metadata key=\"zaa_enabled\" value=\"1\"/>\
                 <metadata key=\"top_surface_pattern\" value=\"rectilinear\"/>"
            );
            assert!(xml.contains(needle));
            xml.replacen(needle, &replacement, 1).into_bytes()
        },
    );
    slice_bytes(&runner, "contour-before-simplify-zaa-no-ironing-", &project);
}
