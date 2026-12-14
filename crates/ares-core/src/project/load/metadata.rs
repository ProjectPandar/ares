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
    for plate in &settings.plates {
        let id = parse_u32(required_value(&plate.metadata, "plater_id")?, "plate ID")?;
        if id == 0 || !plate_ids.insert(id) {
            return Err(invalid(format!("invalid or repeated plate ID {id}")));
        }
        let mut instances = Vec::with_capacity(plate.model_instances.len());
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
            instances.push([object_id, instance_id, identify_id]);
        }
        plates.push(PlateMetadata::new(id, instances));
    }
    // Upstream's plate list is indexed sequentially by plate id
    // (`PartPlateList` inserts in id order; the grid position is the list
    // index), regardless of the XML document order.
    plates.sort_by_key(|plate| plate.id());
    Ok(MetadataIndex {
        saved_labels: index_labels(&plates),
        plates,
        object_settings,
    })
}

fn index_labels(plates: &[PlateMetadata]) -> BTreeMap<(u32, u32), SavedLabel> {
    let mut labels = BTreeMap::new();
    for plate in plates {
        // bbs_3mf.hpp:100, bbs_3mf.cpp:5002: the first record claims the object
        // on this plate, including a zero label or a stale instance index.
        let mut by_object = BTreeMap::new();
        for &[object, instance, identify_id] in plate.instances() {
            by_object.entry(object).or_insert((instance, identify_id));
            if identify_id != 0 {
                labels.entry((object, instance)).or_insert(SavedLabel {
                    identify_id,
                    loaded: false,
                });
            }
        }
        // Assembly looks up only real build instances (:2466–2499). Plate
        // selection still needs the object's record regardless of index (:2216).
        for (object, (instance, identify_id)) in by_object {
            let key = (object, instance);
            if identify_id == 0 {
                labels.remove(&key);
            } else {
                labels.insert(
                    key,
                    SavedLabel {
                        identify_id,
                        loaded: true,
                    },
                );
            }
        }
    }
    labels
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
