use std::fmt::Write;

use super::{BAMBU_VERSION, ObjectEntry, SavedPlates, SlicedMembers, scene::SceneLayout};
use crate::ORCA_SLICER_COMPATIBILITY_VERSION as ORCA_VERSION;
use crate::Transform3d;

mod mesh_model;
mod metadata;
mod parametric;
mod plate;
mod plates;
mod relationships;
mod slice_info;
mod unsplit;

pub(super) use mesh_model::mesh_model;
pub(super) use plate::plate_json;
pub(super) use plates::write_metadata;
pub(super) use relationships::{gcode_relationship, relationships, root_relationships};
pub(super) use slice_info::{slice_info, slice_info_snapshot};

const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
const MODEL_OPEN: &str = concat!(
    "<model unit=\"millimeter\" xml:lang=\"en-US\" ",
    "xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" ",
    "xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" ",
    "xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" requiredextensions=\"p\">\n"
);
pub(super) fn transform_3mf(transform: Transform3d, digits: usize) -> String {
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
    loaded_metadata: &std::collections::BTreeMap<String, String>,
    cover_targets: &[Option<String>; 2],
    metadata: &[(String, String)],
    flags: (bool, bool),
) -> String {
    let (split_model, minimal_published) = flags;
    if !split_model {
        return unsplit::main_model(
            objects,
            loaded_metadata,
            cover_targets,
            metadata,
            minimal_published,
        );
    }
    let mut out = format!("{DECL}{MODEL_OPEN}");
    metadata::write(
        &mut out,
        loaded_metadata,
        metadata,
        cover_targets,
        minimal_published,
    );
    out.push_str(" <resources>\n");
    for object in objects {
        let ObjectEntry { id, backup_id, .. } = object;
        let suffix = object.uuid_suffix();
        writeln!(out, "  <object id=\"{id}\" p:UUID=\"{backup_id:08x}{suffix}\" type=\"model\">\n   <components>").unwrap();
        for (id, path, prefix, part) in object.parts() {
            let path = quick_xml::escape::escape(path);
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

pub(super) fn metadata(out: &mut String, indent: &str, key: &str, value: &str) {
    let key = quick_xml::escape::escape(key);
    let value = quick_xml::escape::escape(value);
    writeln!(out, "{indent}<metadata key=\"{key}\" value=\"{value}\"/>").unwrap();
}

pub(super) fn model_settings(
    objects: &[ObjectEntry<'_>],
    sliced: Option<&[SlicedMembers]>,
    saved: SavedPlates<'_>,
    scene: Option<&SceneLayout<'_>>,
    skip_model: bool,
) -> String {
    let mut out = format!("{DECL}<config>\n");
    // bbs_3mf.cpp:8305,8575,8617: SkipModel writes no objects, plate instances or assemble block.
    let mut ordered: Vec<&ObjectEntry<'_>> = if skip_model {
        Vec::new()
    } else {
        objects.iter().collect()
    };
    ordered.sort_by_key(|entry| {
        if entry.object.creation_order == 0 {
            u32::MAX
        } else {
            entry.object.creation_order
        }
    });
    for object in &ordered {
        let id = object.id;
        let auto_drop = u8::from(object.object.auto_drop);
        writeln!(out, "  <object id=\"{id}\" auto_drop=\"{auto_drop}\">").unwrap();
        // bbs_3mf.cpp:8318-8319: the name entry is written only when non-empty.
        if !object.object.name.is_empty() {
            metadata(&mut out, "    ", "name", &object.object.name);
        }
        write_metadata(&mut out, "    ", &object.object.metadata);
        for (id, _, _, part) in object.parts() {
            let name = quick_xml::escape::escape(&part.mesh.name);
            let filename = quick_xml::escape::escape(&part.source_file);
            // `_add_model_config_file_to_archive` uses double::max_digits10 (bbs_3mf.cpp:8301).
            let values = part.matrix.as_matrix().iter().flatten().copied();
            let matrix = numbers(values, 17);
            let [x, y, z] = source_offsets(part);

            let (source_object, source_volume) = (part.source_object, part.source_volume);
            let subtype = part.subtype();
            writeln!(out, "    <part id=\"{id}\" subtype=\"{subtype}\">").unwrap();
            // bbs_3mf.cpp:8345-8347: the seam type precedes `name`.
            if let Some(seam) = part.precise_seam {
                writeln!(
                    out,
                    "      <metadata key=\"precise_seam_type\" value=\"{}\"/>",
                    seam.wire()
                )
                .unwrap();
            }
            // bbs_3mf.cpp:8351-8352: the part name entry likewise.
            if !name.is_empty() {
                writeln!(out, "      <metadata key=\"name\" value=\"{name}\"/>").unwrap();
            }
            writeln!(out, "      <metadata key=\"matrix\" value=\"{matrix}\"/>").unwrap();
            if !filename.is_empty() {
                writeln!(out, "      <metadata key=\"source_file\" value=\"{filename}\"/>\n      <metadata key=\"source_object_id\" value=\"{source_object}\"/>\n      <metadata key=\"source_volume_id\" value=\"{source_volume}\"/>\n      <metadata key=\"source_offset_x\" value=\"{x}\"/>\n      <metadata key=\"source_offset_y\" value=\"{y}\"/>\n      <metadata key=\"source_offset_z\" value=\"{z}\"/>").unwrap();
            }
            write_metadata(&mut out, "      ", &part.metadata);
            parametric::write(&mut out, part);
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
    let images = saved.1;
    if let Some(scene) = scene {
        scene.write_plates(&mut out, objects, images);
    } else {
        plates::write_package_plates(&mut out, objects, sliced, saved, skip_model);
    }
    if !skip_model {
        write_assemble(&mut out, &ordered);
    }
    out.push_str("</config>\n");
    out
}

fn write_assemble(out: &mut String, objects: &[&ObjectEntry<'_>]) {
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
    let mut plates = serde_json::Map::new();
    for id in 1..=count {
        let plate = members.iter().find(|member| member.plate as usize == id);
        let mut optimal_assignment = Vec::new();
        let mut nozzle_sequence = Vec::new();
        let mut sequence = Vec::new();
        if let Some(member) = plate {
            // GCode.cpp:5015–5036. The assignment includes unused slots.
            optimal_assignment.extend(
                member
                    .filament_map
                    .iter()
                    .map(|&head| (head.max(1) - 1) as u32),
            );
            for &filament in &member.filament_sequence {
                nozzle_sequence.push(
                    optimal_assignment
                        .get(filament as usize)
                        .copied()
                        .unwrap_or(0),
                );
                sequence.push(filament + 1);
            }
        }
        // bbs_3mf.cpp:8679-8683 uses "filament_sequence" on dynamic-map plates
        // and "sequence" on static plates; nlohmann::json sorts keys alphabetically.
        let mut entry = serde_json::Map::new();
        let dynamic = plate.is_some_and(|member| member.enable_filament_dynamic_map);
        if dynamic {
            entry.insert("filament_sequence".to_owned(), serde_json::json!(sequence));
        }
        entry.insert(
            "nozzle_sequence".to_owned(),
            serde_json::json!(nozzle_sequence),
        );
        entry.insert(
            "optimal_assignment".to_owned(),
            serde_json::json!(optimal_assignment),
        );
        if !dynamic {
            entry.insert("sequence".to_owned(), serde_json::json!(sequence));
        }
        plates.insert(format!("plate_{id}"), serde_json::Value::Object(entry));
    }
    serde_json::to_vec(&plates).unwrap()
}

pub(super) fn slice_info_many(members: &[SlicedMembers]) -> String {
    if members.is_empty() {
        return slice_info_header();
    }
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
    // bbs_3mf.cpp:7147-7151 streams float coordinates at max_digits10 (9).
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

pub(super) fn svg_members(objects: &[ObjectEntry<'_>]) -> Vec<(String, Vec<u8>)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut members = Vec::new();
    for object in objects {
        for (_, _, _, part) in object.parts() {
            let Some(svg) = part
                .emboss_shape
                .as_ref()
                .and_then(|shape| shape.svg_file.as_ref())
            else {
                continue;
            };
            if svg.path_in_3mf.is_empty() {
                continue;
            }
            let Some(data) = &svg.file_data else {
                continue;
            };
            if seen.insert(svg.path_in_3mf.clone()) {
                members.push((svg.path_in_3mf.clone(), data.clone()));
            }
        }
    }
    members
}
