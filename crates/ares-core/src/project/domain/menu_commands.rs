//! Plater menu model edits: object/part/plate rename and cut-info invalidation
//! (`GUI_ObjectList.cpp:1200-1290, 3719-3748`; `Plater.cpp:24054-24073`;
//! `Model.cpp:2115-2120`).

use std::collections::BTreeSet;

use super::Project;
use crate::project::model_settings::PlateSettings;
use crate::project::raw_settings::RawConfigValue;
use crate::{ConfigOverrides, OptionValueKind, ProjectSettings};

impl Project {
    /// The saved `plater_name` metadata of the plate at `index` (falling back to
    /// an empty name), matched by its 1-based `plater_id` like `current_plate_name`.
    pub fn plate_name(&self, index: usize) -> &str {
        let Some(plate) = self.plates.get(index) else {
            return "";
        };
        let target_id = plate.id();
        let records = &self.documents.model_settings.plates;
        let record = records
            .iter()
            .find(|record| record_plate_id(record) == Some(target_id))
            .or_else(|| records.get(index));
        record
            .and_then(|record| {
                record
                    .metadata
                    .iter()
                    .rfind(|item| item.key == "plater_name")
            })
            .map_or("", |item| item.value.as_str())
    }

    /// The plate's own `bed_type` metadata (`PartPlate::get_bed_type`), else None.
    pub fn plate_bed_type(&self, index: usize) -> Option<&'static str> {
        let plate = self.plates.get(index)?;
        let target_id = plate.id();
        let records = &self.documents.model_settings.plates;
        let record = records
            .iter()
            .find(|record| record_plate_id(record) == Some(target_id))
            .or_else(|| records.get(index))?;
        record
            .metadata
            .iter()
            .rfind(|item| item.key == "bed_type")
            .and_then(|item| crate::project::plate_config::parse_bed_type(&item.value))
            .map(crate::ProjectBedType::as_str)
    }

    /// `ModelObject::invalidate_cut` (`Model.cpp:2115-2120`) for every object
    /// sharing the selected object's cut identity (`CutObjectBase::is_equal`,
    /// `ObjectID.hpp:193`: id, check_sum and connectors_cnt;
    /// `GUI_ObjectList.cpp:3734-3746`). Returns false when the object is missing
    /// or has no valid cut info.
    pub(crate) fn invalidate_cut(&mut self, object: usize) -> bool {
        let Some(identity) = self
            .objects
            .get(object)
            .and_then(|object| object.cut_identity)
        else {
            return false;
        };
        for item in self
            .objects
            .iter_mut()
            .filter(|item| item.cut_identity == Some(identity))
        {
            item.cut_identity = None;
            item.volumes
                .iter_mut()
                .for_each(|volume| volume.cut_connector = None);
        }
        true
    }
}

impl Project {
    /// Removes every connector volume of the cut objects sharing `object`'s cut id
    /// (`ObjectList::delete_all_connectors_for_object`, `GUI_ObjectList.cpp:3759-3794`).
    /// Returns the indices of objects left without a solid volume, highest first.
    pub(crate) fn delete_all_connectors(&mut self, object: usize) -> Option<Vec<usize>> {
        let identity = self.objects.get(object)?.cut_identity?;
        let mut empty = Vec::new();
        for (index, item) in self.objects.iter_mut().enumerate() {
            if item.cut_identity != Some(identity) {
                continue;
            }
            item.volumes.retain(|volume| !volume.is_cut_connector());
            let has_solid = item
                .volumes
                .iter()
                .any(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart);
            if item.volumes.is_empty() || !has_solid {
                empty.push(index);
                continue;
            }
            item.ensure_on_bed_allow_negative_z();
            item.import_instances = item.instances.clone();
            for volume in &mut item.volumes {
                volume.reset_live_mesh_preparation();
            }
        }
        empty.reverse();
        Some(empty)
    }
}

fn record_plate_id(record: &PlateSettings) -> Option<u32> {
    record
        .metadata
        .iter()
        .find(|item| item.key == "plater_id")
        .and_then(|item| item.value.trim().parse().ok())
}

/// `uses_plate_name` (`PartPlate.cpp:4372-4382`): a string/strings template
/// other than `filename_format` mentions `plate_name`; `filename_format` is
/// rendered from the current name at export and never invalidates G-code.
pub(crate) fn uses_plate_name(settings: &ProjectSettings, overrides: &ConfigOverrides) -> bool {
    let template_key = |key: &str| {
        key != "filename_format"
            && crate::options::registry::option_definition(key).is_some_and(|definition| {
                matches!(
                    definition.kind,
                    OptionValueKind::String | OptionValueKind::Strings
                )
            })
    };
    let overridden: BTreeSet<&str> = overrides
        .raw_entries()
        .map(|(key, _)| key.as_str())
        .collect();
    let base = crate::options::collect_config_entries_tolerant(settings).unwrap_or_default();
    if base.iter().any(|entry| {
        !overridden.contains(entry.key.as_str())
            && template_key(&entry.key)
            && entry.token.contains("plate_name")
    }) {
        return true;
    }
    overrides
        .raw_entries()
        .any(|(key, value)| template_key(key) && raw_mentions_plate_name(&value))
}

fn raw_mentions_plate_name(value: &RawConfigValue) -> bool {
    match value {
        RawConfigValue::Text(text) => text.contains("plate_name"),
        RawConfigValue::List(values) => values.iter().any(raw_mentions_plate_name),
        _ => false,
    }
}
