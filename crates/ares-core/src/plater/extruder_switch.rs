use serde::{Deserialize, Serialize};

use crate::options::{canonical_variant, get_index_for_extruder};
use crate::{ExtruderType, NozzleVolumeType, OrcaInt, SliceError, SyncColumn, SyncColumns};

/// The options the print tab's extruder switch reads (Tab.cpp:8937–9097, 9279–9363).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessExtruderSwitchInput {
    /// The printer's `printer_model` model ID, which names its toolheads.
    model_id: String,
    /// `PresetBundle::is_bbl_vendor`.
    bbl: bool,
    /// `nozzle_diameter` entries (`PresetBundle::get_printer_extruder_count`).
    extruder_count: usize,
    extruder_type: Vec<ExtruderType>,
    extruder_variant_list: Vec<String>,
    /// The project's `nozzle_volume_type`.
    nozzle_volume_type: Vec<NozzleVolumeType>,
    print_extruder_id: Vec<OrcaInt>,
    print_extruder_variant: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ExtruderSwitchTag {
    pub label: String,
    /// The vector slot the tag binds, or none to keep the current one (`switch_excluder` returns on -1).
    pub slot: Option<usize>,
    pub extruder: usize,
    pub volume: NozzleVolumeType,
}

/// The print tab's extruder switch: its tags, the first selected, or none when it is inactive.
#[derive(Debug, Serialize)]
pub struct ProcessExtruderSwitch {
    pub tags: Vec<ExtruderSwitchTag>,
    /// The slot bound without a switch, extruder 0's (`switch_excluder(-1)`).
    pub slot: Option<usize>,
}

impl ProcessExtruderSwitch {
    pub fn from_json(input: &str) -> Result<Self, SliceError> {
        let input: ProcessExtruderSwitchInput = serde_json::from_str(input)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        Ok(input.resolve())
    }
}

