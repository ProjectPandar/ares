use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Deserialize;

use super::{
    AssemblyError, AssemblyFile, ProjectObject, basename, has_suffix, object, read_stl,
    set_volume_extruder,
};
use crate::{
    OrcaInt,
    options::{ObjectOptionOverrides, RegionOptionOverrides, deserialize_object_model_field},
    project::{
        domain::Point3d,
        layer_config_ranges::{LayerConfigRange, collect_decoded_ranges},
        raw_settings::ProjectSettingsRaw,
    },
};

/// The byte representation of `assemble_plate_info_t` from `Format/AssembleList.hpp`.
#[derive(Debug)]
pub struct AssemblyList {
    pub(super) plates: Vec<Plate>,
}

#[derive(Debug, Default)]
pub(crate) struct AssemblyListArrangement {
    pub(crate) plates: Vec<usize>,
    pub(crate) filament_counts: Vec<usize>,
    pub(crate) allow_rotations: bool,
    pub(crate) align_to_y_axis: Option<bool>,
    pub(crate) allow_multicolor_oneplate: Option<bool>,
}

#[derive(Deserialize)]
struct PlateListWire {
    plates: Vec<Plate>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Plate {
    pub(super) plate_name: String,
    pub(super) objects: Vec<Object>,
    need_arrange: bool,
    #[serde(default)]
    plate_params: BTreeMap<String, String>,
    #[serde(default)]
    assembled_params: Vec<AssembledParams>,
}

#[derive(Debug, Deserialize)]
struct AssembledParams {
    assemble_index: i32,
    #[serde(default)]
    print_params: BTreeMap<String, String>,
    #[serde(default)]
    height_ranges: Vec<HeightRange>,
}

#[derive(Debug, Deserialize)]
struct HeightRange {
    min_z: f32,
    max_z: f32,
    range_params: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Object {
    pub(super) path: String,
    pub(super) count: i32,
    pub(super) filaments: Vec<i32>,
    #[serde(default)]
    pub(super) assemble_index: Vec<i32>,
    #[serde(default)]
    pos_x: Vec<f32>,
    #[serde(default)]
    pos_y: Vec<f32>,
    #[serde(default)]
    pos_z: Vec<f32>,
    #[serde(default)]
    print_params: BTreeMap<String, String>,
    #[serde(default)]
    height_ranges: Vec<HeightRange>,
}

impl AssemblyList {
    pub fn from_json(bytes: &[u8]) -> Result<Self, AssemblyError> {
        let PlateListWire { plates } = serde_json::from_slice(bytes)
            .map_err(|error| AssemblyError::Config(error.to_string()))?;
        let list = Self { plates };
        if !(1..=36).contains(&list.plates.len()) {
            return Err(AssemblyError::Config(format!(
                "invalid plate count {}",
                list.plates.len()
            )));
        }
        for (index, plate) in list.plates.iter().enumerate() {
            if plate.objects.is_empty() {
                return Err(AssemblyError::Config(format!(
                    "invalid object count 0 in plate {}",
                    index + 1
                )));
            }
            for object in &plate.objects {
                object.validate()?;
            }
        }
        Ok(list)
    }

    pub(super) fn arranged_plate_indexes(&self) -> Vec<usize> {
        self.plates
            .iter()
            .enumerate()
            .filter_map(|(index, plate)| plate.need_arrange.then_some(index))
            .collect()
    }

