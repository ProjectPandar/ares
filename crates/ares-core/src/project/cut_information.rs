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
    pub(super) fn new(id: u64, kind: CutConnectorKind, connector_count: usize) -> Self {
        Self {
            id,
            checksum: match kind {
                CutConnectorKind::Plug | CutConnectorKind::Snap => 2,
                CutConnectorKind::Dowel => 2 + connector_count as u64,
            },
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
    let Some((_, identity, bindings)) = members.first() else {
        return false;
    };
    let Some(&(_, connector)) = bindings.first() else {
        return false;
    };
    let count = match connector.kind {
        CutConnectorKind::Plug | CutConnectorKind::Snap => bindings.len(),
        CutConnectorKind::Dowel => match members.len() {
            3 => 1,
            4 => 2,
            _ => return false,
        },
    };
    if identity.id == 0
        || *identity != CutIdentity::new(identity.id, connector.kind, count)
        || members.len() as u64 != identity.checksum
        || members
            .iter()
            .any(|(index, id, _)| id != identity || objects[*index].instances().len() != 1)
    {
        return false;
    }
    match connector.kind {
        CutConnectorKind::Plug => {
            complete_one_sided(members, objects, bindings, CutConnectorKind::Plug)
        }
        CutConnectorKind::Snap => {
            matches!(bindings.len(), 1 | 2)
                && complete_one_sided(members, objects, bindings, CutConnectorKind::Snap)
        }
        CutConnectorKind::Dowel => complete_dowels(members, objects, count),
    }
}

fn complete_one_sided(
    members: &[Member],
    objects: &[ProjectObject],
    bindings: &[Binding],
    kind: CutConnectorKind,
) -> bool {
    use ProjectVolumeType::{ModelPart, NegativeVolume};
    if bindings
        .iter()
        .enumerate()
        .any(|(index, &(ordinal, connector))| ordinal != index + 1 || connector.kind != kind)
    {
        return false;
    }
    let mut upper = 0;
    for (index, _, records) in members {
        let [solid, tools @ ..] = objects[*index].volumes() else {
            return false;
        };
        if records != bindings || solid.volume_type() != ModelPart || tools.len() != bindings.len()
        {
            return false;
        }
        if tools
            .iter()
            .all(|tool| tool.volume_type() == NegativeVolume)
        {
            upper += 1;
        } else if !tools.iter().all(|tool| tool.volume_type() == ModelPart) {
            return false;
        }
    }
    upper == 1
}

fn complete_dowels(members: &[Member], objects: &[ProjectObject], count: usize) -> bool {
    use ProjectVolumeType::{ModelPart, NegativeVolume};
    let mut halves = Vec::with_capacity(2);
    let mut pins = Vec::with_capacity(count);
    for (index, _, bindings) in members {
        match objects[*index].volumes() {
            [pin] if pin.volume_type() == ModelPart => {
                let &[(0, connector)] = bindings.as_slice() else {
                    return false;
                };
                pins.push((*index, connector));
            }
            [solid, tools @ ..]
                if solid.volume_type() == ModelPart
                    && tools.len() == count
                    && tools
                        .iter()
                        .all(|tool| tool.volume_type() == NegativeVolume)
                    && bindings.len() == count
                    && bindings
                        .iter()
                        .enumerate()
                        .all(|(index, &(ordinal, connector))| {
                            ordinal == index + 1 && connector.kind == CutConnectorKind::Dowel
                        }) =>
            {
                halves.push(bindings.as_slice());
            }
            _ => return false,
        }
    }
    let [upper, lower] = halves.as_slice() else {
        return false;
    };
    // The pin order comes from model object ordinals, not the sidecar's XML order.
    pins.sort_unstable_by_key(|&(index, _)| index);
    upper == lower
        && pins
            .into_iter()
            .map(|(_, connector)| connector)
            .eq(upper.iter().map(|&(_, connector)| connector))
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
