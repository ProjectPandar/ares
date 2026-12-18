mod convert_unit;

use crate::{
    CliSavedProjectTransform, GroundFace, Project, SliceError,
    plater::{
        apply_ground_face_project,
        transformation::{scale_volume, volume_rotation_delta},
    },
};

impl Project {
    pub(crate) fn apply_cli_saved_transforms(
        &mut self,
        plate: Option<u32>,
        transforms: &[CliSavedProjectTransform],
    ) -> Result<(), SliceError> {
        use CliSavedProjectTransform::{ConvertUnit, Ground, RotateX, RotateY, RotateZ, Scale};
        if !self.documents().bbl_family_3mf {
            let option = match transforms {
                [Scale(_)] => "--scale",
                [RotateX(_) | RotateY(_) | RotateZ(_)] => "rotation",
                [Ground(_)] => "ground-face selection",
                [ConvertUnit] => "--convert-unit",
                _ => "saved volume transforms",
            };
            return Err(SliceError::InvalidInput(format!(
                "{option} requires a saved OrcaSlicer or Bambu Studio project"
            )));
        }
        self.prepare_import_scope(plate);
        for &transform in transforms {
            match transform {
                Scale(ratio) => self.scale_cli_volumes(ratio)?,
                RotateX(degrees) => self.rotate_cli_volumes(0, degrees)?,
                RotateY(degrees) => self.rotate_cli_volumes(1, degrees)?,
                RotateZ(degrees) => self.rotate_cli_volumes(2, degrees)?,
                Ground(selection) => self.apply_cli_ground_face(selection)?,
                ConvertUnit => self.convert_cli_saved_units(),
            }
        }
        Ok(())
    }

    fn apply_cli_ground_face(&mut self, selection: GroundFace) -> Result<(), SliceError> {
        self.add_default_instances();
        let outcome = apply_ground_face_project(self, selection);
        if !outcome.laid && outcome.missed {
            return Err(SliceError::GroundFacePointMiss);
        }
        Ok(())
    }

    fn rotate_cli_volumes(&mut self, axis: usize, degrees: f64) -> Result<(), SliceError> {
        let delta = cli_rotation_delta(axis, degrees)?;
        for object in &mut self.objects {
            object.rotate_volumes_and_recenter(delta);
        }
        Ok(())
    }

    fn scale_cli_volumes(&mut self, ratio: f64) -> Result<(), SliceError> {
        let ratio = cli_scale_factor(ratio)?;
        for volume in self
            .objects
            .iter_mut()
            .flat_map(|object| &mut object.volumes)
        {
            volume.transform = scale_volume(volume.transform, ratio);
        }
        Ok(())
    }
}

pub(super) fn cli_rotation_delta(axis: usize, degrees: f64) -> Result<[f64; 3], SliceError> {
    // Geometry.hpp:312–316 converts the parsed double directly to radians.
    let radians = std::f64::consts::PI * degrees / 180.0;
    if !radians.is_finite() {
        return Err(SliceError::InvalidInput(
            "rotation requires a finite angle".into(),
        ));
    }
    Ok(volume_rotation_delta(axis, radians))
}

pub(super) fn cli_scale_factor(ratio: f64) -> Result<f64, SliceError> {
    // OrcaSlicer.cpp:5143 narrows the parsed scalar before the check and the transform.
    let ratio = ratio as f32;
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(SliceError::InvalidInput(
            "--scale requires a finite positive factor".to_owned(),
        ));
    }
    Ok(f64::from(ratio))
}
