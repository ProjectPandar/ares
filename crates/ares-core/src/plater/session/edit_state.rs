use super::PlaterSession;
use crate::plater::edits::{EditedPlate, PlaterEdits};

impl PlaterSession {
    /// The edits slicing applies to the loaded input.
    pub fn edits(&self) -> PlaterEdits {
        let mut transforms = Vec::new();
        for object in self.project.objects() {
            for instance in object.instances() {
                transforms.push(((object.id(), instance.instance_id()), instance.transform()));
            }
        }
        let labels = self
            .project
            .objects()
            .iter()
            .flat_map(|object| {
                object.instances().iter().map(move |instance| {
                    (
                        (object.id(), instance.instance_id()),
                        instance.identify_id(),
                    )
                })
            })
            .collect();
        let plates = self
            .plates
            .plates
            .iter()
            .map(|plate| EditedPlate {
                source: plate.source,
                name: plate.name.clone(),
                grouping: plate.grouping.clone(),
                sequences: plate.sequences.clone(),
                bed_type: plate.bed_type,
                print_sequence: plate.print_sequence,
                spiral_mode: plate.spiral_mode,
                imex_mode: plate.imex_mode.clone(),
                imex_head_filament_map: plate.imex_head_filament_map.clone(),
                instances: plate
                    .instances
                    .iter()
                    // A pair whose instance is gone is written with its object, its index and
                    // `identify_id` 0 (`bbs_3mf.cpp:8580-8600`): it still lists the object on the
                    // plate (`:2215-2221`) while naming no instance.
                    .filter_map(|&(object, instance)| {
                        let item = &self.project.objects()[object];
                        match item.instances().get(instance) {
                            Some(placed) => self.edited_plate_identity(placed),
                            None => Some([item.id(), instance as u32, 0]),
                        }
                    })
                    .collect(),
            })
            .collect();
        PlaterEdits {
            transforms,
            labels,
            plates: Some(plates),
            object_order: Some(
                self.project
                    .objects()
                    .iter()
                    .map(|object| object.id())
                    .collect(),
            ),
            volume_order: self
                .project
                .objects()
                .iter()
                .map(|object| {
                    (
                        object.id(),
                        object.volumes().iter().map(|v| v.id()).collect(),
                    )
                })
                .collect(),
            wipe_tower: self.wipe_tower.clone(),
            instances: self.instance_changes(),
            deleted_objects: self.deleted_objects(),
            printable: self
                .project
                .objects()
                .iter()
                .flat_map(|object| {
                    object.instances().iter().map(move |instance| {
                        ((object.id(), instance.instance_id()), instance.printable())
                    })
                })
                .collect(),
            auto_drop: self
                .project
                .objects()
                .iter()
                .map(|object| {
                    (
                        object.id(),
                        object
                            .instances()
                            .first()
                            .is_none_or(crate::ProjectInstance::auto_drop),
                    )
                })
                .collect(),
            added_objects: self
                .project
                .objects()
                .iter()
                .filter(|object| {
                    !self.loaded_instances.contains_key(&object.id())
                        || self.split_objects.contains(&object.id())
                })
                .cloned()
                .collect(),
            layer_height_profiles: self.layer_height_profiles(),
            brim_points: self
                .project
                .objects()
                .iter()
                .enumerate()
                .map(|(index, object)| {
                    (object.id(), self.project.object_brim_points(index).to_vec())
                })
                .collect(),
            object_config: self
                .project
                .objects()
                .iter()
                .filter(|object| !object.config_edits.is_empty())
                .map(|object| (object.id(), object.config_edits.clone()))
                .collect(),
            volume_config: self
                .project
                .objects()
                .iter()
                .flat_map(|object| {
                    object
                        .volumes()
                        .iter()
                        .filter(|volume| !volume.config_edits.is_empty())
                        .map(move |volume| {
                            ((object.id(), volume.id()), volume.config_edits.clone())
                        })
                })
                .collect(),
            layer_config_ranges: self
                .project
                .objects()
                .iter()
                .map(|object| (object.id(), object.layer_config_ranges().to_vec()))
                .collect(),
            filament: self.filament_edits.clone(),
            paint: self.paint_edits.clone(),
            slot_changes: self.slot_changes.clone(),
            slot_remaps: self.slot_remaps.clone(),
            purge_mode: self.purge_mode,
            plate_custom_gcodes: Some(self.project.plates_custom_gcodes().clone()),
            nozzle_stats: self
                .nozzle_stats
                .as_ref()
                .map(super::super::nozzle_stats::NozzleStats::wire),
        }
    }
}