impl ProcessExtruderSwitchInput {
    fn resolve(mut self) -> ProcessExtruderSwitch {
        // A printer without nozzle diameters has one extruder (PresetBundle.cpp:5400–5412).
        let count = self.extruder_count.max(1);
        // update_extruder_variants sizes the project's volume types to the extruders (Tab.cpp:8942–8944).
        self.nozzle_volume_type
            .resize(count, NozzleVolumeType::Standard);
        let slot = self.slot(0, self.nozzle_volume_type[0]);
        if count < 2 || !self.different_extruders() {
            return ProcessExtruderSwitch {
                tags: Vec::new(),
                slot,
            };
        }
        // Tab.cpp:9093–9095: toolhead names on a Bambu printer with two extruders.
        let toolheads = count == 2 && self.bbl;
        let tags = (0..count)
            .flat_map(|extruder| {
                let name = if toolheads {
                    toolhead_name(&self.model_id, extruder).to_owned()
                } else {
                    format!("T{}", extruder + 1)
                };
                // A Hybrid extruder has a Standard and a High Flow tag (Tab.cpp:9104–9107, 683–716).
                let volumes = match self.nozzle_volume_type[extruder] {
                    NozzleVolumeType::Hybrid => {
                        vec![NozzleVolumeType::Standard, NozzleVolumeType::HighFlow]
                    }
                    volume => vec![volume],
                };
                volumes
                    .into_iter()
                    .map(|volume| ExtruderSwitchTag {
                        label: format!("{name} {}", short_volume_name(volume)),
                        slot: self.slot(extruder, volume),
                        extruder,
                        volume,
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        ProcessExtruderSwitch { tags, slot }
    }

    /// `DynamicPrintConfig::support_different_extruders` (PrintConfig.cpp:10807–10828).
    fn different_extruders(&self) -> bool {
        let mut variants = (0..self.extruder_count)
            .filter_map(|index| {
                self.extruder_variant_list
                    .get(index)
                    .or(self.extruder_variant_list.first())
            })
            .flat_map(|list| list.split(','))
            .collect::<Vec<_>>();
        variants.sort_unstable();
        variants.dedup();
        variants.len() > 1
    }

    /// `get_index_for_extruder` on the print tab's own config (Tab.cpp:9311–9315), which has no
    /// `extruder_variant_list` to generate missing IDs from (PrintConfig.cpp:10836–10838).
    fn slot(&self, extruder: usize, volume: NozzleVolumeType) -> Option<usize> {
        let extruder_type = self
            .extruder_type
            .get(extruder)
            .or(self.extruder_type.first())?;
        let variant = canonical_variant(*extruder_type, volume);
        get_index_for_extruder(
            (extruder as i32 + 1, &variant),
            Some(&self.print_extruder_id),
            &self.print_extruder_variant,
            &[],
            1,
        )
    }
}

/// `get_toolhead_display_name(.., Nozzle, TitleCase, short)` (DevConfigUtil.cpp:379–435): extruder 0 is
/// the deputy toolhead. Only the X2D's `tool_head_display_names` (N6.json:99–110) differ from the Left
/// and Right fallback.
fn toolhead_name(model_id: &str, extruder: usize) -> &'static str {
    match (model_id, extruder) {
        ("N6", 0) => "Main",
        ("N6", _) => "Auxiliary",
        (_, 0) => "Left",
        _ => "Right",
    }
}

/// `short_nozzle_volume_name` (Tab.cpp:9007–9030).
fn short_volume_name(volume: NozzleVolumeType) -> &'static str {
    match volume {
        NozzleVolumeType::Standard => "SF",
        NozzleVolumeType::HighFlow => "HF",
        NozzleVolumeType::TpuHighFlow => "TPU HF",
        NozzleVolumeType::E3dHighFlow => "E3D HF",
        NozzleVolumeType::ExtraHighFlow => "XHF",
        NozzleVolumeType::Hybrid => "Hybrid",
    }
}

/// `get_extruder_sync_targets` and `position` (`Tab.cpp:9259-9276, 9432-9447`) for the chosen
/// tag; columns without a position are dropped.
pub fn process_extruder_sync_columns(
    input: &str,
    tag_index: usize,
) -> Result<SyncColumns, SliceError> {
    let input: ProcessExtruderSwitchInput =
        serde_json::from_str(input).map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    let tags = input.clone().resolve().tags;
    let source_tag = tags
        .get(tag_index)
        .ok_or_else(|| SliceError::InvalidInput("missing sync tag".to_owned()))?;
    let source = source_tag.extruder;
    let active = source_tag.volume;
    let count = input.extruder_count.max(1);
    let mut volumes = input.nozzle_volume_type.clone();
    volumes.resize(count, NozzleVolumeType::Standard);
    let targets = (0..count).filter(|&extruder| {
        extruder != source
            && input.extruder_type.get(extruder) == input.extruder_type.get(source)
            && (volumes[extruder] == active || volumes[extruder] == NozzleVolumeType::Hybrid)
    });
    let mut extruders = vec![source];
    extruders.extend(targets);
    extruders.sort_unstable();
    let mut columns = Vec::new();
    let mut source_index = 0;
    for extruder in extruders {
        let Some(tag) = tags
            .iter()
            .find(|tag| tag.extruder == extruder && tag.volume == active)
        else {
            continue;
        };
        let Some(slot) = tag.slot else {
            continue;
        };
        let title = tag.label.clone();
        let name = if count == 2 && input.bbl {
            format!(
                "{} nozzle",
                toolhead_name(&input.model_id, extruder).to_lowercase()
            )
        } else {
            title.clone()
        };
        if extruder == source {
            source_index = columns.len();
        }
        columns.push(SyncColumn { title, name, slot });
    }
    Ok(SyncColumns {
        columns,
        source: source_index,
        toolheads: count == 2 && input.bbl,
    })
}
