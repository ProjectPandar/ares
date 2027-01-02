//! The project's per-plate custom G-codes (`Model::plates_custom_gcodes`,
//! `Model.hpp:1562-1570`), loaded from `Metadata/custom_gcode_per_layer.xml`
//! (`bbs_3mf.cpp:220`, `:3208-3292`).
mod json;
pub(super) mod save;

use std::{collections::BTreeMap, fmt::Display};

use serde::{Deserialize, Serialize};

use crate::{
    SliceError,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
};

use super::{
    ProjectArchive,
    domain::Project,
    property_tree::{Node, parse},
};

const CUSTOM_GCODE_PER_PRINT_Z_FILE: &str = "Metadata/custom_gcode_per_layer.xml";
const ROOT: &[u8] = b"custom_gcodes_per_layer";

/// `CustomGCode::Mode` (`CustomGCode.hpp:68-76`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum CustomGCodeMode {
    #[default]
    Undef,
    SingleExtruder,
    MultiAsSingle,
    MultiExtruder,
}

/// `CustomGCode::Info` (`CustomGCode.hpp:82-92`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CustomGCodeInfo {
    pub mode: CustomGCodeMode,
    pub gcodes: Vec<CustomGCodeItem>,
}

/// The `bbs_3mf.cpp:1948-1951` entry match, the extractor and the
/// `Model.cpp:365-366` mode check.
pub(crate) fn load(
    archive: &mut ProjectArchive<'_>,
) -> Result<BTreeMap<i32, CustomGCodeInfo>, SliceError> {
    let mut plates = BTreeMap::new();
    let mut loaded = false;
    for path in archive.matching_entries(CUSTOM_GCODE_PER_PRINT_Z_FILE) {
        if archive.entry_is_directory(path) || archive.declared_size(path) == 0 {
            continue;
        }
        let Ok(bytes) = archive.read_index(path) else {
            continue;
        };
        if bytes.is_empty() {
            return Err(invalid("unexpected end of input"));
        }
        loaded = true;
        plates.clear();
        plates.extend(extract(&bytes)?);
    }
    if !loaded {
        return Ok(BTreeMap::new());
    }
    for info in plates.values_mut() {
        check_mode_for_custom_gcode_per_print_z(info);
    }
    Ok(plates)
}

/// Refuse ids whose upstream use indexes from `extruder - 1` without a
/// lower-bound check (`ToolOrdering.cpp:3317`, `Print.cpp:786-795`).
pub(crate) fn validate_for_slice(info: &CustomGCodeInfo) -> Result<(), SliceError> {
    for item in &info.gcodes {
        let invalid = match item.kind {
            CustomGCodeType::ColorChange => {
                item.extruder < 1 && info.mode != CustomGCodeMode::SingleExtruder
            }
            CustomGCodeType::ToolChange => {
                item.extruder < 1 && info.mode != CustomGCodeMode::SingleExtruder
            }
            _ => false,
        };
        if invalid {
            let feature = match item.kind {
                CustomGCodeType::ColorChange => "custom G-code ColorChange extruder < 1",
                _ => "custom G-code ToolChange extruder < 1",
            };
            return Err(SliceError::UnsupportedProjectFeature(feature.to_owned()));
        }
    }
    Ok(())
}
/// `_extract_custom_gcode_per_print_z_from_archive` (`bbs_3mf.cpp:3208-3292`).
fn extract(input: &[u8]) -> Result<BTreeMap<i32, CustomGCodeInfo>, SliceError> {
    let mut plates = BTreeMap::new();
    if input.is_empty() {
        return Ok(plates);
    }
    let document = parse(input).map_err(invalid)?;
    let Some(first) = document.first() else {
        return Ok(plates);
    };
    if first.name() != ROOT {
        return Ok(plates);
    }
    let has_plate_info = first.children.iter().any(|node| node.name() == b"plate");
    if has_plate_info {
        for node in first.children_named(b"plate") {
            let plate_id = node
                .children_named(b"plate_info")
                .try_fold(-1, |_, code| number(code, "id"))?;
            if plate_id == -1 {
                continue;
            }
            extract_code(&mut plates, plate_id, &node.children)?;
        }
    } else {
        extract_code(&mut plates, 1, &first.children)?;
    }
    Ok(plates)
}

