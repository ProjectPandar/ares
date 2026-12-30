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
        let plates = &self.plates.plates;
        let project = &self.project;
        let plate_of = |object: usize, instance: usize| {
            plates
                .iter()
                .position(|plate| plate.instances.contains(&(object, instance)))
        };
        self.center_of_mass
            .model_markers(project, filament_densities, plate_of, dragging)
    }
}
