use crate::{
    CliSavedProjectTransform, Project, SliceError,
    plater::transformation::{scale_volume, volume_rotation_delta},
};

impl Project {
    pub(crate) fn apply_cli_saved_transform(
        &mut self,
        plate: u32,
        transform: CliSavedProjectTransform,
    ) -> Result<(), SliceError> {
        use CliSavedProjectTransform::{RotateX, RotateY, RotateZ, Scale};
        if !self.documents().bbl_family_3mf {
            let option = if matches!(transform, Scale(_)) {
                "--scale"
            } else {
                "rotation"
            };
            return Err(SliceError::InvalidInput(format!(
                "{option} requires a saved OrcaSlicer or Bambu Studio project"
            )));
        }
        self.prepare_import_scope(Some(plate));
        let (axis, degrees) = match transform {
            Scale(ratio) => return self.scale_cli_volumes(ratio),
            RotateX(degrees) => (0, degrees),
            RotateY(degrees) => (1, degrees),
            RotateZ(degrees) => (2, degrees),
        };
        // Geometry.hpp:312–316 takes the parsed double without scale's float narrowing.
        let radians = std::f64::consts::PI * degrees / 180.0;
        if !radians.is_finite() {
            return Err(SliceError::InvalidInput(
                "rotation requires a finite angle".into(),
            ));
        }
        let delta = volume_rotation_delta(axis, radians);
        for object in &mut self.objects {
            object.rotate_volumes_and_recenter(delta);
        }
        Ok(())
    }

    fn scale_cli_volumes(&mut self, ratio: f64) -> Result<(), SliceError> {
        // OrcaSlicer.cpp:5143 narrows the parsed scalar before the check and the transform.
        let ratio = ratio as f32;
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(SliceError::InvalidInput(
                "--scale requires a finite positive factor".to_owned(),
            ));
        }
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
