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
    pub(super) fn new(id: u64, connector_count: usize, pin_count: usize) -> Self {
        Self {
            id,
            checksum: 2 + pin_count as u64,
            connector_count: connector_count as u64,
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

type Binding = (usize, CutConnector);
type Member = (usize, CutIdentity, Vec<Binding>);

fn complete_family(members: &[Member], objects: &[ProjectObject]) -> bool {
    use CutConnectorKind::Dowel;
    use ProjectVolumeType::{ModelPart, NegativeVolume};
    let Some((_, identity, _)) = members.first() else {
        return false;
    };
    if identity.id == 0
        || members
            .iter()
            .any(|(index, id, _)| id != identity || objects[*index].instances().len() != 1)
    {
        return false;
    }
    let mut halves = Vec::with_capacity(2);
    let mut pins = Vec::new();
    for (index, _, bindings) in members {
        let [solid, tools @ ..] = objects[*index].volumes() else {
            return false;
        };
        if solid.volume_type() != ModelPart {
            return false;
        }
        if tools.is_empty() {
            if identity.connector_count == 0 && bindings.is_empty() {
                halves.push((bindings, true, true));
                continue;
            }
            let &[(0, connector)] = bindings.as_slice() else {
                return false;
            };
            pins.push((*index, connector));
            continue;
        }
        if tools.len() != bindings.len()
            || bindings
                .iter()
                .enumerate()
                .any(|(index, &(ordinal, _))| ordinal != index + 1)
        {
            return false;
        }
        let upper = tools
            .iter()
            .all(|tool| tool.volume_type() == NegativeVolume);
        let lower =
            tools
                .iter()
                .zip(bindings)
                .all(|(tool, (_, binding))| match tool.volume_type() {
                    NegativeVolume => binding.kind == Dowel,
                    ModelPart => binding.kind != Dowel,
                    _ => false,
                });
        halves.push((bindings, upper, lower));
    }
    let &[
        (first, first_upper, first_lower),
        (second, second_upper, second_lower),
    ] = halves.as_slice()
    else {
        return false;
    };
    if first != second
        || !((first_upper && second_lower) || (second_upper && first_lower))
        || *identity != CutIdentity::new(identity.id, first.len(), pins.len())
    {
        return false;
    }
    // The pin order comes from model object ordinals, not the sidecar's XML order.
    pins.sort_unstable_by_key(|&(index, _)| index);
    pins.into_iter().map(|(_, connector)| connector).eq(first
        .iter()
        .filter_map(|&(_, connector)| (connector.kind == Dowel).then_some(connector)))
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
        let bindings = connectors
            .iter()
            .map(|connector| Some((connector.volume, connector.info()?)))
            .collect::<Option<Vec<_>>>()?;
        members.push((index, id, bindings));
    }
    if members.is_empty() {
        return Some(());
    }
    if !complete_family(&members, objects) {
        return None;
    }
    for (index, id, bindings) in members {
        let object = &mut objects[index];
        object.cut_identity = Some(id);
        for (volume, connector) in bindings {
            object.set_cut_connector(volume, connector);
        }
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
        let bindings = object
            .volumes()
            .iter()
            .enumerate()
            .filter_map(|(ordinal, volume)| volume.cut_connector.map(|info| (ordinal, info)))
            .collect();
        members.push((index, identity, bindings));
    }
    if members.is_empty() {
        return Ok(None);
    }
    if !complete_family(&members, objects) {
        return Err(unsupported());
    }
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<objects>\n");
    for (index, identity, bindings) in members {
        let ordinal = index + 1;
        let CutIdentity {
            id,
            checksum,
            connector_count,
        } = identity;
        writeln!(xml, "  <object id=\"{ordinal}\">\n    <cut_id id=\"{id}\" check_sum=\"{checksum}\" connectors_cnt=\"{connector_count}\"/>\n    <connectors>").unwrap();
        for (volume, connector) in bindings {
            let CutConnector {
                kind,
                radius_tolerance,
                height_tolerance,
            } = connector;
            let kind = kind as u32;
            writeln!(xml, "      <connector volume_id=\"{volume}\" type=\"{kind}\" r_tolerance=\"{radius_tolerance}\" h_tolerance=\"{height_tolerance}\"/>").unwrap();
        }
        xml.push_str("    </connectors>\n  </object>\n");
    }
    xml.push_str("</objects>\n");
    Ok(Some((PATH.into(), xml.into_bytes())))
}
