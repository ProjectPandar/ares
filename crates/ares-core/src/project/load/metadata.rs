use std::collections::{BTreeMap, BTreeSet};

use crate::SliceError;

use super::super::{
    domain::PlateMetadata,
    model_settings::{Metadata, ModelSettings},
    plate::PlateJson,
};
use super::volume_metadata;

pub(super) struct MetadataIndex {
    pub plates: Vec<PlateMetadata>,
    pub saved_labels: BTreeMap<(u32, u32), SavedLabel>,
    pub object_settings: BTreeMap<u32, usize>,
}

pub(super) struct SavedLabel {
    pub identify_id: u32,
    pub loaded: bool,
}

pub(super) fn index(settings: &ModelSettings) -> Result<MetadataIndex, SliceError> {
    let mut object_settings = BTreeMap::new();
    for (index, object) in settings.objects.iter().enumerate() {
        if object_settings.insert(object.id, index).is_some() {
            return Err(invalid(format!(
                "model settings repeat object {}",
                object.id
            )));
        }
        for part in &object.parts {
            volume_metadata::validate(part)?;
        }
    }

    let mut plates = Vec::with_capacity(settings.plates.len());
    let mut plate_ids = BTreeSet::new();
    let mut seen_tuples = BTreeSet::new();
    let mut saved_labels = BTreeMap::new();
    for plate in &settings.plates {
        let id = parse_u32(required_value(&plate.metadata, "plater_id")?, "plate ID")?;
        if id == 0 || !plate_ids.insert(id) {
            return Err(invalid(format!("invalid or repeated plate ID {id}")));
        }
        let mut instances = Vec::with_capacity(plate.model_instances.len());
        let mut first_objects = BTreeSet::new();
        for instance in &plate.model_instances {
            let object_id = parse_u32(
                required_value(&instance.metadata, "object_id")?,
                "plate object ID",
            )?;
            let instance_id = parse_u32(
                required_value(&instance.metadata, "instance_id")?,
                "plate instance ID",
            )?;
            let identify_id = parse_u32(
                required_value(&instance.metadata, "identify_id")?,
                "loaded label ID",
            )?;
            // `bbs_3mf.cpp:4986-5004,2466-2499`: the first entry claims the
            // object even with ID zero; only that entry can assign a loaded label.
            // Later entries for the same instance are dropped, as
            // `obj_inst_map.emplace` keeps the first (`:5002`).
            let loaded = first_objects.insert(object_id);
            if !seen_tuples.insert((object_id, instance_id)) {
                continue;
            }
            if identify_id != 0 {
                saved_labels
                    .entry((object_id, instance_id))
                    .or_insert(SavedLabel {
                        identify_id,
                        loaded,
                    });
            }
            instances.push([object_id, instance_id, identify_id]);
        }
        plates.push(PlateMetadata::new(id, instances));
    }
    // Upstream's plate list is indexed sequentially by plate id
    // (`PartPlateList` inserts in id order; the grid position is the list
    // index), regardless of the XML document order.
    plates.sort_by_key(|plate| plate.id());
    Ok(MetadataIndex {
        plates,
        saved_labels,
        object_settings,
    })
}

pub(super) fn validate_plate_document(document: &PlateJson) -> Result<(), SliceError> {
    for object in &document.bbox_objects {
        u32::try_from(object.id)
            .map_err(|_| invalid(format!("plate object ID {} is invalid", object.id)))?;
    }
    Ok(())
}

fn required_value<'a>(entries: &'a [Metadata], key: &str) -> Result<&'a str, SliceError> {
    optional_value(entries, key)?.ok_or_else(|| invalid(format!("missing metadata {key:?}")))
}

fn optional_value<'a>(entries: &'a [Metadata], key: &str) -> Result<Option<&'a str>, SliceError> {
    let mut values = entries
        .iter()
        .filter(|entry| entry.key == key)
        .map(|entry| entry.value.as_str());
    let value = values.next();
    if values.next().is_some() {
        return Err(invalid(format!("repeated metadata {key:?}")));
    }
    Ok(value)
}

fn parse_u32(value: &str, name: &str) -> Result<u32, SliceError> {
    value
        .parse()
        .map_err(|_| invalid(format!("{name} {value:?} is invalid")))
}

fn invalid(reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project metadata: {reason}"))
}
