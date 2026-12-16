use std::collections::BTreeSet;

use serde::Deserialize;

use super::super::{
    PackagePath, ProjectArchive, cut_information,
    relationships::{
        COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE, COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE,
        Relationships,
    },
    xml::{XmlRole, deserialize_xml},
};
use super::deferred;
use crate::{Project, SliceError};

mod preview;
mod unsliced;
pub(super) use unsliced::{drop_unreachable_splits, unsliced_admitted};

pub(super) const AUXILIARY_COVER: &str = "Auxiliaries/.thumbnails/thumbnail_3mf.png";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PreviewPolicy {
    All,
    SecondaryOnly,
    None,
}

impl PreviewPolicy {
    pub(super) fn unsliced(orient: bool, arrange: bool) -> Self {
        if arrange {
            Self::None
        } else if orient {
            Self::SecondaryOnly
        } else {
            Self::All
        }
    }

    pub(super) fn keeps_primary(self) -> bool {
        self == Self::All
    }

    pub(super) fn writes_field(self, index: usize) -> bool {
        match self {
            Self::All => true,
            Self::SecondaryOnly => index > 0,
            Self::None => false,
        }
    }
}

pub(super) const PREVIEW_KEYS: [&str; 4] = [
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

// Native rewrites these saved sliced members while exporting the selected plate.
pub(super) fn is_saved_sliced_member(path: &str, plate: u32) -> bool {
    matches!(path, "Metadata/_rels/model_settings.config.rels")
        || [
            plate_json_name(plate),
            plate_gcode_name(plate),
            plate_gcode_checksum_name(plate),
        ]
        .iter()
        .any(|name| name == path)
}

#[derive(Default)]
pub(super) struct SavedArchiveExtras {
    pub previews: Option<PlatePreviews>,
    pub auxiliary: Vec<(String, Vec<u8>)>,
    pub custom_gcodes: bool,
}

pub(super) struct PlatePreviews {
    pub plate: u32,
    pub mode: PreviewPolicy,
    primary: Vec<u8>,
    secondary: [Vec<u8>; 3],
}

impl PlatePreviews {
    pub(super) fn retain(mut self, policy: PreviewPolicy) -> Option<Self> {
        if policy == PreviewPolicy::None {
            return None;
        }
        self.mode = policy;
        Some(self)
    }

    pub(super) fn write(
        self,
        entries: &mut Vec<(String, Vec<u8>)>,
        regenerate: bool,
    ) -> Result<(), SliceError> {
        let [primary, no_light, top, pick] = preview_paths(self.plate);
        if self.mode == PreviewPolicy::All {
            if regenerate {
                let (image, small) = preview::regenerate(&self.primary)?;
                entries.push((primary, image));
                entries.push((small_preview(self.plate), small));
            } else {
                entries.push((primary, self.primary));
            }
        }
        if self.mode != PreviewPolicy::None {
            entries.extend([no_light, top, pick].into_iter().zip(self.secondary));
        }
        Ok(())
    }
}

pub(super) fn cover_targets(
    archive: &mut ProjectArchive<'_>,
) -> Result<[Option<String>; 2], SliceError> {
    // bbs_3mf.cpp:5163–5166,1969–1970: copy cover relationship targets into model metadata.
    let root = archive.read(&PackagePath::entry(b"_rels/.rels")?)?;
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
    let partial_previews = || deferred("incomplete saved plate previews");
    // A plate may point to files numbered for a different plate (bbs_3mf.cpp:2452–2458).
    let mut referenced = [None; 4];
    let mut owner = None;
    let records = &project.documents().model_settings.plates;
    for plate in project.plates() {
        let Some(record) = super::package::plate_record(records, plate.id()) else {
            continue;
        };
        for field in &record.metadata {
            if let Some(index) = PREVIEW_KEYS.iter().position(|key| *key == field.key)
                && (referenced[index].replace(field.value.as_str()).is_some()
                    || owner.replace(plate.id()).is_some_and(|id| id != plate.id()))
            {
                return Err(partial_previews());
            }
        }
    }
    let has_previews = referenced.iter().flatten().any(|path| !path.is_empty());
    let small = if has_previews {
        let source = referenced[0]
            .and_then(preview_index)
            .ok_or_else(partial_previews)?;
        if !referenced
            .into_iter()
            .zip(preview_paths(source))
            .all(|(input, expected)| input == Some(expected.as_str()))
        {
            return Err(partial_previews());
        }
        Some(small_preview(source))
    } else {
        None
    };

    additional.sort_unstable_by_key(|path| archive.entry_index(path));
    let mut images = [const { None }; 4];
    let mut auxiliary = Vec::new();
    let mut group_order = [None; 3];
    let mut custom_gcodes = false;
    for path in additional {
        let name = archive.entry_name(&path)?;
        if let Some(index) = referenced
            .iter()
            .position(|entry| *entry == Some(name.as_str()))
        {
            images[index] = Some(read_nonempty(archive, &path)?);
        } else if small.as_deref() == Some(name.as_str()) {
            // Extracted but never read back (bbs_3mf.cpp:2124–2127,2452–2462);
            // regenerated from the primary on export (:6534–6543,6976–7012).
        } else if name == "Metadata/custom_gcode_per_layer.xml" {
            custom_gcodes = true;
        } else if name == "Metadata/layer_config_ranges.xml" {
            // Already loaded into the objects (`layer_config_ranges::load`);
            // regenerated from them on export.
        } else if name == cut_information::PATH {
            validate_inert_cut(&archive.read(&path)?, project.objects().len())?;
        } else if let Some(group) = auxiliary_group(&name) {
            // bbs_3mf.cpp:9136–9189 walks directories breadth first. These picture
            // paths have equal depth; first appearance orders sibling directories.
            let first = *group_order[group].get_or_insert_with(|| archive.entry_index(&path));
            auxiliary.push((first, (name, read_nonempty(archive, &path)?)));
        } else {
            return Err(unsupported());
        }
    }
    auxiliary.sort_by_key(|(group, _)| *group);
    let previews = if has_previews {
        let [Some(primary), Some(no_light), Some(top), Some(pick)] = images else {
            return Err(partial_previews());
        };
        Some(PlatePreviews {
            plate: owner.ok_or_else(partial_previews)?,
            mode: PreviewPolicy::All,
            primary,
            secondary: [no_light, top, pick],
        })
    } else {
        None
    };
    Ok(SavedArchiveExtras {
        previews,
        auxiliary: auxiliary.into_iter().map(|(_, member)| member).collect(),
        custom_gcodes,
    })
}

fn read_nonempty(
    archive: &mut ProjectArchive<'_>,
    path: &PackagePath,
) -> Result<Vec<u8>, SliceError> {
    let bytes = archive.read(path)?;
    if bytes.is_empty() {
        return Err(deferred("empty saved image"));
    }
    Ok(bytes)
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
        "Model Pictures" | "Profile Pictures"
            if !file.contains('/')
                && file
                    .strip_suffix(".webp")
                    .is_some_and(|stem| !stem.is_empty()) =>
        {
            Some(if group == "Model Pictures" { 1 } else { 2 })
        }
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutInformation {
    #[serde(rename = "object", default)]
    objects: Vec<CutObject>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutObject {
    #[serde(rename = "@id")]
    ordinal: usize,
    cut_id: CutId,
    #[serde(rename = "connectors")]
    _connectors: Option<NoConnectors>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutId {
    #[serde(rename = "@id")]
    id: u64,
    #[serde(rename = "@check_sum")]
    _checksum: u64,
    #[serde(rename = "@connectors_cnt")]
    connector_count: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoConnectors {}

fn validate_inert_cut(bytes: &[u8], objects: usize) -> Result<(), SliceError> {
    let cut: CutInformation = deserialize_xml(bytes, XmlRole::CutInformation)?;
    let mut ordinals = BTreeSet::new();
    if cut.objects.into_iter().any(|object| {
        !(1..=objects).contains(&object.ordinal)
            || !ordinals.insert(object.ordinal)
            || object.cut_id.id != 0
            || object.cut_id.connector_count != 0
    }) {
        return Err(deferred("active or unrecognized cut information"));
    }
    Ok(())
}
