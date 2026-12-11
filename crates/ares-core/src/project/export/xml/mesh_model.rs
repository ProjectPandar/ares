use std::fmt::Write;

use super::super::ObjectEntry;
use super::{DECL, MODEL_OPEN, VERSION_METADATA, f32_number};

// Mesh resource writer (bbs_3mf.cpp triangle emission, incl. the
// paint_supports attribute at :7763-7770).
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
        let mut painted = part.mesh.paint_supports.iter().peekable();
        for (index, [a, b, c]) in part.mesh.triangles.iter().enumerate() {
            // bbs_3mf.cpp:7763-7770 (paint_supports per painted triangle).
            let paint = painted
                .next_if(|&&(triangle, _)| triangle == index)
                .map_or(String::new(), |(_, code)| {
                    format!(" paint_supports=\"{code}\"")
                });
            writeln!(
                out,
                "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"{paint}/>"
            )
            .unwrap();
        }
        out.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    out.push_str(" </resources>\n <build/>\n</model>\n");
    out
}
