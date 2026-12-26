use std::collections::BTreeMap;

use super::AssemblyError;
use crate::project::raw_settings::ProjectSettingsRaw;

mod append;
mod parse;
pub(super) use append::{AppendTargets, append_plate_objects};

/// The byte representation of `assemble_plate_info_t` from `Format/AssembleList.hpp`.
#[derive(Debug)]
pub struct AssemblyList {
    pub(super) plates: Vec<Plate>,
}

#[derive(Debug, Default)]
pub(crate) struct AssemblyListPlacement {
    pub(crate) arranged: Vec<usize>,
    pub(crate) filament_counts: Vec<usize>,
}

#[derive(Debug)]
pub(super) struct Plate {
    pub(super) plate_name: String,
    pub(super) objects: Vec<Object>,
    need_arrange: bool,
    plate_params: BTreeMap<String, String>,
    assembled_params: Vec<AssembledParams>,
}

#[derive(Debug)]
struct AssembledParams {
    assemble_index: i32,
    print_params: BTreeMap<String, String>,
    height_ranges: Vec<HeightRange>,
}

#[derive(Debug)]
struct HeightRange {
    min_z: f32,
    max_z: f32,
    range_params: BTreeMap<String, String>,
}

#[derive(Debug)]
pub(super) struct Object {
    pub(super) path: String,
    pub(super) count: i32,
    pub(super) filaments: Vec<i32>,
    pub(super) assemble_index: Vec<i32>,
    pos_x: Vec<f32>,
    pos_y: Vec<f32>,
    pos_z: Vec<f32>,
    print_params: BTreeMap<String, String>,
    height_ranges: Vec<HeightRange>,
}

impl AssemblyList {
    pub fn from_json(bytes: &[u8]) -> Result<Self, AssemblyError> {
        Self::from_json_named(bytes, "")
    }

    pub fn from_json_named(bytes: &[u8], config_file: &str) -> Result<Self, AssemblyError> {
        Ok(Self {
            plates: parse::parse_named(bytes, config_file)?,
        })
    }

    pub(super) fn arranged_plate_indexes(&self) -> Vec<usize> {
        self.plates
            .iter()
            .enumerate()
            .filter_map(|(index, plate)| plate.need_arrange.then_some(index))
            .collect()
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.plates
            .iter()
            .flat_map(|plate| plate.objects.iter().map(|object| object.path.as_str()))
    }
}

impl Plate {
    pub(super) fn decode_plate_params(&self) -> Result<ProjectSettingsRaw, AssemblyError> {
        use crate::options::{json_deserialize, registry::option_definition};

        let mut raw = ProjectSettingsRaw::default();
        for (key, value) in &self.plate_params {
            let (mut key, mut value) = (key.clone(), value.clone());
            crate::options::legacy::handle_legacy_scalar(&mut key, &mut value);
            let Some(definition) = option_definition(&key) else {
                continue;
            };
            let value = json_deserialize::decode(definition.kind, &value).map_err(|error| {
                AssemblyError::Config(format!("invalid plate option {key}: {error}"))
            })?;
            raw.insert(key, value);
        }
        Ok(raw)
    }
}

impl Object {
    pub(super) fn translation(&self, copy: usize) -> [f64; 3] {
        let translation = |index| {
            [&self.pos_x, &self.pos_y, &self.pos_z]
                .map(|values| values.get(index).copied().unwrap_or(0.0) as f64)
        };
        let first = translation(0);
        if copy == 0 {
            first
        } else {
            let next = translation(if copy < self.pos_x.len() { copy } else { 0 });
            std::array::from_fn(|axis| first[axis] + next[axis])
        }
    }
}
