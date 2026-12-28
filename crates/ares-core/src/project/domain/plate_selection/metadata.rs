use super::Project;

impl Project {
    /// The own `filament_map_mode` and `filament_map` of loaded plate `source` (0-based), as
    /// `PartPlate::config` holds them (`plate_config::own_filament_map`).
    pub(crate) fn plate_filament_map(
        &self,
        source: usize,
    ) -> (Option<crate::options::ProjectFilamentMapMode>, Vec<i32>) {
        self.documents
            .model_settings
            .plates
            .get(source)
            .map_or((None, Vec::new()), |plate| {
                super::super::super::plate_config::own_filament_map(&plate.metadata)
            })
    }

    /// The own `imex_parallel_mode` of loaded plate `source` (0-based), as `PartPlate::config` holds
    /// it (`plate_config::own_imex_mode`).
    pub(crate) fn plate_imex_mode(&self, source: usize) -> Option<&str> {
        self.documents
            .model_settings
            .plates
            .get(source)
            .and_then(|plate| super::super::super::plate_config::own_imex_mode(&plate.metadata))
    }

    /// Whether loaded plate `source` (0-based) is locked (`plate_config::own_locked`).
    pub(crate) fn plate_locked(&self, source: usize) -> bool {
        self.documents
            .model_settings
            .plates
            .get(source)
            .is_some_and(|plate| super::super::super::plate_config::own_locked(&plate.metadata))
    }

    /// The lowest plate id; on a selected view, the selected plate's id.
    pub(crate) fn first_plate_id(&self) -> u32 {
        self.plates
            .iter()
            .map(|plate| plate.id())
            .min()
            .unwrap_or(1)
    }
}
