//! The `Model` part of an undo/redo snapshot: `UndoRedo::StackImpl::take_snapshot` saves the
//! model and the `PartPlateList` (`slic3r/Utils/UndoRedo.cpp:937-981`) and `load_snapshot` puts
//! them back (`:1009-1089`). Plater edits change the objects and, through "Delete All", the
//! per-plate custom G-codes; a slot Add, Delete or Merge also rewrites each plate's records.

use std::collections::BTreeMap;

use super::{Project, ProjectObject};
use crate::project::CustomGCodeInfo;
use crate::project::model_settings::PlateSettings;

pub(crate) struct ModelSnapshot {
    objects: Vec<ProjectObject>,
    plates_custom_gcodes: BTreeMap<i32, CustomGCodeInfo>,
    /// Each `PartPlate` as `PartPlateList::serialize` saves it (`slic3r/GUI/PartPlate.hpp:750-761,
    /// 1127-1132`): its instances and its `m_config` (filament maps and print sequences).
    plates: Vec<PlateSettings>,
}

impl Project {
    pub(crate) fn model_snapshot(&self) -> ModelSnapshot {
        ModelSnapshot {
            objects: self.objects.clone(),
            plates_custom_gcodes: self.plates_custom_gcodes.clone(),
            plates: self.documents.model_settings.plates.clone(),
        }
    }

    pub(crate) fn load_model_snapshot(&mut self, snapshot: &ModelSnapshot) {
        self.objects.clone_from(&snapshot.objects);
        self.plates_custom_gcodes
            .clone_from(&snapshot.plates_custom_gcodes);
        self.documents
            .model_settings
            .plates
            .clone_from(&snapshot.plates);
    }
}