    pub(super) fn filament_counts(&self) -> Vec<usize> {
        self.plates.iter().map(Plate::filament_count).collect()
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.plates
            .iter()
            .flat_map(|plate| plate.objects.iter().map(|object| object.path.as_str()))
    }
}

impl Plate {
    fn filament_count(&self) -> usize {
        self.objects
            .iter()
            .flat_map(|object| object.filaments.iter().copied())
            .collect::<BTreeSet<_>>()
            .len()
    }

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
    fn validate(&self) -> Result<(), AssemblyError> {
        let config = |reason: &str| AssemblyError::Config(format!("object {} {reason}", self.path));
        let count = self.count as usize;
        if self.count <= 0 {
            return Err(config("has an invalid clone count"));
        }
        if self.filaments.is_empty() || self.filaments.iter().any(|&id| id < 0) {
            return Err(config("has an empty filament list or negative filament ID"));
        }
        for (key, len) in [
            ("filaments", self.filaments.len()),
            ("assemble_index", self.assemble_index.len()),
            ("pos_x", self.pos_x.len()),
            ("pos_y", self.pos_y.len()),
            ("pos_z", self.pos_z.len()),
        ] {
            if len > 1 && len != count {
                return Err(config(&format!("has invalid {key} length {len}")));
            }
        }
        if self.pos_x.len() > 1 && (self.pos_y.len() != count || self.pos_z.len() != count) {
            return Err(config(
                "requires full pos_y and pos_z arrays with per-copy pos_x",
            ));
        }
        Ok(())
    }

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

pub(super) fn append_plate_objects(
    objects: &mut Vec<ProjectObject>,
    volume_id: &mut u32,
    files: &HashMap<&str, AssemblyFile<'_>>,
    plate: &Plate,
    plate_index: usize,
) -> Result<(), AssemblyError> {
    let mut groups = BTreeMap::new();
    for (index, entry) in plate.objects.iter().enumerate() {
        let file = *files.get(entry.path.as_str()).ok_or_else(|| {
            AssemblyError::Missing(format!(
                "construct_assemble_list: directory {} not exist in plate {}",
                entry.path,
                plate_index + 1
            ))
        })?;
        if !has_suffix(file.path, "stl") {
            return Err(AssemblyError::Invalid(format!(
                "construct_assemble_list: unsupported file {}, plate index {}, object index {}",
                entry.path,
                plate_index + 1,
                index + 1
            )));
        }
        let stem = basename(file.path).rsplit_once('.').unwrap().0;
        let source = read_stl(file, stem, *volume_id)?;
        let settings = object_settings(&entry.print_params, entry.filaments[0])?;
        let ranges = decode_height_ranges(&entry.height_ranges)?;
        for copy in 0..entry.count as usize {
            let mut volume = source.clone();
            volume.id = *volume_id;
            let [x, y, z] = entry.translation(copy);
            volume.transform = volume.transform.pretranslated(Point3d::new(x, y, z));
            volume.set_mesh_preparation(
                Point3d::new(0.0, 0.0, 0.0),
                volume.transform,
                *volume_id as i32,
            );
            *volume_id += 1;
            volume.name = format!("{stem}_{}", copy + 1);
            let group = repeat(&entry.assemble_index, copy).unwrap_or(0);
            let filament = repeat(&entry.filaments, copy).unwrap();
            let extruder = if copy == 0 {
                settings.1.extruder.unwrap_or(OrcaInt(filament)).0
            } else {
                filament
            };
            if group > 0 {
                set_volume_extruder(&mut volume, extruder);
            }
            if group > 0
                && let Some(&target) = groups.get(&group)
            {
                let target: &mut ProjectObject = &mut objects[target];
                target.volumes.push(volume);
                continue;
            }
            let name = if group > 0 {
                groups.insert(group, objects.len());
                format!("assemble_{group}")
            } else {
                volume.name.clone()
            };
            let mut settings = settings.clone();
            // OrcaSlicer.cpp:1019–1032 overwrites the inherited filament on clones.
            if copy != 0 {
                settings.1.extruder = Some(OrcaInt(filament));
            }
            let mut object = object(objects.len() as u32 + 1, name, vec![volume], settings);
            if group <= 0 {
                object.set_layer_config_ranges(ranges.clone());
            }
            objects.push(object);
        }
    }
    for params in &plate.assembled_params {
        // Native retains the first record for each index (AssembleList.cpp:197).
        if let Some(target) = groups.remove(&params.assemble_index) {
            let object = &mut objects[target];
            apply_print_params(
                &params.print_params,
                &mut object.object_overrides,
                &mut object.region_overrides,
            )?;
            object.set_layer_config_ranges(decode_height_ranges(&params.height_ranges)?);
        }
    }
    Ok(())
}

fn decode_height_ranges(source: &[HeightRange]) -> Result<Vec<LayerConfigRange>, AssemblyError> {
    collect_decoded_ranges(source.iter().map(|range| {
        LayerConfigRange::decode(
            f64::from(range.min_z),
            f64::from(range.max_z),
            range
                .range_params
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        )
    }))
    .map_err(|error| AssemblyError::Data(error.to_string()))
}

fn repeat(values: &[i32], copy: usize) -> Option<i32> {
    values.get(copy).or_else(|| values.first()).copied()
}

fn object_settings(
    params: &BTreeMap<String, String>,
    filament: i32,
) -> Result<(ObjectOptionOverrides, RegionOptionOverrides), AssemblyError> {
    let mut overrides = ObjectOptionOverrides::default();
    let mut region = RegionOptionOverrides {
        extruder: Some(OrcaInt(filament)),
        ..Default::default()
    };
    apply_print_params(params, &mut overrides, &mut region)?;
    Ok((overrides, region))
}

fn apply_print_params(
    params: &BTreeMap<String, String>,
    object: &mut ObjectOptionOverrides,
    region: &mut RegionOptionOverrides,
) -> Result<(), AssemblyError> {
    for (key, value) in params {
        deserialize_object_model_field(key.clone(), value.clone(), object, region)
            .map_err(|error| AssemblyError::Data(error.to_string()))?;
    }
    Ok(())
}
