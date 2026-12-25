use std::{collections::BTreeMap, fmt::Write};

use super::DECL;
use crate::project::{
    export::{
        MODEL,
        saved_assets::{AUXILIARY_COVER, preview_paths, small_preview},
    },
    relationships::MODEL_RELATIONSHIP_TYPE,
};

/// bbs_3mf.cpp:7072-7118: the branch for all plates prefers the auxiliary covers, the branch for
/// one plate always names the images of that plate. The loaded file names the middle and small
/// covers (:6337-6341), and only a stored file other than the 3MF cover counts (:9179-9185).
pub(in crate::project::export) fn root_relationships<'a>(
    cover: Option<(u32, bool)>,
    loaded_metadata: &BTreeMap<String, String>,
    auxiliary: impl Iterator<Item = &'a str> + Clone,
    one_plate: bool,
) -> String {
    let primary = cover.map(|(plate, _)| {
        let [primary, ..] = preview_paths(plate);
        primary
    });
    let small = cover.and_then(|(plate, has_small)| has_small.then(|| small_preview(plate)));
    let auxiliary = |path: &str| auxiliary.clone().find(|name| !one_plate && *name == path);
    let named = |key, default| {
        let target = loaded_metadata.get(key).map_or(default, String::as_str);
        auxiliary(target.strip_prefix('/').unwrap_or(target))
            .filter(|name| *name != AUXILIARY_COVER)
    };
    let covers = [
        (
            2,
            auxiliary(AUXILIARY_COVER).or(primary.as_deref()),
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail",
        ),
        (
            4,
            named(
                "Thumbnail_Middle",
                "Auxiliaries/.thumbnails/thumbnail_middle.png",
            )
            .or(primary.as_deref()),
            "http://schemas.bambulab.com/package/2021/cover-thumbnail-middle",
        ),
        (
            5,
            named(
                "Thumbnail_Small",
                "Auxiliaries/.thumbnails/thumbnail_small.png",
            )
            .or(small.as_deref()),
            "http://schemas.bambulab.com/package/2021/cover-thumbnail-small",
        ),
    ];
    let out = relationship(
        std::iter::once((1, MODEL, MODEL_RELATIONSHIP_TYPE)).chain(
            covers
                .into_iter()
                .filter_map(|(id, path, kind)| Some((id, path?, kind))),
        ),
    );
    if one_plate {
        return out;
    }
    // bbs_3mf.cpp:7095 streams this line without its leading space.
    out.replace(
        "\n <Relationship Target=\"/Metadata/plate_1_small.png\"",
        "\n<Relationship Target=\"/Metadata/plate_1_small.png\"",
    )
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
