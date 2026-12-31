//! A plate's filament sequences (`PartPlate::get_first_layer_print_sequence` /
//! `get_other_layers_print_sequence` and their setters, `PartPlate.cpp:5618-5682`), as
//! `PlateSettingsDialog` reads and sets them from the plate's icon
//! (`Plater::open_platesettings_dialog`, `Plater.cpp:23189-23260`). See
//! `docs/architecture/web-plate-filament-sequence.md`.

use super::PlaterSession;
use crate::SliceError;
use crate::options::ProcessPrintSequence;
use crate::project::Metadata;

const FIRST: &str = "first_layer_print_sequence";
const OTHERS: &str = "other_layers_print_sequence";
const NUMS: &str = "other_layers_print_sequence_nums";

/// One other-layers range: its layers and the filament order printed on them
/// (`LayerPrintSequence`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerSequence {
    pub begin: i32,
    pub end: i32,
    /// 1-based filaments.
    pub order: Vec<i32>,
}

/// A plate's own filament sequences. An empty list is the dialog's Auto: the plate holds none of
/// that row's keys.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlateSequences {
    /// `first_layer_print_sequence`: 1-based filaments.
    pub first_layer: Vec<i32>,
    /// `other_layers_print_sequence` split by `other_layers_print_sequence_nums`.
    pub other_layers: Vec<LayerSequence>,
}

impl PlateSequences {
    /// The plate's keys as a 3MF load applies them (`bbs_3mf.cpp:4655-4661`), read as the plate's
    /// getters do: the ranges need both keys, split evenly, and at least three values per group
    /// (`ParameterUtils.cpp:17-48`, v2.5.5).
    pub(crate) fn from_metadata(metadata: &[Metadata]) -> Self {
        let value = |key| metadata.iter().find(|item| item.key == key);
        let ints = |item: &Metadata| {
            item.value
                .split_whitespace()
                .map(str::parse)
                .collect::<Result<Vec<i32>, _>>()
                .ok()
        };
        let first_layer = value(FIRST).and_then(ints).unwrap_or_default();
        let nums = value(NUMS).and_then(|item| item.value.trim().parse::<usize>().ok());
        let flat = value(OTHERS).and_then(ints);
        let other_layers = match (nums, flat) {
            (Some(nums), Some(flat))
                if nums > 0
                    && !flat.is_empty()
                    && flat.len().is_multiple_of(nums)
                    && flat.len() / nums >= 3 =>
            {
                let size = flat.len() / nums;
                flat.chunks_exact(size)
                    .map(|item| LayerSequence {
                        begin: item[0],
                        end: item[1],
                        order: item[2..].to_vec(),
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        Self {
            first_layer,
            other_layers,
        }
    }

    /// `metadata` with these sequences' keys, as Save writes a plate's config
    /// (`bbs_3mf.cpp:8456-8482`): an Auto row writes none of its keys
    /// (`set_first_layer_print_sequence` / `set_other_layers_print_sequence` erase them).
    pub(crate) fn apply(&self, metadata: &mut Vec<Metadata>) {
        metadata.retain(|item| ![FIRST, OTHERS, NUMS].contains(&item.key.as_str()));
        let join = |values: &mut dyn Iterator<Item = i32>| {
            values
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let entry = |key: &str, value: String| Metadata {
            key: key.to_owned(),
            value,
        };
        // `set_first_layer_print_sequence` erases a lone 0 as it does an empty order.
        if !self.first_layer.is_empty() && self.first_layer != [0] {
            metadata.push(entry(FIRST, join(&mut self.first_layer.iter().copied())));
        }
        if !self.other_layers.is_empty() {
            // `get_other_layers_print_sequence` (`ParameterUtils.cpp:36-49`): begin, end, order.
            let mut flat = self.other_layers.iter().flat_map(|range| {
                [range.begin, range.end]
                    .into_iter()
                    .chain(range.order.iter().copied())
            });
            metadata.push(entry(OTHERS, join(&mut flat)));
            metadata.push(entry(NUMS, self.other_layers.len().to_string()));
        }
    }
}

/// `PartPlate::has_plate_settings` (`PartPlate.cpp:2734`): the plate sets a bed type, print
/// sequence, first/other-layers filament sequence, or spiral mode.
pub(in crate::plater) fn has_plate_settings(
    bed_type: Option<&str>,
    sequence: Option<ProcessPrintSequence>,
    sequences: &PlateSequences,
    spiral_mode: Option<bool>,
) -> bool {
    bed_type.is_some_and(|bed| bed != "Default Plate")
        || sequence.is_some()
        || !sequences.first_layer.is_empty()
        || !sequences.other_layers.is_empty()
        || spiral_mode.is_some()
}

impl crate::Project {
    pub fn plate_has_settings(&self, index: usize) -> bool {
        let metadata = self
            .documents()
            .model_settings
            .plates
            .get(index)
            .map_or(&[][..], |settings| &settings.metadata);
        has_plate_settings(
            self.plate_bed_type(index),
            self.saved_plate_sequence(index),
            &PlateSequences::from_metadata(metadata),
            crate::project::plate_config::own_spiral_mode(metadata),
        )
    }
}

impl PlaterSession {
    /// The 0-based `plate`'s own sequences, as the dialog opens on them (`Plater.cpp:23202-23213`).
    pub fn plate_filament_sequences(&self, plate: usize) -> Result<PlateSequences, SliceError> {
        let item = self
            .plates
            .plates
            .get(plate)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no plate {plate}")))?;
        if let Some(sequences) = &item.sequences {
            return Ok(sequences.clone());
        }
        let metadata = item
            .source
            .and_then(|source| self.project.documents().model_settings.plates.get(source))
            .map_or(&[][..], |settings| &settings.metadata);
        Ok(PlateSequences::from_metadata(metadata))
    }

    /// The dialog's OK (`Plater.cpp:23229-23236`): sets both rows on the plate; an empty row is
    /// Auto. Returns whether the sequences changed, which invalidates the plate's slice
    /// (`Print.cpp:551-553`, `:603-604`). It takes no snapshot.
    pub fn set_plate_filament_sequences(
        &mut self,
        plate: usize,
        sequences: PlateSequences,
    ) -> Result<bool, SliceError> {
        if sequences
            .other_layers
            .iter()
            .any(|range| range.order.is_empty() || range.begin < 1 || range.end < range.begin)
        {
            return Err(SliceError::InvalidInput(
                "a layer range needs its order and layers from 1 up".to_owned(),
            ));
        }
        let old = self.plate_filament_sequences(plate)?;
        // A plate whose sequences are as loaded keeps writing its source keys.
        let changed = sequences != old;
        if changed {
            self.plates.plates[plate].sequences = Some(sequences);
        }
        Ok(changed)
    }
}