fn extract_code(
    plates: &mut BTreeMap<i32, CustomGCodeInfo>,
    plate_id: i32,
    codes: &[Node],
) -> Result<(), SliceError> {
    let key = plate_id
        .checked_sub(1)
        .ok_or_else(|| invalid(format_args!("plate id {plate_id} is out of range")))?;
    for code in codes {
        match code.name() {
            b"mode" => {
                let mode = required(code, "value")?;
                plates.entry(key).or_default().mode = match mode.as_str() {
                    "SingleExtruder" => CustomGCodeMode::SingleExtruder,
                    "MultiAsSingle" => CustomGCodeMode::MultiAsSingle,
                    _ => CustomGCodeMode::MultiExtruder,
                };
            }
            b"layer" => {
                let print_z = double(code, "top_z")?;
                let extruder = number(code, "extruder")?;
                let color = required(code, "color")?;
                let (kind, raw_kind, extra) = if code.attribute_optional(b"type").is_none() {
                    let gcode = required(code, "gcode")?;
                    let kind = match gcode.as_str() {
                        "M600" => CustomGCodeType::ColorChange,
                        "M601" => CustomGCodeType::PausePrint,
                        "tool_change" => CustomGCodeType::ToolChange,
                        _ => CustomGCodeType::Custom,
                    };
                    let extra = match kind {
                        CustomGCodeType::PausePrint => color.clone(),
                        CustomGCodeType::Custom => gcode,
                        _ => String::new(),
                    };
                    (kind, kind.number(), extra)
                } else {
                    let raw_kind = number(code, "type")?;
                    (
                        custom_gcode_type(raw_kind),
                        raw_kind,
                        required(code, "extra")?,
                    )
                };
                plates.entry(key).or_default().gcodes.push(CustomGCodeItem {
                    print_z,
                    kind,
                    raw_kind,
                    extruder,
                    color,
                    extra,
                });
            }
            _ => {}
        }
    }
    Ok(())
}

/// `CustomGCode::Type` from its integer (`CustomGCode.hpp:14-22`).
fn custom_gcode_type(value: i32) -> CustomGCodeType {
    match value {
        0 => CustomGCodeType::ColorChange,
        1 => CustomGCodeType::PausePrint,
        2 => CustomGCodeType::ToolChange,
        3 => CustomGCodeType::Template,
        4 => CustomGCodeType::Custom,
        _ => CustomGCodeType::Unknown,
    }
}

/// `check_mode_for_custom_gcode_per_print_z` (`CustomGCode.cpp:41-58`).
fn check_mode_for_custom_gcode_per_print_z(info: &mut CustomGCodeInfo) {
    if info.mode != CustomGCodeMode::Undef {
        return;
    }
    let mut is_single_extruder = true;
    for item in &info.gcodes {
        if item.kind == CustomGCodeType::ToolChange {
            info.mode = CustomGCodeMode::MultiAsSingle;
            return;
        }
        if item.kind == CustomGCodeType::ColorChange && item.extruder > 1 {
            is_single_extruder = false;
        }
    }
    info.mode = if is_single_extruder {
        CustomGCodeMode::SingleExtruder
    } else {
        CustomGCodeMode::MultiExtruder
    };
}

/// `ptree::get<std::string>("<xmlattr>.key")`.
fn required(node: &Node, key: &str) -> Result<String, SliceError> {
    node.attribute_text(key.as_bytes()).map_err(invalid)
}

/// `ptree::get<T>`: stream extraction that skips surrounding whitespace and
/// must consume the whole value.
fn number(node: &Node, key: &str) -> Result<i32, SliceError> {
    let value = required(node, key)?;
    crate::project::official_attributes::ptree_i32(&value)
        .map_err(|_| invalid("conversion of data to type \"int\" failed"))
}

