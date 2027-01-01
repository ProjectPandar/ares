mod convert_unit;

pub(crate) fn convert_cli_objects_units(objects: &mut [crate::ProjectObject]) {
    convert_unit::convert_objects(objects);
}

use crate::{
    CliSavedProjectTransform, GroundFace, GroundFaceOutcome, ImportedStl, Project, SliceError,
    plater::{
        apply_ground_face_project,
        transformation::{scale_volume, volume_rotation_delta},
    },
};

/// A loaded model or project that can receive one ordered CLI transform.
pub trait CliTransformTarget {
    fn apply_cli_transform(
        &mut self,
        transform: CliSavedProjectTransform,
    ) -> Result<(), SliceError>;
}

/// One loop over the ordered CLI transforms (`OrcaSlicer.cpp:4960-5330`).
pub fn apply_cli_transforms<T: CliTransformTarget + ?Sized>(
    target: &mut T,
    transforms: &[CliSavedProjectTransform],
) -> Result<(), SliceError> {
    for &transform in transforms {
        target.apply_cli_transform(transform)?;
    }
    Ok(())
}

impl CliTransformTarget for Project {
    fn apply_cli_transform(
        &mut self,
        transform: CliSavedProjectTransform,
    ) -> Result<(), SliceError> {
        use CliSavedProjectTransform::{
            Assemble, ConvertUnit, Ground, Orient, Repair, Repetitions, RotateX, RotateY, RotateZ,
            Scale,
        };
        match transform {
            Scale(ratio) => self.scale_cli_volumes(ratio),
            RotateX(degrees) => self.rotate_cli_volumes(0, degrees),
            RotateY(degrees) => self.rotate_cli_volumes(1, degrees),
            RotateZ(degrees) => self.rotate_cli_volumes(2, degrees),
            Ground(selection) => self.apply_cli_ground_face(selection),
            ConvertUnit => {
                self.convert_cli_saved_units();
                Ok(())
            }
            Assemble => {
                let result = self.assemble_cli();
                if let Some(marks) = &mut self.cli_orient_marks {
                    marks.clear();
                }
                result
            }
            Repair => self.repair_volumes(),
            Orient(enabled) => {
                let marks = self.cli_orient_marks.get_or_insert_default();
                for object in &self.objects {
                    marks.entry(object.id).or_insert(enabled);
                }
                Ok(())
            }
            Repetitions(_) => Ok(()),
        }
    }
}

impl CliTransformTarget for ImportedStl {
    fn apply_cli_transform(
        &mut self,
        transform: CliSavedProjectTransform,
    ) -> Result<(), SliceError> {
        use CliSavedProjectTransform::{
            Assemble, ConvertUnit, Ground, Orient, Repair, Repetitions, RotateX, RotateY, RotateZ,
            Scale,
        };
        match transform {
            Ground(face) => match self.apply_ground_face(face) {
                GroundFaceOutcome::PointMiss => Err(SliceError::GroundFacePointMiss),
                GroundFaceOutcome::Laid | GroundFaceOutcome::NoEligibleFace => Ok(()),
            },
            ConvertUnit => {
                if let Some(unit) = self.infer_unit() {
                    self.convert_to_millimeters(unit);
                }
                Ok(())
            }
            Repair => self.repair_volume(),
            Scale(_) | RotateX(_) | RotateY(_) | RotateZ(_) | Assemble | Orient(_)
            | Repetitions(_) => ImportedStl::apply_cli_transform(self, transform),
        }
    }
}

impl CliTransformTarget for [ImportedStl] {
    fn apply_cli_transform(
        &mut self,
        transform: CliSavedProjectTransform,
    ) -> Result<(), SliceError> {
        if let CliSavedProjectTransform::Ground(face) = transform {
            return apply_ground_models(self, face);
        }
        if matches!(transform, CliSavedProjectTransform::Assemble) {
            if self.is_empty() {
                return Err(SliceError::InvalidInput(
                    "Invalid params: --assemble needs at least one input model.".to_owned(),
                ));
            }
            // The ordered route rebuilds these models through Project::assemble_cli.
            return Ok(());
        }
        if matches!(
            transform,
            CliSavedProjectTransform::Orient(_) | CliSavedProjectTransform::Repetitions(_)
        ) {
            return Ok(());
        }
        for model in self.iter_mut() {
            CliTransformTarget::apply_cli_transform(model, transform)?;
        }
        Ok(())
    }
}

fn apply_ground_models(models: &mut [ImportedStl], face: GroundFace) -> Result<(), SliceError> {
    let mut laid = false;
    let mut missed = false;
    for model in models {
        match model.apply_ground_face(face) {
            GroundFaceOutcome::Laid => laid = true,
            GroundFaceOutcome::PointMiss => missed = true,
            GroundFaceOutcome::NoEligibleFace => {}
        }
    }
    if !laid && missed {
        Err(SliceError::GroundFacePointMiss)
    } else {
        Ok(())
    }
}

impl Project {
    pub fn apply_cli_orientation(
        &mut self,
        diagnostic: Option<crate::OrientationDiagnostic<'_>>,
    ) -> Result<(), SliceError> {
        crate::plater::apply_cli_orientation(self, None, diagnostic)
    }

    pub fn apply_cli_saved_transforms(
        &mut self,
        plate: Option<u32>,
        transforms: &[CliSavedProjectTransform],
    ) -> Result<(), SliceError> {
        self.prepare_import_scope(plate);
        self.cli_orient_marks = None;
        apply_cli_transforms(self, transforms)
    }

    /// Applies ordered CLI transforms, checking `--repetitions` at its argv
    /// position (`OrcaSlicer.cpp:4938-4960,5142-5148`).
    pub fn apply_cli_saved_transforms_checked(
        &mut self,
        plate: Option<u32>,
        transforms: &[CliSavedProjectTransform],
    ) -> Result<(), SliceError> {
        self.prepare_import_scope(plate);
        self.cli_orient_marks = None;
        for &transform in transforms {
            if let CliSavedProjectTransform::Repetitions(count) = transform {
                self.admit_cli_repetitions(count, plate)?;
            } else {
                self.apply_cli_transform(transform)?;
            }
        }
        Ok(())
    }

    pub fn apply_cli_transforms(
        &mut self,
        transforms: &[CliSavedProjectTransform],
    ) -> Result<(), SliceError> {
        self.cli_orient_marks = None;
        apply_cli_transforms(self, transforms)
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
    // Geometry.hpp:312-316 converts the parsed double directly to radians.
    // Finite angles can overflow there (`--rotate 1e308`); Native
    // OrcaSlicer.cpp:5073-5083 continues with NaN coordinates, while Ares
    // keeps the typed refusal for this finite overflow.
    let radians = std::f64::consts::PI * degrees / 180.0;
    if !radians.is_finite() {
        return Err(SliceError::InvalidRotationAngle(degrees));
    }
    Ok(volume_rotation_delta(axis, radians))
}

pub(super) fn cli_scale_factor(ratio: f64) -> Result<f64, SliceError> {
    // OrcaSlicer.cpp:5143 narrows the parsed scalar before the check and the transform.
    let ratio = ratio as f32;
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(SliceError::InvalidScaleRatio(ratio));
    }
    Ok(f64::from(ratio))
}
