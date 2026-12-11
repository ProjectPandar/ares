use std::fmt::Write;

use super::super::ObjectEntry;
use super::{DECL, MODEL_OPEN, VERSION_METADATA, f32_number};

pub(in crate::project::export) fn mesh_model(object: &ObjectEntry<'_>) -> String {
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
        // bbs_3mf.cpp:7748-7797: each triangle carries its seam, colour
        // and fuzzy skin painting codes, in upstream order
        // (bbs_3mf.cpp:7772-7797).
        for (index, [a, b, c]) in part.mesh.triangles.iter().enumerate() {
            write!(out, "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"").unwrap();
            if let Some(codes) = part.mesh.paint_seam.triangle_as_string(index) {
                write!(out, " paint_seam=\"{codes}\"").unwrap();
            }
            if let Some(codes) = part.mesh.paint_color.triangle_as_string(index) {
                write!(out, " paint_color=\"{codes}\"").unwrap();
            }
            if let Some(codes) = part.mesh.paint_fuzzy_skin.triangle_as_string(index) {
                write!(out, " paint_fuzzy_skin=\"{codes}\"").unwrap();
            }
            out.push_str("/>\n");
        }
        out.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    out.push_str(" </resources>\n <build/>\n</model>\n");
    out
}
