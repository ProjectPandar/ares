//! Plater holds the `Model::read_from_archive` result rather than reopening a project.

use super::PlaterSession;
use crate::{ThreeMfImport, ThreeMfImportDecision, ThreeMfImportInfo, project_slice::bed_center};

impl PlaterSession {
    pub fn from_import(mut imported: ThreeMfImport) -> Self {
        if imported.info.effective_strategy == ThreeMfImportDecision::Geometry {
            // Plater.cpp:9998–9999, 10011–10015: ground and center single-file
            // geometry on the current bed after the config-load decision.
            let project = &mut imported.model;
            let center = bed_center(&project.settings().printer.remaining.printable_area);
            project.ensure_import_objects_on_bed();
            project.center_instances_around_point(center);
        }
        imported.model.initialize_import_plate();
        let mut session = Self::with_project(Vec::new(), imported.model);
        session.import_info = Some(imported.info);
        session
    }

    pub fn current_profiles(
        &self,
        overrides: &crate::ConfigOverrides,
    ) -> Result<crate::ParsedPresetBundle, crate::SliceError> {
        let (project, _) = self.project.prepare_import_slice(overrides)?;
        Ok(crate::profiles::project_profile_bundle(&project))
    }

    pub fn import_info(&self) -> Option<&ThreeMfImportInfo> {
        self.import_info.as_ref()
    }

    pub(super) fn edited_plate_identity(
        &self,
        instance: &crate::ProjectInstance,
    ) -> Option<[u32; 3]> {
        // PartPlateList::reload_all_objects adds live instances without saved identify IDs
        // (PartPlate.cpp:7490–7515). Preserve the saved label when there is one.
        let label = instance
            .saved_identify_id()
            .or_else(|| self.import_info.as_ref().map(|_| instance.labeled_id()))?;
        Some([instance.object_id(), instance.instance_id(), label])
    }

    pub(in crate::plater) fn imported_model(
        &self,
    ) -> Option<(&crate::Project, crate::ThreeMfImportDecision)> {
        self.import_info
            .as_ref()
            .map(|info| (&self.project, info.effective_strategy))
    }
}
