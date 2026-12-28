//! bbs_3mf.cpp:525-541,3053-3109,4023-4052,5153-5172: literal attributes.

use std::io::{Cursor, Read, Write};

use super::{CONTROL, OrcaRunner, fs, golden, native_stream_case, sha};
use crate::runner::native_api_cli::NativeCase;

const MODEL: &str = "3D/Objects/cube10.stl_1.model";
const MAIN: &str = "3D/3dmodel.model";
const FOREIGN: &str = "xmlns:f=\"urn:ares:synthetic-foreign\"";

#[path = "attributes/illegal_xml.rs"]
mod illegal_xml;
#[path = "attributes/layers.rs"]
mod layers;
#[path = "attributes/security.rs"]
mod security;
const UPSTREAM: &[&str] = &[
    "bbs_3mf.cpp:327,345-367,525-541,2610,2660,6110",
    "bbs_3mf.cpp:3053-3109,3646-3687,4023-4052,4118-4152,5153-5172,7760-7825",
];

macro_rules! attribute_case {
    ($name:ident, $label:literal, $(($member:expr, $element:literal, $attributes:expr)),+ $(,)?) => {
        #[test]
        fn $name() {
            check($label, &with_attributes(&[$(($member, $element, $attributes)),+]));
        }
    };
}

#[test]
fn unchanged_cube_control_matches_native_whole_output() {
    check("control", CONTROL);
}

attribute_case!(
    neutral_paint_seam_import_matches_native_whole_output,
    "neutral-paint-seam",
    (MODEL, "triangle", "paint_seam=\"\"")
);
attribute_case!(
    exported_paint_extensions_are_accepted,
    "export-paint-extensions",
    (
        MODEL,
        "triangle",
        "paint_seam=\"\" paint_texture_0=\"\" paint_texture_7=\"\" xmlns:slic3rpe=\"http://schemas.slic3r.org/3mf/2017/06\" slic3rpe:mmu_segmentation=\"\""
    )
);
attribute_case!(
    face_property_on_vertex_is_ignored,
    "wrong-element-face-property",
    (
        MODEL,
        "vertex",
        "face_property=\"1\" paint_color=\"not-used-on-a-vertex\""
    )
);
attribute_case!(
    metadata_preserve_is_ignored,
    "metadata-preserve",
    (MAIN, "metadata", "preserve=\"true\"")
);
attribute_case!(
    object_export_extensions_are_ignored,
    "object-export-extensions",
    (
        MODEL,
        "object",
        "partnumber=\"synthetic-part\" thumbnail=\"/Metadata/ignored.png\" BambuStudio:future=\"ignored\""
    )
);
attribute_case!(
    unknown_model_and_mesh_attributes_are_ignored,
    "unknown-main-and-resource",
    (MAIN, "model", "future_model=\"ignored\""),
    (MODEL, "mesh", "future_mesh=\"ignored\"")
);
attribute_case!(
    foreign_coordinate_is_not_an_alias,
    "foreign-known-coordinate",
    (MODEL, "vertex", format!("{FOREIGN} f:x=\"not-a-number\""))
);
attribute_case!(
    foreign_painted_attribute_is_ignored,
    "foreign-painted-attribute",
    (
        MODEL,
        "triangle",
        format!("{FOREIGN} f:paint_fuzzy_skin=\"not-a-paint-code\"")
    )
);
attribute_case!(
    formerly_rejected_painted_namespace_matches_native,
    "formerly-rejected-painted-namespace",
    (
        MODEL,
        "triangle",
        "xmlns:evil=\"https://example.invalid/production\" evil:paint_fuzzy_skin=\"4\""
    )
);
attribute_case!(
    unresolved_painted_prefix_is_ignored,
    "unresolved-painted-prefix",
    (
        MODEL,
        "triangle",
        "future:paint_fuzzy_skin=\"not-a-paint-code\""
    )
);
attribute_case!(
    xml_face_property_is_ignored,
    "xml-face-property",
    (MODEL, "triangle", "xml:face_property=\"1\"")
);
attribute_case!(
    production_uri_does_not_promote_another_prefix,
    "foreign-production-path",
    (
        MAIN,
        "component",
        "xmlns:q=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" q:path=\"/3D/missing.model\""
    )
);
attribute_case!(
    unprefixed_path_is_not_a_production_path,
    "unprefixed-path",
    (MAIN, "component", "path=\"/3D/missing.model\"")
);
attribute_case!(
    unicode_unknown_attribute_is_ignored,
    "unicode-unknown-attribute",
    (MODEL, "triangle", "未来属性=\"ignored\"")
);
attribute_case!(
    non_namespace_aware_numeric_local_name_is_ignored,
    "numeric-local-name",
    (MODEL, "triangle", "future:1noise=\"ignored\"")
);
attribute_case!(
    xml_path_is_not_a_production_path,
    "xml-path-lookalike",
    (MAIN, "component", "xml:path=\"/3D/missing.model\"")
);
attribute_case!(
    literal_production_path_ignores_prefix_uri,
    "literal-production-path-foreign-uri",
    (
        MAIN,
        "component",
        "xmlns:p=\"urn:ares:foreign-production-binding\""
    )
);
attribute_case!(
    model_settings_foreign_id_is_not_an_alias,
    "model-settings-known-lookalike",
    (
        "Metadata/model_settings.config",
        "object",
        format!("{FOREIGN} f:id=\"not-an-id\" future=\"ignored\"")
    )
);
attribute_case!(
    content_type_foreign_extension_is_not_an_alias,
    "content-type-known-lookalike",
    (
        "[Content_Types].xml",
        "Default",
        format!("{FOREIGN} f:Extension=\"not-the-extension\"")
    )
);
attribute_case!(
    relationship_foreign_target_is_not_an_alias,
    "relationship-known-lookalike",
    (
        "_rels/.rels",
        "Relationship",
        format!("{FOREIGN} f:Target=\"/3D/missing.model\"")
    )
);
attribute_case!(
    slice_info_foreign_key_is_not_an_alias,
    "slice-info-known-lookalike",
    (
        "Metadata/slice_info.config",
        "header_item",
        format!("{FOREIGN} f:key=\"ignored-key\" future=\"ignored\"")
    )
);

