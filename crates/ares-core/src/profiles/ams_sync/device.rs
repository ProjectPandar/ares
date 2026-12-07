//! Sidebar::build_filament_ams_list (Plater.cpp:6097–6165).
use std::collections::BTreeMap;

use super::{AmsTray, invalid, presets};
use crate::{SliceError, profiles::catalog::Catalog};

#[derive(Debug)]
pub(super) struct Device {
    pub units: Vec<Unit>,
    pub external: Vec<(String, Material)>,
}

#[derive(Debug)]
pub(super) struct Unit {
    pub id: String,
    pub toolhead: Option<Toolhead>,
    pub trays: Vec<Tray>,
}

#[derive(Debug)]
pub(super) struct Tray {
    pub id: String,
    pub toolhead: Option<Toolhead>,
    pub material: Material,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub(super) enum Toolhead {
    #[serde(rename = "R")]
    Right,
    #[serde(rename = "L")]
    Left,
    #[serde(rename = "LR")]
    Both,
}

#[derive(Debug)]
pub(super) struct Material {
    pub kind: String,
    pub colour: String,
    pub colours: Vec<String>,
    pub filament_id: String,
    pub exists: bool,
}

const RIGHT: i32 = 0x10000;

impl Device {
    pub(super) fn build_filament_ams_list(
        &self,
        catalog: &Catalog,
    ) -> Result<BTreeMap<i32, AmsTray>, SliceError> {
        let mut trays = BTreeMap::new();
        for (index, (id, material)) in self.external.iter().enumerate() {
            let id = coordinates(id, "external spool", 254..=255)?;
            let head = if index == 0 { RIGHT } else { 0 };
            trays.entry(head + id).or_insert(tray_config(
                catalog,
                material,
                (id, 0),
                "Ext".into(),
            )?);
        }
        for unit in &self.units {
            unit.append_trays(catalog, self.units.len() == 1, &mut trays)?;
        }
        if !trays
            .values()
            .any(|tray| tray.filament_exist || !tray.filament_type.is_empty())
        {
            return Err(invalid("Hub device has no loaded AMS filament"));
        }
        Ok(trays)
    }
}

impl Unit {
    fn append_trays(
        &self,
        catalog: &Catalog,
        single_unit: bool,
        trays: &mut BTreeMap<i32, AmsTray>,
    ) -> Result<(), SliceError> {
        let id = coordinates(&self.id, "AMS unit", 0..=152)?;
        let ht = (128..=152).contains(&id);
        if !ht && id > 25 {
            return Err(invalid(format!("invalid AMS unit id '{id}'")));
        }
        if !single_unit && self.toolhead.is_none() && self.trays.is_empty() {
            return Err(invalid(
                "Hub AMS unit has no toolhead on a multi-unit printer",
            ));
        }
        for tray in &self.trays {
            let slot = coordinates(&tray.id, "AMS tray", 0..=3)?;
            let head = match tray.toolhead.or(self.toolhead) {
                Some(Toolhead::Left) => 0,
                Some(Toolhead::Right | Toolhead::Both) => RIGHT,
                None if single_unit => RIGHT,
                None => {
                    return Err(invalid(
                        "Hub AMS tray has no toolhead on a multi-unit printer",
                    ));
                }
            };
            let name = if ht {
                format!("HT-{}", char::from(b'A' + (id - 128) as u8))
            } else {
                format!("{}{}", char::from(b'A' + id as u8), slot + 1)
            };
            trays.entry(head + id * 4 + slot).or_insert(tray_config(
                catalog,
                &tray.material,
                (id, slot),
                name,
            )?);
        }
        Ok(())
    }
}

fn tray_config(
    catalog: &Catalog,
    material: &Material,
    (id, slot): (i32, i32),
    name: String,
) -> Result<AmsTray, SliceError> {
    Ok(AmsTray {
        filament_id: material.filament_id.clone(),
        tag_uid: String::new(),
        ams_id: id.to_string(),
        slot_id: slot.to_string(),
        filament_type: material.kind.clone(),
        tray_name: name,
        filament_colour: colour(&material.colour)?,
        filament_colour_type: "0".to_owned(),
        filament_multi_colour: material
            .colours
            .iter()
            .map(|value| colour(value))
            .collect::<Result<_, _>>()?,
        filament_exist: material.exists,
        filament_slot_placeholder: false,
        filament_is_support: presets::is_support(catalog, &material.filament_id)?,
        filament_changed: None,
    })
}

fn coordinates(
    value: &str,
    label: &str,
    range: std::ops::RangeInclusive<i32>,
) -> Result<i32, SliceError> {
    value
        .parse()
        .ok()
        .filter(|id| range.contains(id))
        .ok_or_else(|| invalid(format!("invalid {label} id '{value}'")))
}

fn colour(value: &str) -> Result<String, SliceError> {
    if value.is_empty() {
        return Ok(String::new());
    }
    if !matches!(value.len(), 6 | 8) || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid(format!("invalid Hub colour '{value}'")));
    }
    let value = value.to_ascii_uppercase();
    let rgb = if value.len() == 8 && value.ends_with("FF") {
        &value[..6]
    } else {
        &value
    };
    Ok(format!("#{rgb}"))
}