/// `ptree::get<double>`: the stream also fails on `inf`, `nan` and overflow.
fn double(node: &Node, key: &str) -> Result<f64, SliceError> {
    let value = required(node, key)?;
    crate::project::official_attributes::ptree_f64(&value)
        .map_err(|_| invalid("conversion of data to type \"double\" failed"))
}

fn invalid(reason: impl Display) -> SliceError {
    SliceError::InvalidInput(format!(
        "invalid project custom G-codes per layer XML: {reason}"
    ))
}

fn remapped_plate_index(index: i32, deleted: usize, old_len: usize) -> Option<i32> {
    if index < 0 || index as usize >= old_len {
        return Some(index);
    }
    let index = index as usize;
    if index == deleted {
        return None;
    }
    Some(if index > deleted { index - 1 } else { index } as i32)
}

impl Project {
    pub(crate) fn replace_plate_custom_gcodes(
        &mut self,
        (plate_index, info): (i32, CustomGCodeInfo),
    ) {
        self.plates_custom_gcodes = BTreeMap::from([(plate_index, info)]);
    }

    /// `model.plates_custom_gcodes[plate_index] = …`
    /// (`Plater.cpp:8200`): the plate's own entry, leaving the others.
    pub(crate) fn set_plate_custom_gcodes(&mut self, plate_index: i32, info: CustomGCodeInfo) {
        self.plates_custom_gcodes.insert(plate_index, info);
    }

    /// `PartPlateList::remap_custom_gcodes` after deleting `deleted` of `old_len` plates
    /// (`PartPlate.cpp:6763-6790, 7137-7200`): later plates move their entries down by one;
    /// entries keyed past the old plate list keep their index.
    pub(crate) fn remove_plate_custom_gcodes(&mut self, deleted: usize, old_len: usize) {
        self.plates_custom_gcodes = std::mem::take(&mut self.plates_custom_gcodes)
            .into_iter()
            .filter_map(|(index, info)| {
                remapped_plate_index(index, deleted, old_len).map(|index| (index, info))
            })
            .collect();
    }

    /// `PartPlateList::remap_custom_gcodes` after reordering plates (`PartPlate.cpp:7226-7253`):
    /// entries keyed by a plate index follow their plate; entries outside the old list keep their index.
    pub(crate) fn remap_plate_custom_gcodes(&mut self, old_to_new: &[usize]) {
        self.plates_custom_gcodes = std::mem::take(&mut self.plates_custom_gcodes)
            .into_iter()
            .map(|(index, info)| {
                let mapped = usize::try_from(index)
                    .ok()
                    .filter(|&index| index < old_to_new.len())
                    .map_or(index, |index| old_to_new[index] as i32);
                (mapped, info)
            })
            .collect();
    }

    /// `CLI::run` (`OrcaSlicer.cpp:4117–4134`) removes only Custom items.
    pub(crate) fn remove_custom_plate_gcodes(&mut self) -> Vec<(i32, String)> {
        let mut removed = Vec::new();
        for (&plate, info) in &mut self.plates_custom_gcodes {
            info.gcodes.retain(|item| match item.kind {
                CustomGCodeType::Custom => {
                    removed.push((plate, item.extra.clone()));
                    false
                }
                _ => true,
            });
        }
        removed
    }

    /// `Model::plates_custom_gcodes`, keyed by the zero-based plate index.
    pub fn plates_custom_gcodes(&self) -> &BTreeMap<i32, CustomGCodeInfo> {
        &self.plates_custom_gcodes
    }

    /// `Model::get_curr_plate_custom_gcodes` (`Model.hpp:1565-1570`): the
    /// selected plate's entry, or an empty `Info`. An unselected project has
    /// `curr_plate_index` 0, as upstream right after loading.
    pub fn curr_plate_custom_gcodes(&self) -> CustomGCodeInfo {
        self.plates_custom_gcodes
            .get(&self.curr_plate_index)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn validate_slice_custom_gcodes(&self) -> Result<(), SliceError> {
        validate_for_slice(&self.curr_plate_custom_gcodes())
    }
}
