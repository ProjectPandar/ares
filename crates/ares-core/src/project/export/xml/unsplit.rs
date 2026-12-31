use std::fmt::Write;

use super::super::ObjectEntry;
use super::{DECL, mesh_model::write_mesh_object, metadata, transform_3mf};

const MODEL_OPEN_GENERIC: &str = concat!(
    "<model unit=\"millimeter\" xml:lang=\"en-US\" ",
    "xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" ",
    "xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\">\n"
);

/// `_add_model_file_to_archive` with `m_split_model=false` and
/// `m_production_ext=false` (`bbs_3mf.cpp:7219-7319,7339-7481`): mesh
/// objects and component wrappers live in one root model without `p:` paths
/// or production UUIDs.
pub(super) fn main_model(
    objects: &[ObjectEntry<'_>],
    loaded_metadata: &std::collections::BTreeMap<String, String>,
    cover_targets: &[Option<String>; 2],
    metadata_items: &[(String, String)],
    minimal_published: bool,
) -> String {
    let mut out = format!("{DECL}{MODEL_OPEN_GENERIC}");
    metadata::write(
        &mut out,
        loaded_metadata,
        metadata_items,
        cover_targets,
        minimal_published,
    );
    out.push_str(" <resources>\n");
    for object in objects {
        for (id, _, part) in object.meshes() {
            write_mesh_object(&mut out, id, None, part);
        }
    }
    for object in objects {
        let id = object.id;
        writeln!(
            out,
            "  <object id=\"{id}\" type=\"model\">\n   <components>"
        )
        .unwrap();
        for (component_id, _, _, part) in object.parts() {
            let transform = transform_3mf(part.transform, 9);
            writeln!(
                out,
                "    <component objectid=\"{component_id}\" transform=\"{transform}\"/>"
            )
            .unwrap();
        }
        out.push_str("   </components>\n  </object>\n");
    }
    out.push_str(" </resources>\n");
    if objects.is_empty() {
        out.push_str(" <build/>\n</model>\n");
        return out;
    }
    out.push_str(" <build>\n");
    for object in objects {
        let id = object.id;
        for instance in &object.object.instances {
            let transform = transform_3mf(instance.transform, 9);
            let printable = u8::from(instance.printable);
            writeln!(
                out,
                "  <item objectid=\"{id}\" transform=\"{transform}\" printable=\"{printable}\"/>"
            )
            .unwrap();
        }
    }
    out.push_str(" </build>\n</model>\n");
    out
}
