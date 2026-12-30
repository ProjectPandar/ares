use super::PlaterSession;
use crate::project_slice::center_of_mass::CenterOfMassMarkers;

impl PlaterSession {
    /// Prepare-view center-of-mass markers for the open session: the session's
    /// plate membership (`PlateList`) and the selected filament densities with
    /// their edits (`GLCanvas3D.cpp:1041-1158`). The cache lives on the session
    /// across drag steps.
    pub fn center_of_mass_markers(
        &mut self,
        filament_densities: &[f64],
        dragging: bool,
    ) -> Result<CenterOfMassMarkers, crate::SliceError> {
        let plates: Vec<Vec<(usize, usize)>> = self
            .plates
            .plates
            .iter()
            .map(|plate| plate.instances.iter().copied().collect())
            .collect();
        let project = &self.project;
        self.center_of_mass
            .model_markers(project, filament_densities, &plates, dragging)
    }
}
