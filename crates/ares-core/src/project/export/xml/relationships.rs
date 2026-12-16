use std::fmt::Write;

use super::DECL;
use crate::project::{
    export::{
        MODEL,
        saved_assets::{AUXILIARY_COVER, preview_paths, small_preview},
    },
    relationships::MODEL_RELATIONSHIP_TYPE,
};

pub(in crate::project::export) fn root_relationships(
    cover: Option<(u32, bool)>,
    auxiliary_cover: bool,
    sliced_output: bool,
) -> String {
    let model = std::iter::once((1, MODEL, MODEL_RELATIONSHIP_TYPE));
    let Some((plate, has_small)) = cover else {
        if !auxiliary_cover || sliced_output {
            return relationship(model);
        }
        return relationship(model.chain(std::iter::once((
            2,
            AUXILIARY_COVER,
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail",
        ))));
    };
    let [primary, ..] = preview_paths(plate);
    let primary = primary.as_str();
    let small = small_preview(plate);
    // bbs_3mf.cpp:7081-7118: the unsliced branch prefers the auxiliary cover,
    // while the selected-plate branch always writes this plate's cover targets.
    let thumbnail = if auxiliary_cover && !sliced_output {
        AUXILIARY_COVER
    } else {
        primary
    };
    let previews = [
        (
            2,
            thumbnail,
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail",
        ),
        (
            4,
            primary,
            "http://schemas.bambulab.com/package/2021/cover-thumbnail-middle",
        ),
        (
            5,
            small.as_str(),
            "http://schemas.bambulab.com/package/2021/cover-thumbnail-small",
        ),
    ];
    let mut out = relationship(
        model.chain(
            previews
                .into_iter()
                .filter(|(id, _, _)| *id != 5 || has_small),
        ),
    );
    // bbs_3mf.cpp:7095 streams the rel-5 line without its leading space on the
    // unsliced route (the sliced route at :7110-7115 keeps it).
    if has_small && !sliced_output {
        out = out.replace(
            "\n <Relationship Target=\"/Metadata/plate_1_small.png\"",
            "\n<Relationship Target=\"/Metadata/plate_1_small.png\"",
        );
    }
    out
}

pub(in crate::project::export) fn relationships<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> String {
    typed_relationships(paths, MODEL_RELATIONSHIP_TYPE)
}

pub(in crate::project::export) fn gcode_relationship<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> String {
    typed_relationships(paths, "http://schemas.bambulab.com/package/2021/gcode")
}

fn typed_relationships<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    media_type: &'static str,
) -> String {
    relationship(
        paths
            .into_iter()
            .enumerate()
            .map(|(index, path)| (index + 1, path, media_type)),
    )
}

fn relationship<'a>(entries: impl IntoIterator<Item = (usize, &'a str, &'static str)>) -> String {
    let mut out = format!(
        "{DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n",
    );
    for (id, path, media_type) in entries {
        let path = quick_xml::escape::escape(path);
        writeln!(
            out,
            " <Relationship Target=\"/{path}\" Id=\"rel-{id}\" Type=\"{media_type}\"/>"
        )
        .unwrap();
    }
    out.push_str("</Relationships>");
    out
}
