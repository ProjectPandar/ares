//! `bbs_3mf.cpp:2317–2334,7883–7944`: object cut IDs and volume connector records.

use std::{collections::BTreeSet, fmt::Write};

use serde::Deserialize;

use super::{
    PackagePath, ProjectArchive, ProjectObject,
    official_attributes::{ptree_f32_attr, ptree_i32_attr, ptree_u64_attr},
    xml::{XmlRole, deserialize_xml},
};
use crate::SliceError;

pub(super) const PATH: &str = "Metadata/cut_information.xml";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CutConnectorKind {
    Plug,
    Dowel,
    Snap,
    Other(i32),
}

impl CutConnectorKind {
    fn from_raw(raw: i32) -> Self {
        match raw {
            0 => Self::Plug,
            1 => Self::Dowel,
            2 => Self::Snap,
            other => Self::Other(other),
        }
    }

    fn raw(self) -> i32 {
        match self {
            Self::Plug => 0,
            Self::Dowel => 1,
            Self::Snap => 2,
            Self::Other(other) => other,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub(super) struct CutIdentity {
    #[serde(rename = "@id", deserialize_with = "ptree_u64_attr")]
    pub(super) id: u64,
    #[serde(rename = "@check_sum", deserialize_with = "ptree_u64_attr")]
    checksum: u64,
    #[serde(rename = "@connectors_cnt", deserialize_with = "ptree_u64_attr")]
    connector_count: u64,
}

impl CutIdentity {
    pub(super) fn new(id: u64, connector_count: usize, pin_count: usize) -> Self {
        Self {
            id,
            checksum: 2 + pin_count as u64,
            connector_count: connector_count as u64,
        }
    }

    fn invalid() -> Self {
        Self {
            id: 0,
            checksum: 1,
            connector_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CutConnector {
    pub(super) kind: CutConnectorKind,
    pub(super) radius_tolerance: f32,
    pub(super) height_tolerance: f32,
}

#[derive(Deserialize)]
struct CutInformation {
    #[serde(rename = "object", default)]
    objects: Vec<CutObject>,
}

fn minus_one() -> i32 {
    -1
}

#[derive(Deserialize)]
struct CutObject {
    #[serde(
        rename = "@id",
        default = "minus_one",
        deserialize_with = "ptree_i32_attr"
    )]
    ordinal: i32,
    #[serde(rename = "cut_id", default)]
    cut_ids: Vec<CutIdentity>,
    #[serde(rename = "connectors", default)]
    connectors: Vec<Connectors>,
}

#[derive(Default, Deserialize)]
struct Connectors {
    #[serde(rename = "connector", default)]
    entries: Vec<Connector>,
}

#[derive(Deserialize)]
struct Connector {
    #[serde(rename = "@volume_id", deserialize_with = "ptree_i32_attr")]
    volume: i32,
    #[serde(rename = "@type", deserialize_with = "ptree_i32_attr")]
    kind: i32,
    #[serde(rename = "@r_tolerance", deserialize_with = "ptree_f32_attr")]
    radius_tolerance: f32,
    #[serde(rename = "@h_tolerance", deserialize_with = "ptree_f32_attr")]
    height_tolerance: f32,
}

impl Connector {
    fn info(self) -> CutConnector {
        CutConnector {
            kind: CutConnectorKind::from_raw(self.kind),
            radius_tolerance: self.radius_tolerance,
            height_tolerance: self.height_tolerance,
        }
    }
}

// bbs_3mf.cpp:2062-2065,2718-2773: read each case-insensitive cut_information
// member in archive order, skipping zero-byte files, failing load on malformed
// XML or missing `<objects>`, and retaining the first entry per 1-based ordinal.
pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
    objects: &mut [ProjectObject],
) -> Result<(), SliceError> {
    let mut matches = paths
        .iter()
        .filter(|path| path.as_str().eq_ignore_ascii_case(PATH))
        .collect::<Vec<_>>();
    matches.sort_by_key(|path| archive.entry_index(path));
    let mut ordinals = BTreeSet::<i32>::new();
    for path in matches {
        let bytes = archive.read(path)?;
        if bytes.is_empty() {
            continue;
        }
        let document = deserialize_xml::<CutInformation>(&bytes, XmlRole::CutInformation)?;
        restore(document, objects, &mut ordinals);
    }
    Ok(())
}

fn restore(document: CutInformation, objects: &mut [ProjectObject], ordinals: &mut BTreeSet<i32>) {
    let mut members = Vec::new();
    for object in document.objects {
        if object.ordinal <= 0 || !ordinals.insert(object.ordinal) {
            continue;
        }
        let Ok(index) = usize::try_from(object.ordinal - 1) else {
            continue;
        };
        if index >= objects.len() {
            continue;
        }
        let identity = object
            .cut_ids
            .last()
            .copied()
            .unwrap_or_else(CutIdentity::invalid);
        let bindings: Vec<_> = object
            .connectors
            .into_iter()
            .flat_map(|group| group.entries)
            .filter_map(|connector| {
                let volume = usize::try_from(connector.volume).ok()?;
                (volume < objects[index].volumes().len()).then(|| (volume, connector.info()))
            })
            .collect();
        members.push((index, identity, bindings));
    }
    for (index, identity, bindings) in members {
        let object = &mut objects[index];
        if identity.id != 0 {
            object.cut_identity = Some(identity);
        }
        for (volume, connector) in bindings {
            object.set_cut_connector(volume, connector);
        }
    }
}

pub(super) fn write(objects: &[ProjectObject]) -> Result<Option<(String, Vec<u8>)>, SliceError> {
    let mut members = String::new();
    for (index, object) in objects.iter().enumerate() {
        let Some(identity) = object.cut_identity else {
            continue;
        };
        if identity.id == 0 {
            continue;
        }
        let bindings = object
            .volumes()
            .iter()
            .enumerate()
            .filter_map(|(ordinal, volume)| volume.cut_connector.map(|info| (ordinal, info)))
            .collect::<Vec<_>>();
        writeln!(
            members,
            " <object id=\"{}\">\n  <cut_id id=\"{}\" check_sum=\"{}\" connectors_cnt=\"{}\"/>",
            index + 1,
            identity.id,
            identity.checksum,
            identity.connector_count
        )
        .unwrap();
        if !bindings.is_empty() {
            members.push_str("  <connectors>\n");
            for (volume, connector) in bindings {
                let radius = format_tolerance(connector.radius_tolerance);
                let height = format_tolerance(connector.height_tolerance);
                writeln!(
                    members,
                    "   <connector volume_id=\"{volume}\" type=\"{}\" r_tolerance=\"{radius}\" h_tolerance=\"{height}\"/>",
                    connector.kind.raw()
                )
                .unwrap();
            }
            members.push_str("  </connectors>\n");
        }
        members.push_str(" </object>\n");
    }
    if members.is_empty() {
        return Ok(None);
    }
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>\n");
    xml.push_str(&members);
    xml.push_str("</objects>");
    Ok(Some((PATH.into(), xml.into_bytes())))
}

fn format_tolerance(value: f32) -> String {
    if value.is_finite() {
        return crate::options::format_number_precision(f64::from(value), 9);
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let word = if value.is_nan() { "nan" } else { "inf" };
    format!("{sign}{word}")
}
