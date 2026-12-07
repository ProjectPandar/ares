use crate::{Project, SliceError, plater::transformation::scale_volume};

impl Project {
    pub(crate) fn scale_cli_saved_plate(
        &mut self,
        plate: u32,
        ratio: f64,
    ) -> Result<(), SliceError> {
        if !self.documents().bbl_family_3mf {
            return Err(SliceError::InvalidInput(
                "--scale requires a saved OrcaSlicer or Bambu Studio project".to_owned(),
            ));
        }
        // OrcaSlicer.cpp:5143 narrows the parsed scalar before the check and the transform.
        let ratio = ratio as f32;
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(SliceError::InvalidInput(
                "--scale requires a finite positive factor".to_owned(),
            ));
        }
        self.prepare_import_scope(Some(plate));
        for volume in self
            .objects
            .iter_mut()
            .flat_map(|object| &mut object.volumes)
        {
            volume.transform = scale_volume(volume.transform, f64::from(ratio));
        }
        Ok(())
    }
}
