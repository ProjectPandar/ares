use super::super::Project;
use crate::SliceError;

impl Project {
    pub(crate) fn resolve_cli_plate_selection(
        &self,
        selection: Option<i32>,
        fallback: Option<u32>,
    ) -> Result<Option<u32>, SliceError> {
        let Some(selection) = selection else {
            return Ok(fallback);
        };
        let bbl_family = self.documents().bbl_family_3mf;
        let selected = self.validate_plate_selection(selection, bbl_family)?;
        Ok((selection > 0 && bbl_family).then_some(selected))
    }
}
