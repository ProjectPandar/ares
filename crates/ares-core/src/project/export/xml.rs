use std::fmt::Write;

use super::saved_assets::PREVIEW_REFERENCES;
use super::{BAMBU_VERSION, ObjectEntry, SlicedMembers, scene::SceneLayout};
use crate::ORCA_SLICER_COMPATIBILITY_VERSION as ORCA_VERSION;
use crate::Transform3d;
use crate::project::model_settings::Metadata;

mod plate;
mod relationships;
mod slice_info;

pub(super) use plate::plate_json;
pub(super) use relationships::{gcode_relationship, relationships, root_relationships};
pub(super) use slice_info::slice_info;

const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
const MODEL_OPEN: &str = concat!(
    "<model unit=\"millimeter\" xml:lang=\"en-US\" ",
    "xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" ",
    "xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" ",
    "xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" requiredextensions=\"p\">\n"
);
const VERSION_METADATA: &str = " <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n";
fn transform_3mf(transform: Transform3d, digits: usize) -> String {
    let column_major = transform.to_column_major();
    let values = column_major
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|column| &column[..3])
        .copied();
    numbers(values, digits)
}

pub(super) fn content_types() -> String {
    let mut out = format!(
        "{DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n"
    );
    for (extension, media_type) in [
        (
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        ),
        (
            "model",
            "application/vnd.ms-package.3dmanufacturing-3dmodel+xml",
        ),
        ("png", "image/png"),
        ("jpg", "image/jpeg"),
        ("jpeg", "image/jpeg"),
        ("json", "application/json"),
        ("gcode", "text/x.gcode"),
    ] {
        writeln!(
            out,
            " <Default Extension=\"{extension}\" ContentType=\"{media_type}\"/>"
        )
        .unwrap();
    }
    out.push_str("</Types>");
    out
}

