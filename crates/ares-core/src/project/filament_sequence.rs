use std::collections::BTreeMap;

use crate::SliceError;
use crate::nlohmann_json::{Value, parse_stream};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FilamentSequences(pub BTreeMap<PlateId, PlateFilamentSequence>);

impl FilamentSequences {
    /// `Format/bbs_3mf.cpp:3500-3555` (`_extract_filament_sequence_from_archive`):
    /// empty, malformed, or type-invalid `Metadata/filament_sequence.json` entries
    /// are caught non-fatally; plates parsed before a throwing entry are kept.
    pub(crate) fn read(
        bytes: &[u8],
        plate_ids: impl Iterator<Item = u32>,
    ) -> Result<Self, SliceError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let Ok(document) = parse_stream(bytes) else {
            return Ok(Self::default());
        };
        let mut sequences = BTreeMap::new();
        for id in plate_ids {
            let key = format!("plate_{id}");
            let Some(plate) = document.get(&key).and_then(Value::as_object) else {
                continue;
            };
            let filament = plate
                .get("filament_sequence")
                .or_else(|| plate.get("sequence"));
            let nozzle = plate.get("nozzle_sequence");
            let (Some(filament), Some(nozzle)) = (filament, nozzle) else {
                continue;
            };
            if filament.as_array().is_none() || nozzle.as_array().is_none() {
                continue;
            }
            let parse = || -> Option<PlateFilamentSequence> {
                let sequence = unsigned_array(filament)?
                    .into_iter()
                    .map(|id| id.saturating_sub(1))
                    .collect();
                let nozzle_sequence = unsigned_array(nozzle)?;
                let optimal_assignment = match plate.get("optimal_assignment") {
                    Some(value) if value.as_array().is_some() => signed_array(value)?,
                    _ => Vec::new(),
                };
                Some(PlateFilamentSequence {
                    sequence,
                    nozzle_sequence,
                    optimal_assignment,
                })
            };
            let Some(sequence) = parse() else {
                break;
            };
            sequences.insert(PlateId::new(id), sequence);
        }
        Ok(Self(sequences))
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct PlateId(u32);

impl PlateId {
    pub(crate) const fn new(id: u32) -> Self {
        Self(id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlateFilamentSequence {
    pub sequence: Vec<u32>,
    pub nozzle_sequence: Vec<u32>,
    pub optimal_assignment: Vec<i32>,
}

fn unsigned_array(value: &Value) -> Option<Vec<u32>> {
    value
        .as_array()?
        .iter()
        .map(|item| match item {
            Value::UInt(number) => u32::try_from(*number).ok(),
            Value::Int(number) => u32::try_from(*number).ok(),
            _ => None,
        })
        .collect()
}

fn signed_array(value: &Value) -> Option<Vec<i32>> {
    value
        .as_array()?
        .iter()
        .map(|item| match item {
            Value::UInt(number) => i32::try_from(*number).ok(),
            Value::Int(number) => i32::try_from(*number).ok(),
            _ => None,
        })
        .collect()
}
