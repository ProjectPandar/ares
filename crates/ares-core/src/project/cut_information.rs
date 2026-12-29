//! `bbs_3mf.cpp:2317–2334,7883–7944`: object cut IDs and volume connector records.

use std::{collections::BTreeSet, fmt::Write};

use super::{
    PackagePath, ProjectArchive, ProjectObject,
    official_attributes::{ptree_f32, ptree_i32, ptree_u64},
    property_tree::{Node, parse},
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CutIdentity {
    pub(crate) id: u64,
    checksum: u64,
    connector_count: u64,
}

/// Inputs of `GLGizmoCut3D::perform_cut` / `update_object_cut_id`
/// (`GLGizmoCut.cpp:3555-3574,3630-3663`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct CutIdentityUpdate {
    pub(crate) keep_upper: bool,
    pub(crate) keep_lower: bool,
    pub(crate) create_dowels: bool,
    pub(crate) dowels_count: usize,
    pub(crate) invalidate_cut_info: bool,
    pub(crate) connectors_added: usize,
    pub(crate) fresh_id: u64,
}

impl CutIdentity {
    pub(super) fn after_cut(source: Option<Self>, update: CutIdentityUpdate) -> Option<Self> {
        let mut identity = source.unwrap_or_else(Self::invalid);
        identity.connector_count += update.connectors_added as u64;
        if !update.keep_upper || !update.keep_lower || update.invalidate_cut_info {
            return (identity.id != 0).then_some(identity);
        }
        if identity.id == 0 {
            identity.id = update.fresh_id;
        }
        let mut count: i64 = -1;
        if update.keep_upper {
            count += 1;
        }
        if update.keep_lower {
            count += 1;
        }
        if update.create_dowels {
            count += update.dowels_count as i64;
        }
        if count > 0 {
            identity.checksum += count as u64;
        }
        Some(identity)
    }

    fn invalid() -> Self {
        Self {
            id: 0,
            checksum: 1,
            connector_count: 0,
        }
    }
}

impl ProjectObject {
    pub(crate) fn cut_identity(&self) -> Option<CutIdentity> {
        self.cut_identity
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CutConnector {
    pub(super) kind: CutConnectorKind,
    pub(super) radius_tolerance: f32,
    pub(super) height_tolerance: f32,
}

struct ParsedConnector {
    kind: i32,
    radius_tolerance: f32,
    height_tolerance: f32,
}

impl ParsedConnector {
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
        let document = parse(&bytes).map_err(invalid)?;
        let root = document.child(b"objects").map_err(invalid)?;
        let mut members = Vec::new();
        for object in &root.children {
            let ordinal = object
                .attribute_optional(b"id")
                .and_then(|raw| ptree_i32(&String::from_utf8_lossy(raw)).ok())
                .unwrap_or(-1);
            if ordinal <= 0 || !ordinals.insert(ordinal) {
                continue;
            }
            let Ok(index) = usize::try_from(ordinal - 1) else {
                continue;
            };
            if index >= objects.len() {
                continue;
            }
            let identity = parse_identity(object)?;
            let bindings = parse_connectors(object)?;
            members.push((index, identity, bindings));
        }
        for (index, identity, bindings) in members {
            apply_member(&mut objects[index], identity, bindings);
        }
    }
    Ok(())
}

fn apply_member(
    object: &mut ProjectObject,
    identity: CutIdentity,
    bindings: Vec<(usize, ParsedConnector)>,
) {
    if identity.id != 0 {
        object.cut_identity = Some(identity);
    }
    for (volume, connector) in bindings {
        if volume < object.volumes().len() {
            object.set_cut_connector(volume, connector.info());
        }
    }
}

fn parse_identity(object: &Node) -> Result<CutIdentity, SliceError> {
    let mut identity = CutIdentity::invalid();
    for cut in object.children_named(b"cut_id") {
        identity = CutIdentity {
            id: ptree_u64_node(cut, b"id")?,
            checksum: ptree_u64_node(cut, b"check_sum")?,
            connector_count: ptree_u64_node(cut, b"connectors_cnt")?,
        };
    }
    Ok(identity)
}

fn parse_connectors(object: &Node) -> Result<Vec<(usize, ParsedConnector)>, SliceError> {
    let mut connectors = Vec::new();
    for group in object.children_named(b"connectors") {
        for connector in group.children_named(b"connector") {
            let volume = ptree_i32_node(connector, b"volume_id")?;
            let kind = ptree_i32_node(connector, b"type")?;
            let radius_tolerance = ptree_f32_node(connector, b"r_tolerance")?;
            let height_tolerance = ptree_f32_node(connector, b"h_tolerance")?;
            if let Ok(volume) = usize::try_from(volume) {
                connectors.push((
                    volume,
                    ParsedConnector {
                        kind,
                        radius_tolerance,
                        height_tolerance,
                    },
                ));
            }
        }
    }
    Ok(connectors)
}

fn node_text(node: &Node, key: &[u8]) -> Result<String, SliceError> {
    node.attribute(key)
        .map(|value| String::from_utf8_lossy(value).into_owned())
        .map_err(invalid)
}

fn ptree_i32_node(node: &Node, key: &[u8]) -> Result<i32, SliceError> {
    let value = node_text(node, key)?;
    ptree_i32(&value).map_err(|_| invalid("conversion of data to type \"int\" failed"))
}

fn ptree_f32_node(node: &Node, key: &[u8]) -> Result<f32, SliceError> {
    let value = node_text(node, key)?;
    ptree_f32(&value).map_err(|_| invalid("conversion of data to type \"float\" failed"))
}

fn ptree_u64_node(node: &Node, key: &[u8]) -> Result<u64, SliceError> {
    let value = node_text(node, key)?;
    ptree_u64(&value).map_err(|_| invalid("conversion of data to type \"unsigned long\" failed"))
}

fn invalid(reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project cut information XML: {reason}"))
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
