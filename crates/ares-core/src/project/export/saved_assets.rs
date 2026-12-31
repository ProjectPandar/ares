use std::collections::BTreeMap;

use super::super::{
    ArchiveLimits, PackagePath, ProjectArchive, cut_information,
    relationships::{
        COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE, COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE,
        Relationships,
    },
    xml::{XmlRole, deserialize_xml},
};
use super::deferred;
use crate::{Project, SliceError};

mod images;
mod preview;
mod unsliced;
pub(super) use images::{ImageChanges, PlateImages, PlatePreviews, PreviewSlot};
pub(super) use unsliced::{drop_unreachable_splits, unsliced_admitted};

pub(super) const AUXILIARY_COVER: &str = "Auxiliaries/.thumbnails/thumbnail_3mf.png";

const PREVIEW_KEYS: [&str; 4] = [
    "thumbnail_file",
    "thumbnail_no_light_file",
    "top_file",
    "pick_file",
];

pub(super) fn preview_paths(plate: u32) -> [String; 4] {
    [
        format!("Metadata/plate_{plate}.png"),
        format!("Metadata/plate_no_light_{plate}.png"),
        format!("Metadata/top_{plate}.png"),
        format!("Metadata/pick_{plate}.png"),
    ]
}

pub(super) fn small_preview(plate: u32) -> String {
    format!("Metadata/plate_{plate}_small.png")
}

fn preview_index(name: &str) -> Option<u32> {
    let (prefix, number) = name.strip_suffix(".png")?.rsplit_once('_')?;
    match prefix {
        "Metadata/plate" | "Metadata/plate_no_light" | "Metadata/top" | "Metadata/pick" => {
            number.parse().ok()
        }
        _ => None,
    }
}

// bbs_3mf.cpp:6658–6667,6789–6822,8536–8540,9030–9032 derive these names from plate_index.
pub(super) fn plate_json_name(plate: u32) -> String {
    format!("Metadata/plate_{plate}.json")
}

pub(super) fn plate_gcode_name(plate: u32) -> String {
    format!("Metadata/plate_{plate}.gcode")
}

pub(super) fn plate_gcode_checksum_name(plate: u32) -> String {
    format!("Metadata/plate_{plate}.gcode.md5")
}

pub(super) fn plate_statistics_name(plate: u32) -> String {
    format!("Metadata/plate_{plate}.statistics.json")
}

// Native rewrites these saved sliced members while exporting the selected plate.
pub(super) fn is_saved_sliced_member(path: &str, plate: u32) -> bool {
    matches!(path, "Metadata/_rels/model_settings.config.rels")
        || [
            plate_json_name(plate),
            plate_gcode_name(plate),
            plate_gcode_checksum_name(plate),
            plate_statistics_name(plate),
        ]
        .iter()
        .any(|name| name == path)
}

#[derive(Default)]
pub(super) struct SavedArchiveExtras {
    pub previews: Vec<PlatePreviews>,
    pub auxiliary: Vec<(String, Vec<u8>)>,
}

pub(super) fn cover_targets(
    archive: &mut ProjectArchive<'_>,
) -> Result<[Option<String>; 2], SliceError> {
    // bbs_3mf.cpp:5163–5166,1969–1970: copy cover relationship targets into model metadata.
    let root = archive.read_relationship(&PackagePath::entry(b"_rels/.rels"))?;
    let rels: Relationships = deserialize_xml(&root, XmlRole::Relationships)?;
    Ok([
        COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE,
        COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE,
    ]
    .map(|kind| {
        rels.relationships.iter().rev().find_map(|rel| {
            (rel.relationship_type == kind && !rel.target.is_empty()).then(|| rel.target.clone())
        })
    }))
}

pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    project: &Project,
    mut additional: Vec<PackagePath>,
) -> Result<SavedArchiveExtras, SliceError> {
    let unsupported = || deferred("additional saved archive members");
    // The plates with images. Each of the four preview keys is read independently and may
    // point to any archive path or be absent (`bbs_3mf.cpp:2452-2462,4714-4729`).
    let mut owners = Vec::new();
    let records = &project.documents().model_settings.plates;
    for record in records {
        let Some(plate) = super::package::plate_id(record) else {
            continue;
        };
        let mut paths = [None; 4];
        for field in &record.metadata {
            if let Some(index) = PREVIEW_KEYS.iter().position(|key| *key == field.key) {
                paths[index] = (!field.value.is_empty()).then_some(field.value.as_str());
            }
        }
        if paths.iter().all(Option::is_none) {
            continue;
        }
        owners.push((plate, paths));
    }
    additional.sort_unstable_by_key(|path| archive.entry_index(path));
    let mut images = BTreeMap::new();
    let mut auxiliary = Vec::new();
    let mut group_order = [None; 3];
    for path in additional {
        let index = archive.entry_index(&path);
        // Native normalizes backslashes before archive member dispatch
        // (`bbs_3mf.cpp:1681-1683,2002-2004`); a raw backslash name is not a preview member.
        if archive.raw_entry_name(index).contains('\\') {
            continue;
        }
        let name = path.as_str();
        if owners
            .iter()
            .any(|(_, paths)| paths.iter().flatten().any(|expected| *expected == name))
        {
            if let Some(bytes) = asset_bytes(archive, &path) {
                images.insert(name.to_owned(), bytes);
            }
        } else if preview_index(&name.replace("_small.png", ".png")).is_some() {
            // Extracted but never read back (bbs_3mf.cpp:2124–2127,2452–2462): images without a
            // plate record, and small images, which the export makes from the primary
            // (:6534–6543,6976–7012).
        } else if name.eq_ignore_ascii_case("Metadata/custom_gcode_per_layer.xml") {
            // Regenerated from loaded/modified plate custom G-codes on export
            // (`bbs_3mf.cpp:9079-9132`).
        } else if is_regenerated_metadata(name) {
            // Already loaded case-insensitively (`bbs_3mf.cpp:2015-2027`);
            // regenerated canonically on export (`:6687-6718`).
        } else if crate::project::load::is_member(name) {
            // Parsed into `ProjectDocuments::project_presets` and rewritten
            // through `save_to_json` (`bbs_3mf.cpp:2824-2918,8208-8245`);
            // invalid, empty and nameless members are skipped like Native.
        } else if name.eq_ignore_ascii_case(cut_information::PATH) {
            // Regenerated from loaded cut identity/connectors on export
            // (`bbs_3mf.cpp:7883-7944`).
        } else if let Some(group) = auxiliary_group(name) {
            // bbs_3mf.cpp:9136–9189 walks directories breadth first. These picture
            // paths have equal depth; first appearance orders sibling directories.
            // Temporary extraction uses the raw name and needs the literal prefix
            // (`:2936-2940`); a renamed spelling is parsed but produces no file.
            if archive.raw_entry_name(index).contains("Auxiliaries/")
                && let Some(bytes) = asset_bytes(archive, &path)
            {
                let first = *group_order[group].get_or_insert(index);
                auxiliary.push((first, (name.to_owned(), bytes)));
            }
        } else if is_unported_extracted_member(name) {
            return Err(unsupported());
        } else {
            // Unknown / unsupported archive members are skipped on load
            // (`bbs_3mf.cpp:2132-2134`) and never written on export.
        }
    }
    auxiliary.sort_by_key(|(group, _)| *group);
    let previews = owners
        .into_iter()
        // Arranging can leave fewer plates than the file has.
        .filter(|(id, _)| project.plates().iter().any(|plate| plate.id() == *id))
        .map(|(plate, paths)| PlatePreviews {
            plate,
            files: paths.map(|path| PreviewSlot {
                recorded: path.is_some(),
                bytes: path.and_then(|path| images.get(path).cloned()),
            }),
        })
        .collect();
    Ok(SavedArchiveExtras {
        previews,
        auxiliary: auxiliary.into_iter().map(|(_, member)| member).collect(),
    })
}

fn asset_bytes(archive: &mut ProjectArchive<'_>, path: &PackagePath) -> Option<Vec<u8>> {
    let bytes = archive.read_asset(path).ok()?;
    (!bytes.is_empty()).then_some(bytes)
}

fn auxiliary_group(name: &str) -> Option<usize> {
    let (group, file) = name.strip_prefix("Auxiliaries/")?.split_once('/')?;
    match group {
        ".thumbnails"
            if matches!(
                file,
                "thumbnail_3mf.png" | "thumbnail_middle.png" | "thumbnail_small.png"
            ) =>
        {
            Some(0)
        }
        "Model Pictures" | "Profile Pictures" if !file.is_empty() && !file.contains('/') => {
            Some(if group == "Model Pictures" { 1 } else { 2 })
        }
        _ => None,
    }
}

pub(super) fn is_regenerated_metadata(name: &str) -> bool {
    name.eq_ignore_ascii_case("Metadata/layer_heights_profile.txt")
        || name.eq_ignore_ascii_case("Metadata/layer_config_ranges.xml")
        || name.eq_ignore_ascii_case("Metadata/brim_ear_points.txt")
}

fn is_unported_extracted_member(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("auxiliaries")
        || lower.ends_with(".model")
        || matches!(
            lower.as_str(),
            "metadata/orca_cad.bin" | "metadata/snaporca_cad.bin"
        )
        || lower.starts_with("metadata/texture_displacement/")
        || (lower.starts_with("metadata/")
            && (lower.ends_with(".gcode")
                || lower.ends_with(".gcode.md5")
                || lower.ends_with(".json")))
}

pub(crate) fn is_auxiliary_member(name: &str) -> bool {
    name.starts_with("Auxiliaries/")
}

pub(crate) fn archive_auxiliaries(input: &[u8]) -> Result<Vec<(String, Vec<u8>)>, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    let mut paths: Vec<_> = archive.paths().cloned().collect();
    paths.sort_unstable_by_key(|path| archive.entry_index(path));
    let mut auxiliary = Vec::new();
    for path in paths {
        let index = archive.entry_index(&path);
        let name = archive.raw_entry_name(index);
        if !is_auxiliary_member(&name) {
            continue;
        }
        if let Some(bytes) = asset_bytes(&mut archive, &path) {
            auxiliary.push((name, bytes));
        }
    }
    Ok(auxiliary)
}
