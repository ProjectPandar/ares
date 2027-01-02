//! The edited model state a plater session hands to slicing: what the GUI's
//! project export writes for it (`bbs_3mf.cpp:8050-8073` build item
//! transforms, `:7918` plate map). Slicing loads the input and applies these
//! before plate selection.

use std::collections::BTreeMap;

use crate::{ProcessPrintSequence, ProjectBedType, ProjectObject, Transform3d};

/// One plate of an edited plate list, in plate order.
#[derive(Clone, Debug)]
pub(crate) struct EditedPlate {
    /// The loaded plate whose per-plate documents this plate keeps.
    pub(crate) source: Option<usize>,
    /// `PartPlate::get_plate_name` (`m_name`), written as `plater_name` metadata.
    pub(crate) name: String,
    /// `[object_id, instance_id, identify_id]` of each instance on the plate.
    pub(crate) instances: Vec<[u32; 3]>,
    /// The grouping the plate's dialog set, written over the source plate's keys.
    pub(crate) grouping: Option<super::PlateGrouping>,
    /// The filament sequences the plate's dialog set, written over the source plate's keys.
    pub(crate) sequences: Option<super::PlateSequences>,
    /// The plate's own `bed_type` edit: `Some` owns the key, `None` erases it.
    pub(crate) bed_type: Option<ProjectBedType>,
    /// The plate's own `print_sequence` edit: `Some` owns the key, `None` erases it.
    pub(crate) print_sequence: Option<ProcessPrintSequence>,
    /// The plate's own `spiral_mode` edit over the source plate's metadata.
    pub(crate) spiral_mode: Option<bool>,
    /// The plate's own `imex_parallel_mode` edit: `Some(mode)` writes the key, `None` erases it.
    pub(crate) imex_mode: Option<String>,
    /// The plate's own `imex_head_filament_map` edit: `Some(map)` writes the key, `None` erases it.
    pub(crate) imex_head_filament_map: Option<String>,
}

/// An object's instances after "Add instance" / "Remove instance" / "Delete": the loaded
/// instances it keeps, by instance id in order, then `copies` as
/// `([instance id, identify id], transformation)`, in order.
#[derive(Clone, Debug)]
pub(crate) struct InstanceChange {
    pub(crate) object_id: u32,
    pub(crate) kept: Vec<u32>,
    pub(crate) copies: Vec<([u32; 2], Transform3d)>,
}

/// Instance transformations and plate map of an edited project; empty
/// edits leave the loaded project unchanged.
#[derive(Clone, Debug, Default)]
pub struct PlaterEdits {
    /// By `(object_id, instance_id)`.
    pub(crate) transforms: Vec<((u32, u32), Transform3d)>,
    /// The session's instance numbers by `(object_id, instance_id)`.
    pub(crate) labels: Vec<((u32, u32), u32)>,
    pub(crate) plates: Option<Vec<EditedPlate>>,
    /// The object ids in model order, which an arrange sorts (`PartPlate.cpp:8389`).
    pub(crate) object_order: Option<Vec<u32>>,
    /// The volume ids of each object in volume order (`ObjectList::OnDrop`).
    pub(crate) volume_order: Vec<(u32, Vec<u32>)>,
    /// `wipe_tower_x`/`wipe_tower_y` of the project config, one entry per plate.
    pub(crate) wipe_tower: Option<(Vec<f64>, Vec<f64>)>,
    /// The objects whose instances "Add instance" / "Remove instance" changed.
    pub(crate) instances: Vec<InstanceChange>,
    /// The ids of the objects "Delete" removed.
    pub(crate) deleted_objects: Vec<u32>,
    /// The instance `printable` flags by `(object_id, instance_id)`
    /// (`ObjectList::toggle_printable_state`), as the session holds them.
    pub(crate) printable: Vec<((u32, u32), bool)>,
    /// The object-wide `auto_drop` carrier by object id (first instance),
    /// as the session holds it.
    pub(crate) auto_drop: std::collections::BTreeMap<u32, bool>,
    /// Model objects created by a cut, already in their current edited state.
    pub(crate) added_objects: Vec<ProjectObject>,
    /// Current object profiles by model id, including empty profiles after Reset.
    pub(crate) layer_height_profiles: BTreeMap<u32, Vec<f64>>,
    /// Current painted brim ears by model id.
    pub(crate) brim_points: BTreeMap<u32, Vec<crate::brim_ears::BrimPoint>>,
    /// The object tab's config edits by model id; `None` erases the key.
    pub(crate) object_config: BTreeMap<u32, BTreeMap<String, Option<String>>>,
    /// The part tab's config edits by `(object id, volume id)`; `None` erases the key.
    pub(crate) volume_config: BTreeMap<(u32, u32), BTreeMap<String, Option<String>>>,
    /// Height ranges by model id, including an empty list after deleting them all.
    pub(crate) layer_config_ranges: BTreeMap<u32, Vec<crate::LayerConfigRange>>,
    pub(crate) filament: super::FilamentEdits,
    /// The painting of each model part a Color Painting remap changed, by object and part id.
    pub(crate) paint: super::PaintEdits,
    pub(crate) slot_changes: Vec<super::SlotEdit>,
    /// The slot changes the model's and the plates' references went through, which an undo can
    /// take back while `slot_changes` stays.
    pub(crate) slot_remaps: Vec<super::SlotChange>,
    pub(crate) purge_mode: Option<crate::ProjectPrimeVolumeMode>,
    /// `Model::plates_custom_gcodes` after the layer slider's commits
    /// (`Plater.cpp:8195-8215`), by plate index: the session's whole map, which
    /// replaces the loaded project's.
    pub(crate) plate_custom_gcodes: Option<BTreeMap<i32, crate::CustomGCodeInfo>>,
    pub(crate) nozzle_stats: Option<Vec<String>>,
}

impl PlaterEdits {
    pub(crate) const NONE: Self = Self {
        transforms: Vec::new(),
        labels: Vec::new(),
        plates: None,
        object_order: None,
        volume_order: Vec::new(),
        wipe_tower: None,
        instances: Vec::new(),
        deleted_objects: Vec::new(),
        printable: Vec::new(),
        auto_drop: std::collections::BTreeMap::new(),
        added_objects: Vec::new(),
        layer_height_profiles: BTreeMap::new(),
        brim_points: BTreeMap::new(),
        object_config: BTreeMap::new(),
        volume_config: BTreeMap::new(),
        layer_config_ranges: BTreeMap::new(),
        filament: std::collections::BTreeMap::new(),
        paint: std::collections::BTreeMap::new(),
        slot_changes: Vec::new(),
        slot_remaps: Vec::new(),
        purge_mode: None,
        plate_custom_gcodes: None,
        nozzle_stats: None,
    };

    pub(crate) fn transform(&self, object_id: u32, instance_id: u32) -> Option<Transform3d> {
        self.transforms
            .iter()
            .find(|(key, _)| *key == (object_id, instance_id))
            .map(|(_, transform)| *transform)
    }
}
