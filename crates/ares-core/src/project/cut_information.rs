//! `bbs_3mf.cpp:2317–2334,7883–7944`: object cut IDs and volume connector records.

use std::{collections::BTreeSet, fmt::Write};

use serde::Deserialize;

use super::{
    PackagePath, ProjectArchive, ProjectObject, ProjectVolumeType,
    xml::{XmlRole, deserialize_xml},
};
use crate::SliceError;

pub(super) const PATH: &str = "Metadata/cut_information.xml";

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u32)]
pub(super) enum CutConnectorKind {
    Plug = 0,
    Dowel = 1,
    Snap = 2,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct CutIdentity {
    #[serde(rename = "@id")]
    pub(super) id: u64,
    #[serde(rename = "@check_sum")]
    checksum: u64,
    #[serde(rename = "@connectors_cnt")]
    connector_count: u64,
}

impl CutIdentity {
    pub(super) fn new(id: u64, kind: CutConnectorKind) -> Self {
        Self {
            id,
            checksum: match kind {
                CutConnectorKind::Plug | CutConnectorKind::Snap => 2,
                CutConnectorKind::Dowel => 3,
            },
            connector_count: 1,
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
    cut_id: CutIdentity,
    #[serde(default)]
    connectors: Connectors,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Connectors {
    #[serde(rename = "connector", default)]
    entries: Vec<Connector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Connector {
    #[serde(rename = "@volume_id")]
    volume: usize,
    #[serde(rename = "@type")]
    kind: u32,
    #[serde(rename = "@r_tolerance")]
    radius_tolerance: f32,
    #[serde(rename = "@h_tolerance")]
    height_tolerance: f32,
}

impl Connector {
    fn info(&self) -> Option<CutConnector> {
        let kind = match self.kind {
            0 => CutConnectorKind::Plug,
            1 => CutConnectorKind::Dowel,
            2 => CutConnectorKind::Snap,
            _ => return None,
        };
        [self.radius_tolerance, self.height_tolerance]
            .into_iter()
            .all(|value| value.is_finite() && value >= 0.0)
            .then_some(CutConnector {
                kind,
                radius_tolerance: self.radius_tolerance,
                height_tolerance: self.height_tolerance,
            })
    }
}

type Member = (usize, CutIdentity, usize, CutConnector);

fn complete_family(members: &[Member], objects: &[ProjectObject]) -> bool {
    let Some(&(_, identity, _, connector)) = members.first() else {
        return false;
    };
    if identity.id == 0
        || identity != CutIdentity::new(identity.id, connector.kind)
        || members.len() as u64 != identity.checksum
    {
        return false;
    }
    let (mut holes, mut pegs, mut pins) = (0, 0, 0);
    for &(index, id, volume, info) in members {
        let object = &objects[index];
        if id != identity || info != connector || object.instances().len() != 1 {
            return false;
        }
        use ProjectVolumeType::{ModelPart, NegativeVolume};
        match (volume, object.volumes()) {
            (1, [solid, tool]) if solid.volume_type() == ModelPart => match tool.volume_type() {
                NegativeVolume => holes += 1,
                ModelPart => pegs += 1,
                _ => return false,
            },
            (0, [pin]) if pin.volume_type() == ModelPart => pins += 1,
            _ => return false,
        }
    }
    match connector.kind {
        CutConnectorKind::Plug | CutConnectorKind::Snap => (holes, pegs, pins) == (1, 1, 0),
        CutConnectorKind::Dowel => (holes, pegs, pins) == (2, 0, 1),
    }
}

// A sidecar outside the supported family must not be discarded by project save. It does not
// change existing geometry-only loads or slicing of a partial family.
pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
    objects: &mut [ProjectObject],
) -> Result<bool, SliceError> {
    let mut matches = paths
        .iter()
        .filter(|path| path.as_str().eq_ignore_ascii_case(PATH));
    let Some(path) = matches.next() else {
        return Ok(false);
    };
    if matches.next().is_some() {
        return Ok(true);
    }
    let Ok(document) =
        deserialize_xml::<CutInformation>(&archive.read(path)?, XmlRole::CutInformation)
    else {
        return Ok(true);
    };
    Ok(restore(document, objects).is_none())
}

fn restore(document: CutInformation, objects: &mut [ProjectObject]) -> Option<()> {
    let mut ordinals = BTreeSet::new();
    let mut members = Vec::new();
    for object in document.objects {
        let index = object.ordinal.checked_sub(1)?;
        if index >= objects.len() || !ordinals.insert(index) {
            return None;
        }
        let id = object.cut_id;
        let connectors = object.connectors.entries;
        if id.id == 0 && id.connector_count == 0 && connectors.is_empty() {
            continue;
        }
        let [connector] = connectors.as_slice() else {
            return None;
        };
        members.push((index, id, connector.volume, connector.info()?));
    }
    if members.is_empty() {
        return Some(());
    }
    if !complete_family(&members, objects) {
        return None;
    }
    for (index, id, volume, connector) in members {
        objects[index].cut_identity = Some(id);
        objects[index].set_cut_connector(volume, connector);
    }
    Some(())
}

pub(super) fn write(objects: &[ProjectObject]) -> Result<Option<(String, Vec<u8>)>, SliceError> {
    let unsupported = || {
        SliceError::InvalidInput(
            "Cannot save a project containing unsupported cut information.".into(),
        )
    };
    let mut members = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        let Some(identity) = object.cut_identity else {
            continue;
        };
        let mut connectors = object
            .volumes()
            .iter()
            .enumerate()
            .filter_map(|(ordinal, volume)| volume.cut_connector.map(|info| (ordinal, info)));
        let (volume, connector) = connectors.next().ok_or_else(unsupported)?;
        if connectors.next().is_some() {
            return Err(unsupported());
        }
        members.push((index, identity, volume, connector));
    }
    if members.is_empty() {
        return Ok(None);
    }
    if !complete_family(&members, objects) {
        return Err(unsupported());
    }
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<objects>\n");
    for (index, identity, volume, connector) in members {
        let ordinal = index + 1;
        let CutIdentity {
            id,
            checksum,
            connector_count,
        } = identity;
        let CutConnector {
            kind,
            radius_tolerance,
            height_tolerance,
        } = connector;
        let kind = kind as u32;
        writeln!(xml, "  <object id=\"{ordinal}\">\n    <cut_id id=\"{id}\" check_sum=\"{checksum}\" connectors_cnt=\"{connector_count}\"/>\n    <connectors>\n      <connector volume_id=\"{volume}\" type=\"{kind}\" r_tolerance=\"{radius_tolerance}\" h_tolerance=\"{height_tolerance}\"/>\n    </connectors>\n  </object>").unwrap();
    }
    xml.push_str("</objects>\n");
    Ok(Some((PATH.into(), xml.into_bytes())))
}