pub(super) fn main_model(
    objects: &[ObjectEntry<'_>],
    loaded_orca_version: Option<&str>,
    cover_targets: &[Option<String>; 2],
    metadata: &[(String, String)],
) -> String {
    // bbs_3mf.cpp:7234-7299: standard tags in ascending key order, then each
    // metadata pair replaces or inserts at its sorted position.
    let mut entries: Vec<(String, String, bool)> = vec![
        (
            "Application".to_owned(),
            format!("BambuStudio-{BAMBU_VERSION}"),
            false,
        ),
        ("BambuStudio:3mfVersion".to_owned(), "1".to_owned(), false),
    ];
    for name in [
        "Copyright",
        "CreationDate",
        "Description",
        "Designer",
        "DesignerCover",
        "DesignerUserId",
        "License",
        "ModificationDate",
        "Origin",
    ] {
        if name == "Origin"
            && let Some(version) = loaded_orca_version
        {
            entries.push((
                "OrcaSlicer".to_owned(),
                quick_xml::escape::escape(version).into_owned(),
                false,
            ));
        }
        entries.push((name.to_owned(), String::new(), false));
    }
    for (key, target) in ["Thumbnail_Middle", "Thumbnail_Small"]
        .into_iter()
        .zip(cover_targets)
    {
        if let Some(target) = target {
            entries.push((
                key.to_owned(),
                quick_xml::escape::escape(target).into_owned(),
                false,
            ));
        }
    }
    entries.push(("Title".to_owned(), String::new(), false));
    for (name, value) in metadata {
        let value = quick_xml::escape::escape(value).into_owned();
        match entries.iter().position(|(key, _, _)| key == name) {
            Some(index) => entries[index] = (name.clone(), value, true),
            None => {
                let index = entries.partition_point(|(key, _, _)| key < name);
                entries.insert(index, (name.clone(), value, true));
            }
        }
    }
    let mut out = format!("{DECL}{MODEL_OPEN}");
    for (key, value, from_metadata) in &entries {
        // bbs_3mf.cpp:7297,7304-7306: metadata values escape again at write.
        let value = if *from_metadata {
            quick_xml::escape::escape(value).into_owned()
        } else {
            value.clone()
        };
        writeln!(out, " <metadata name=\"{key}\">{value}</metadata>").unwrap();
        if key == "Application" {
            writeln!(
                out,
                " <metadata name=\"OrcaSlicer\">{ORCA_VERSION}</metadata>"
            )
            .unwrap();
        }
    }
    out.push_str(" <resources>\n");
    for object in objects {
        let ObjectEntry { id, backup_id, .. } = object;
        let suffix = object.uuid_suffix();
        writeln!(out, "  <object id=\"{id}\" p:UUID=\"{backup_id:08x}{suffix}\" type=\"model\">\n   <components>").unwrap();
        for (index, (id, prefix, part)) in object.parts().enumerate() {
            let path = quick_xml::escape::escape(&objects[object.mesh_owner(index)].path);
            // The model stream uses float::max_digits10 (bbs_3mf.cpp:7143–7151).
            let transform = transform_3mf(part.transform, 9);
            writeln!(out, "    <component p:path=\"/{path}\" objectid=\"{id}\" p:UUID=\"{prefix:08x}-b206-40ff-9872-83e8017abed1\" transform=\"{transform}\"/>").unwrap();
        }
        out.push_str("   </components>\n  </object>\n");
    }
    out.push_str(" </resources>\n");
    // bbs_3mf.cpp:7857-7860: an empty build list is a self-closing tag.
    if objects.is_empty() {
        out.push_str(" <build/>\n</model>\n");
        return out;
    }
    out.push_str(" <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\n");
    for object in objects {
        let id = object.id;
        for instance in &object.object.instances {
            let transform = transform_3mf(instance.transform, 9);
            let printable = u8::from(instance.printable);
            writeln!(out, "  <item objectid=\"{id}\" p:UUID=\"{id:08x}-b1ec-4553-aec9-835e5b724bb4\" transform=\"{transform}\" printable=\"{printable}\"/>").unwrap();
        }
    }
    out.push_str(" </build>\n</model>\n");
    out
}

pub(super) fn mesh_model(object: &ObjectEntry<'_>) -> String {
    let mut out = format!("{DECL}{MODEL_OPEN}{VERSION_METADATA} <resources>\n");
    for (id, prefix, part) in object.meshes() {
        writeln!(out, "  <object id=\"{id}\" p:UUID=\"{prefix:08x}-81cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n   <mesh>\n    <vertices>").unwrap();
        for [x, y, z] in &part.mesh.vertices {
            if part.mesh.use_f32_vertices {
                writeln!(
                    out,
                    "     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",
                    f32_number(*x),
                    f32_number(*y),
                    f32_number(*z)
                )
                .unwrap();
            } else {
                writeln!(out, "     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>").unwrap();
            }
        }
        out.push_str("    </vertices>\n    <triangles>\n");
        for [a, b, c] in &part.mesh.triangles {
            writeln!(out, "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>").unwrap();
        }
        out.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    out.push_str(" </resources>\n <build/>\n</model>\n");
    out
}

pub(super) fn metadata(out: &mut String, indent: &str, key: &str, value: &str) {
    let key = quick_xml::escape::escape(key);
    let value = quick_xml::escape::escape(value);
    writeln!(out, "{indent}<metadata key=\"{key}\" value=\"{value}\"/>").unwrap();
}

fn write_metadata(out: &mut String, indent: &str, records: &[Metadata]) {
    for Metadata { key, value } in records {
        metadata(out, indent, key, value);
    }
}

pub(super) fn model_settings(
    objects: &[ObjectEntry<'_>],
    sliced: (Option<&[SlicedMembers]>, Option<usize>),
    saved_instance_id: Option<u32>,
    scene: Option<&SceneLayout<'_>>,
    skip_model: bool,
) -> String {
    let mut out = format!("{DECL}<config>\n");
    // bbs_3mf.cpp:8305,8575,8617: SkipModel writes no objects, plate instances or assemble block.
    let model_objects = if skip_model { &[][..] } else { objects };
    for object in model_objects {
        let id = object.id;
        let auto_drop = u8::from(object.object.auto_drop);
        writeln!(out, "  <object id=\"{id}\" auto_drop=\"{auto_drop}\">").unwrap();
        metadata(&mut out, "    ", "name", &object.object.name);
        write_metadata(&mut out, "    ", &object.object.metadata);
        for (id, _, part) in object.parts() {
            let name = quick_xml::escape::escape(&part.mesh.name);
            let filename = quick_xml::escape::escape(&part.source_file);
            // `_add_model_config_file_to_archive` uses double::max_digits10 (bbs_3mf.cpp:8301).
            let values = part.matrix.as_matrix().iter().flatten().copied();
            let matrix = numbers(values, 17);
            let [x, y, z] = source_offsets(part);

            let (source_object, source_volume) = (part.source_object, part.source_volume);
            let subtype = part.subtype();
            writeln!(out, "    <part id=\"{id}\" subtype=\"{subtype}\">\n      <metadata key=\"name\" value=\"{name}\"/>\n      <metadata key=\"matrix\" value=\"{matrix}\"/>").unwrap();
            if !filename.is_empty() {
                writeln!(out, "      <metadata key=\"source_file\" value=\"{filename}\"/>\n      <metadata key=\"source_object_id\" value=\"{source_object}\"/>\n      <metadata key=\"source_volume_id\" value=\"{source_volume}\"/>\n      <metadata key=\"source_offset_x\" value=\"{x}\"/>\n      <metadata key=\"source_offset_y\" value=\"{y}\"/>\n      <metadata key=\"source_offset_z\" value=\"{z}\"/>").unwrap();
            }
            write_metadata(&mut out, "      ", &part.metadata);
            let stats = part.mesh_stat.as_ref();
            let edges = stats.map_or(0, |stat| stat.edges_fixed);
            let degenerate = stats.map_or(0, |stat| stat.degenerate_facets);
            let removed = stats.map_or(0, |stat| stat.facets_removed);
            let reversed = stats.map_or(0, |stat| stat.facets_reversed);
            let backwards = stats.map_or(0, |stat| stat.backwards_edges);
            writeln!(out, "      <mesh_stat edges_fixed=\"{edges}\" degenerate_facets=\"{degenerate}\" facets_removed=\"{removed}\" facets_reversed=\"{reversed}\" backwards_edges=\"{backwards}\"/>\n    </part>").unwrap();
        }
        out.push_str("  </object>\n");
    }
    if let Some(scene) = scene {
        scene.write_plates(&mut out, objects);
    } else {
        write_package_plates(&mut out, objects, sliced, saved_instance_id, skip_model);
    }
    if !skip_model {
        write_assemble(&mut out, model_objects);
    }
    out.push_str("</config>\n");
    out
}

fn write_package_plates(
    out: &mut String,
    objects: &[ObjectEntry<'_>],
    (sliced, plate_count): (Option<&[SlicedMembers]>, Option<usize>),
    saved_instance_id: Option<u32>,
    skip_model: bool,
) {
    let count = plate_count.unwrap_or_else(|| sliced.map_or(1, <[_]>::len));
    for plate_id in 1..=count {
        let plate = sliced.and_then(|members| {
            members
                .iter()
                .find(|member| member.plate as usize == plate_id)
        });
        let gcode_file = plate
            .map(|_| format!("Metadata/plate_{plate_id}.gcode"))
            .unwrap_or_default();
        writeln!(out, "  <plate>\n    <metadata key=\"plater_id\" value=\"{plate_id}\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>\n    <metadata key=\"gcode_file\" value=\"{gcode_file}\"/>").unwrap();
        if plate.is_some_and(|plate| plate.previews.is_some()) {
            for (key, path) in PREVIEW_REFERENCES {
                metadata(out, "    ", key, path);
            }
        }
        let saved_object = saved_instance_id.map(|id| (0, id));
        let object_ids = plate.map_or(saved_object.as_slice(), |plate| plate.object_ids.as_slice());
        for &(model_index, identify_id) in if skip_model { &[][..] } else { object_ids } {
            let id = objects[model_index].id;
            writeln!(out, "    <model_instance>\n      <metadata key=\"object_id\" value=\"{id}\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"{identify_id}\"/>\n    </model_instance>").unwrap();
        }
        out.push_str("  </plate>\n");
    }
}

fn write_assemble(out: &mut String, objects: &[ObjectEntry<'_>]) {
    out.push_str("  <assemble>\n");
    for object in objects {
        let id = object.id;
        for (ordinal, instance) in object.object.instances.iter().enumerate() {
            let Some((transform, offset)) = instance.assemble else {
                continue;
            };
            // bbs_3mf.cpp:8301,8617–8647 streams the initialized state at double::max_digits10.
            let transform = transform_3mf(transform, 17);
            let offset = numbers(offset.into_iter(), 17);
            writeln!(out, "   <assemble_item object_id=\"{id}\" instance_id=\"{ordinal}\" transform=\"{transform}\" offset=\"{offset}\" />").unwrap();
        }
    }
    out.push_str("  </assemble>\n");
}

pub(super) fn filament_sequence(members: &[SlicedMembers], count: usize) -> Vec<u8> {
    let mut result = String::from("{");
    for id in 1..=count {
        if id > 1 {
            result.push(',');
        }
        write!(result, "\"plate_{id}\":").unwrap();
        let Some(member) = members.iter().find(|member| member.plate as usize == id) else {
            result.push_str("{\"nozzle_sequence\":[],\"optimal_assignment\":[],\"sequence\":[]}");
            continue;
        };
        result.push_str("{\"nozzle_sequence\":[0],\"optimal_assignment\":[");
        for (slot, id) in member.filament_map.iter().enumerate() {
            if slot > 0 {
                result.push(',');
            }
            write!(result, "{}", id.saturating_sub(1).max(0)).unwrap();
        }
        write!(result, "],\"sequence\":[{}]}}", member.logical_filament + 1).unwrap();
    }
    result.push('}');
    result.into_bytes()
}

pub(super) fn slice_info_many(members: &[SlicedMembers]) -> String {
    if members.len() == 1 {
        return String::from_utf8(members[0].slice_info.clone()).unwrap();
    }
    let mut result = String::new();
    let first = String::from_utf8(members[0].slice_info.clone()).unwrap();
    let header_end = first.find("  <plate>\n").unwrap();
    result.push_str(&first[..header_end]);
    for member in members {
        let info = String::from_utf8(member.slice_info.clone()).unwrap();
        let start = info.find("  <plate>\n").unwrap();
        let end = info.rfind("</config>\n").unwrap();
        result.push_str(&info[start..end]);
    }
    result.push_str("</config>\n");
    result
}

pub(super) fn slice_info_header() -> String {
    format!(
        "{DECL}<config>\n  <header>\n    <header_item key=\"X-BBL-Client-Type\" value=\"slicer\"/>\n    <header_item key=\"X-BBL-Client-Version\" value=\"{BAMBU_VERSION}\"/>\n    <header_item key=\"OrcaSlicer-Version\" value=\"{ORCA_VERSION}\"/>\n  </header>\n</config>\n"
    )
}

fn numbers(values: impl Iterator<Item = f64>, digits: usize) -> String {
    values
        .map(|value| stream_number(value, digits))
        .collect::<Vec<_>>()
        .join(" ")
}

fn stream_number(value: f64, digits: usize) -> String {
    if value.is_finite() {
        return crate::options::format_number_precision(value, digits);
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let word = if value.is_nan() { "nan" } else { "inf" };
    format!("{sign}{word}")
}

fn f32_number(value: f32) -> String {
    crate::options::format_number_precision(f64::from(value), 9)
}

fn source_offsets(part: &super::geometry::Part) -> [String; 3] {
    let digits = if part.precise_source_offsets || part.mesh.use_f32_vertices {
        17
    } else {
        6
    };
    part.mesh
        .source_offset
        .map(|value| stream_number(value, digits))
}
