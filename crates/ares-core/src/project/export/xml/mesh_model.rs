use std::fmt::Write;

use crate::project::numeric::{atof, atoi};

use super::super::ObjectEntry;
use super::{DECL, MODEL_OPEN, f32_number};

pub(in crate::project::export) fn mesh_model(
    object: &ObjectEntry<'_>,
    metadata: &[(String, String)],
) -> String {
    // bbs_3mf.cpp:7234-7306 (sub-model files): the version marker plus the
    // MakerLab and metadata pairs merge into the same sorted map; standard
    // tags are seeded only for the main model file.
    let mut entries: Vec<(String, String, bool)> =
        vec![("BambuStudio:3mfVersion".to_owned(), "1".to_owned(), false)];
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
        let value = if *from_metadata {
            quick_xml::escape::escape(value).into_owned()
        } else {
            value.clone()
        };
        writeln!(out, " <metadata name=\"{key}\">{value}</metadata>").unwrap();
    }
    out.push_str(" <resources>\n");
    for (id, prefix, part) in object.meshes() {
        let uuid = format!("{prefix:08x}-81cb-4c03-9d28-80fed5dfa1dc");
        write_mesh_object(&mut out, id, Some(&uuid), part);
    }
    out.push_str(" </resources>\n <build/>\n</model>\n");
    out
}

/// One `<object>` mesh resource; `production_uuid` is omitted on the
/// non-production Generic 3MF model.
pub(super) fn write_mesh_object(
    out: &mut String,
    id: u32,
    production_uuid: Option<&str>,
    part: &super::super::geometry::Part,
) {
    write!(out, "  <object id=\"{id}\"").unwrap();
    if let Some(uuid) = production_uuid {
        write!(out, " p:UUID=\"{uuid}\"").unwrap();
    }
    out.push_str(" type=\"model\">\n   <mesh>\n    <vertices>\n");
    for [x, y, z] in &part.mesh.vertices {
        writeln!(
            out,
            "     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",
            f32_number(*x),
            f32_number(*y),
            f32_number(*z)
        )
        .unwrap();
    }
    out.push_str("    </vertices>\n    <triangles>\n");
    // bbs_3mf.cpp:7757-7806: each triangle carries its support, seam,
    // colour and fuzzy skin painting codes, in upstream order
    // (bbs_3mf.cpp:7772-7806).
    for (index, [a, b, c]) in part.mesh.triangles.iter().enumerate() {
        write!(out, "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"").unwrap();
        if let Some(codes) = part.mesh.paint_supports.triangle_as_string(index) {
            write!(out, " paint_supports=\"{codes}\"").unwrap();
        }
        if let Some(codes) = part.mesh.paint_seam.triangle_as_string(index) {
            write!(out, " paint_seam=\"{codes}\"").unwrap();
        }
        if let Some(codes) = part.mesh.paint_color.triangle_as_string(index) {
            write!(out, " paint_color=\"{codes}\"").unwrap();
        }
        if let Some(codes) = part.mesh.paint_fuzzy_skin.triangle_as_string(index) {
            write!(out, " paint_fuzzy_skin=\"{codes}\"").unwrap();
        }
        for (slot, facets) in part.mesh.paint_texture.iter().enumerate() {
            if let Some(codes) = facets.triangle_as_string(index) {
                write!(out, " paint_texture_{slot}=\"{codes}\"").unwrap();
            }
        }
        if let Some(property) = part
            .mesh
            .face_properties
            .get(index)
            .and_then(|raw| face_property(raw))
        {
            write!(out, " face_property=\"{property}\"").unwrap();
        }
        out.push_str("/>\n");
    }
    out.push_str("    </triangles>\n   </mesh>\n  </object>\n");
}

/// `FaceProperty::from_string`/`to_string` (`deps_src/admesh/stl.h:171-217`,
/// `bbs_3mf.cpp:7827-7833`): only types 1..=3 are written; `0` (eNormal) and
/// invalid or out-of-range types are left out; a non-zero area follows the
/// type as `%f` with six decimals.
fn face_property(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let kind = atoi(raw);
    if kind <= 0 || kind >= 4 {
        return None;
    }
    let area = raw
        .find(' ')
        .map(|space| atof(&raw[space + 1..]))
        .unwrap_or(0.0);
    if area != 0.0 {
        Some(format!("{kind} {area:.6}"))
    } else {
        Some(kind.to_string())
    }
}