#[test]
fn layer_range_unknown_attribute_is_ignored() {
    let mut writer = zip::ZipWriter::new_append(Cursor::new(CONTROL.to_vec())).unwrap();
    writer
        .start_file(
            "Metadata/layer_config_ranges.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    writer.write_all(b"<objects xmlns:f=\"urn:ares:synthetic-foreign\" future=\"ignored\" f:id=\"not-an-id\"/>").unwrap();
    check(
        "layer-range-unknown",
        &writer.finish().unwrap().into_inner(),
    );
}

fn check(label: &str, project: &[u8]) {
    native_stream_case::check(
        ("model-xml-attributes", UPSTREAM),
        label,
        project,
        &sha(project),
        (false, |reference, _| {
            let runner = OrcaRunner::from_env().unwrap().unwrap();
            let control = NativeCase::slice(&runner, CONTROL, "model-xml-attributes-control-");
            let native = golden::normalize_one_generator_line(
                reference.native.as_bytes(),
                golden::GeneratorKind::Orca,
            )
            .unwrap();
            let original = golden::normalize_one_generator_line(
                control.native.as_bytes(),
                golden::GeneratorKind::Orca,
            )
            .unwrap();
            let difference =
                golden::first_difference(&original, &native).map(|value| value.to_string());
            fs::write(
                reference.root.join("attribute-provenance.json"),
                serde_json::to_vec_pretty(&serde_json::json!({
                    "recipe": "synthetic attribute mutation of repository cube control",
                    "case": label,
                    "source": "tests/parity/machine-acceleration-cache-rounding/stock-control.3mf",
                    "source_sha256": sha(CONTROL),
                    "variant_sha256": sha(project),
                    "user_input_used": false,
                    "native_control_root": control.root,
                    "native_control_difference": difference,
                    "public_import_error": ares_core::load_project(project)
                        .err().map(|error| error.to_string()),
                }))
                .unwrap(),
            )
            .unwrap();
            assert!(difference.is_none(), "Native control: {difference:?}");
        }),
    );
}

fn with_attributes(edits: &[(&str, &str, impl AsRef<str>)]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(CONTROL)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if !edits.iter().any(|(member, _, _)| *member == entry.name()) {
            writer.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        for (_, element, attributes) in edits
            .iter()
            .filter(|(member, _, _)| *member == entry.name())
        {
            let needle = format!("<{element}");
            let index = xml
                .match_indices(&needle)
                .find_map(|(index, _)| {
                    matches!(
                        xml.as_bytes()[index + needle.len()],
                        b' ' | b'>' | b'/' | b'\n'
                    )
                    .then_some(index + needle.len())
                })
                .unwrap();
            xml.insert_str(index, &format!(" {}", attributes.as_ref()));
        }
        writer
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
