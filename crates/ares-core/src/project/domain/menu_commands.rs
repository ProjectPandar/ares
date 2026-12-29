//! Plater menu model edits: object/part/plate rename and cut-info invalidation
//! (`GUI_ObjectList.cpp:1200-1290, 3719-3748`; `Plater.cpp:24054-24073`;
//! `Model.cpp:2115-2120`).

use super::{PlateMetadata, Project};
use crate::project::model_settings::{Metadata, PlateSettings};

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

    /// `Plater::rename_plate` (`Plater.cpp:24054-24073`): sets the plate's
    /// `plater_name` metadata; false for a missing plate or the same name.
    pub(crate) fn set_plate_name(&mut self, index: usize, name: &str) -> bool {
        let Some(plate_id) = self.plates.get(index).map(PlateMetadata::id) else {
            return false;
        };
        if self.plate_name(index) == name {
            return false;
        }
        let records = &mut self.documents.model_settings.plates;
        let position = records
            .iter()
            .position(|record| record_plate_id(record) == Some(plate_id))
            .or_else(|| (index < records.len()).then_some(index));
        if let Some(record) = position.map(|position| &mut records[position]) {
            if let Some(item) = record
                .metadata
                .iter_mut()
                .rfind(|item| item.key == "plater_name")
            {
                item.value = name.to_owned();
            } else {
                record.metadata.push(Metadata {
                    key: "plater_name".to_owned(),
                    value: name.to_owned(),
                });
            }
            return true;
        }
        records.push(PlateSettings {
            metadata: vec![
                Metadata {
                    key: "plater_id".to_owned(),
                    value: plate_id.to_string(),
                },
                Metadata {
                    key: "plater_name".to_owned(),
                    value: name.to_owned(),
                },
            ],
            model_instances: Vec::new(),
        });
        true
    }

    /// `ModelObject::invalidate_cut` (`Model.cpp:2115-2120`) for every object
    /// sharing the selected object's cut identity (`GUI_ObjectList.cpp:3734-3746`).
    /// Returns false when the object is missing or has no valid cut info.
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

    /// Sets one volume's name (`update_name_in_model`, `GUI_ObjectList.cpp:1273-1275`).
    pub(crate) fn set_volume_name(&mut self, object: usize, volume: usize, name: String) {
        self.objects[object].volumes[volume].name = name;
    }
}

fn record_plate_id(record: &PlateSettings) -> Option<u32> {
    record
        .metadata
        .iter()
        .find(|item| item.key == "plater_id")
        .and_then(|item| item.value.trim().parse().ok())
}
