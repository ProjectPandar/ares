use super::types::BoundedResolvedProjectConfig;
use crate::{OrcaInts, print::nozzle_diameters::NozzleDiameters};

impl BoundedResolvedProjectConfig {
    /// `applied_filament_map` for a step before filament grouping, `views.full` after it.
    pub(crate) fn nozzle_diameters<'a>(
        &'a self,
        filament_map: &'a OrcaInts,
    ) -> NozzleDiameters<'a> {
        NozzleDiameters {
            by_extruder: &self.views.full.project.print.nozzle_diameter,
            filament_map,
            is_bbl: self.is_bbl,
        }
    }

    // Print.cpp:5155–5184: absence of a publication is not a missing filament.
    pub(crate) fn nozzle_config_index(&self, filament: usize) -> usize {
        let Some(assignments) = &self.process_nozzle_assignments else {
            return crate::options::mapped_extruder_id(&self.views.full, filament);
        };
        assignments
            .get(filament)
            .copied()
            .flatten()
            .map_or(0, |nozzle| {
                crate::options::process_nozzle_config_index(&self.views.full, nozzle)
            })
    }

    // Print.cpp:5074-5136: absence of a publication is the identity column.
    pub(crate) fn filament_config_index(&self, filament: usize) -> usize {
        let Some(assignments) = &self.process_nozzle_assignments else {
            return filament;
        };
        assignments
            .get(filament)
            .copied()
            .flatten()
            .map_or(0, |nozzle| {
                crate::options::process_filament_config_index(&self.views.full, nozzle, filament)
            })
    }
}
