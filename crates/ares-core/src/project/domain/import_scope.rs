//! Selected importer object membership (`bbs_3mf.cpp:2202-2221`).
use super::{PlateMetadata, Project, ProjectObject};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ImportScope {
    All,
    Plate(u32),
    /// The archive has no plate data (`m_plater_data`, filled at `bbs_3mf.cpp:4969`), so the
    /// importer loads every object unscoped and model actions keep their result.
    Unplated,
}

impl PlateMetadata {
    // Only the object ID selects geometry. A stale instance index skips label
    // assignment later (bbs_3mf.cpp:2216,2466–2499).
    pub(super) fn lists_object(&self, id: u32) -> bool {
        self.instances().iter().any(|record| record[0] == id)
    }
}

impl Project {
    pub(super) fn selected_import_objects(&self, selected: &PlateMetadata) -> Vec<ProjectObject> {
        if self.import_scope == ImportScope::Plate(selected.id()) {
            return self.objects.clone();
        }
        let mut objects = self
            .objects
            .iter()
            .filter(|object| selected.lists_object(object.id()))
            .cloned()
            .collect::<Vec<_>>();
        if self.import_scope == ImportScope::Unplated {
            return objects;
        }
        for object in &mut objects {
            object.instances.clone_from(&object.import_instances);
        }
        super::materialize_meshes(&mut objects);
        super::normalize_volume_offsets(&mut objects);
        objects
    }

    /// Scope the loaded model before profile placement; retain full grid metadata.
    pub(crate) fn prepare_import_scope(&mut self, plate: Option<u32>) {
        // Invalid plate errors stay at the existing final selection boundary;
        // do not move them ahead of profile/config validation.
        if self.import_scope == ImportScope::Unplated {
            return;
        }
        let Some(selected) = plate.and_then(|id| self.plates.iter().find(|p| p.id() == id)) else {
            return;
        };
        let id = selected.id();
        if self.import_scope != ImportScope::Plate(id) {
            let skipped = || {
                self.objects
                    .iter()
                    .filter(|object| !selected.lists_object(object.id()))
            };
            self.import_skipped_ids += skipped()
                .map(|object| match object.import_instances.len() {
                    0 => 0,
                    count => 3 + count as u32,
                })
                .sum::<u32>();
            let skipped_volumes: usize = skipped().map(|object| object.volumes.len()).sum();
            // `bbs_3mf.cpp:2216-2222`: objects outside the selected plate construct their
            // ModelObject and ModelInstance but skip ModelVolume construction (14 IDs/volume).
            self.cli_loaded_object_id = self.cli_loaded_object_id.saturating_sub(
                super::object_id::ObjectIdCounter::volume_ids(skipped_volumes),
            );
        }
        self.objects = self.selected_import_objects(selected);
        self.import_scope = ImportScope::Plate(id);
    }
}
