use super::Towers;
use crate::SliceError;

impl Towers<'_> {
    pub(in crate::plater) fn contains_any_totally(
        &self,
        index: usize,
        object_index: usize,
    ) -> Result<bool, SliceError> {
        if object_index == 0 && self.project.cli_assembled_plate_contained(index) {
            return Ok(true);
        }
        self.plates.contains_any_totally(
            index,
            object_index,
            (self.project, self.config, self.zones),
        )
    }

    pub(in crate::plater) fn contains_totally(
        &self,
        index: usize,
        key: crate::plater::plate_list::InstanceKey,
    ) -> Result<bool, SliceError> {
        if key.0 == 0 && self.project.cli_assembled_plate_contained(index) {
            return Ok(true);
        }
        self.plates
            .contains_totally(index, key, (self.project, self.config, self.zones))
    }
}
