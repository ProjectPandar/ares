//! Pandar Hub printer/materials JSON to device data.
use serde::Deserialize;

use super::device::{Device, Material, Toolhead, Tray, Unit};

#[derive(Debug)]
pub struct HubAmsDevice(pub(super) Device);

#[derive(Deserialize)]
#[serde(untagged)]
enum Document {
    Printer { materials: Materials },
    Materials(Materials),
}

#[derive(Deserialize)]
struct Materials {
    ams_units: Vec<HubUnit>,
    external_spools: Vec<HubSpool>,
}

#[derive(Deserialize)]
struct HubUnit {
    unit_id: String,
    toolhead: Option<Toolhead>,
    trays: Vec<HubTray>,
}

#[derive(Deserialize)]
struct HubTray {
    tray_id: String,
    toolhead: Option<Toolhead>,
    #[serde(flatten)]
    material: HubMaterial,
}

#[derive(Deserialize)]
struct HubSpool {
    external_id: String,
    #[serde(flatten)]
    material: HubMaterial,
}

#[derive(Deserialize)]
struct HubMaterial {
    #[serde(rename = "type")]
    kind: Option<String>,
    color: Option<String>,
    multi_color: Option<Vec<String>>,
    filament_id: Option<String>,
    exists: Option<bool>,
}

impl From<HubMaterial> for Material {
    fn from(value: HubMaterial) -> Self {
        Self {
            kind: value.kind.unwrap_or_default(),
            colour: value.color.unwrap_or_default(),
            colours: value.multi_color.unwrap_or_default(),
            filament_id: value.filament_id.unwrap_or_default(),
            exists: value.exists.unwrap_or_default(),
        }
    }
}

impl HubAmsDevice {
    /// Decode the printer response or its standalone materials object.
    pub fn from_json(input: &[u8]) -> Result<Self, serde_json::Error> {
        let (Document::Printer { materials } | Document::Materials(materials)) =
            serde_json::from_slice(input)?;
        Ok(Self(Device {
            units: materials
                .ams_units
                .into_iter()
                .map(|unit| Unit {
                    id: unit.unit_id,
                    toolhead: unit.toolhead,
                    trays: unit
                        .trays
                        .into_iter()
                        .map(|tray| Tray {
                            id: tray.tray_id,
                            toolhead: tray.toolhead,
                            material: tray.material.into(),
                        })
                        .collect(),
                })
                .collect(),
            external: materials
                .external_spools
                .into_iter()
                .map(|spool| (spool.external_id, spool.material.into()))
                .collect(),
        }))
    }
}
