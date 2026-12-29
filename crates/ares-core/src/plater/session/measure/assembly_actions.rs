//! ONLY_ASSEMBLY actions (`GLGizmoMeasure.cpp:2530-2756`): move/rotate only the
//! second selected volume, by volume transform for two parts of one object and by
//! instance transform for two objects, then the CanvasView3D auto-drop.

use std::collections::BTreeSet;

use crate::measure::types::{get_one_point_in_plane, get_point_projection_to_plane};
use crate::measure::{SurfaceFeature, SurfaceFeatureType, Vec3, get_measurement};
use crate::plater::eigen::{
    mat_around_a_point_rotate, rotation_from_two_vectors, translation_transform,
};
use crate::plater::transformation::{affine, rotated_instance};
use crate::{SliceError, Transform3d};

use super::super::PlaterSession;
use super::{AssemblyMode, MeasureMode, MeasureState, Selection, VolumeKey};

const EPSILON: f64 = 1e-4;

pub(super) fn pick_allowed(mode: MeasureMode, assembly: AssemblyMode, item: &Selection) -> bool {
    if mode == MeasureMode::OnlyMeasure {
        return true;
    }
    match assembly {
        AssemblyMode::FaceFace => item.feature.get_type() == SurfaceFeatureType::Plane,
        AssemblyMode::PointPoint => matches!(
            item.feature.get_type(),
            SurfaceFeatureType::Point | SurfaceFeatureType::Circle
        ),
    }
}

pub(super) fn hover_allowed(
    mode: MeasureMode,
    assembly: AssemblyMode,
    feature: &SurfaceFeature,
) -> bool {
    if mode == MeasureMode::OnlyMeasure {
        return true;
    }
    match assembly {
        AssemblyMode::FaceFace => feature.get_type() == SurfaceFeatureType::Plane,
        AssemblyMode::PointPoint => matches!(
            feature.get_type(),
            SurfaceFeatureType::Point
                | SurfaceFeatureType::Circle
                | SurfaceFeatureType::Plane
                | SurfaceFeatureType::Edge
        ),
    }
}

fn hit_volumes(state: &MeasureState) -> Vec<VolumeKey> {
    let mut volumes = Vec::new();
    for selection in state.selected.iter().flatten() {
        if let Some(key) = selection.volume
            && !volumes.contains(&key)
        {
            volumes.push(key);
        }
    }
    volumes
}

pub(super) fn same_model_object(state: &MeasureState) -> bool {
    let volumes = hit_volumes(state);
    volumes.len() == 2 && volumes[0].0 == volumes[1].0
}

fn linear_matrix(matrix: [[f64; 4]; 4]) -> [[f64; 3]; 3] {
    std::array::from_fn(|r| std::array::from_fn(|c| matrix[r][c]))
}

fn multiply3(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j])
    })
}

fn translation(transform: Transform3d) -> [f64; 3] {
    let m = transform.as_matrix();
    [m[0][3], m[1][3], m[2][3]]
}

impl PlaterSession {
    fn assembly_parts(&self) -> Result<(Selection, Selection, bool), SliceError> {
        let state = &self.measure;
        if state.mode != MeasureMode::OnlyAssembly {
            return Err(SliceError::InvalidInput("assembly tool is not open".into()));
        }
        let first = state.selected[0]
            .clone()
            .ok_or_else(|| SliceError::InvalidInput("no first assembly feature".into()))?;
        let second = state.selected[1]
            .clone()
            .ok_or_else(|| SliceError::InvalidInput("no second assembly feature".into()))?;
        let volumes = hit_volumes(state);
        if volumes.len() != 2 {
            return Err(SliceError::InvalidInput(
                "assembly actions need two different volumes".into(),
            ));
        }
        Ok((first, second, same_model_object(state)))
    }

    fn target_key(second: &Selection) -> Result<VolumeKey, SliceError> {
        second
            .volume
            .ok_or_else(|| SliceError::InvalidInput("second assembly feature has no volume".into()))
    }

    fn worlds(&self) -> Vec<(VolumeKey, Transform3d)> {
        let mut keys = Vec::new();
        for selection in self.measure.selected.iter().flatten() {
            if let Some(key) = selection.volume
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        keys.into_iter()
            .filter_map(|key| {
                let object = self.project.objects().get(key.0)?;
                let world = object
                    .instances()
                    .get(key.1)?
                    .transform()
                    .then(object.volumes().get(key.2)?.transform());
                Some((key, world))
            })
            .collect()
    }

    fn finish_assembly_edit(
        &mut self,
        same_object: bool,
        target: VolumeKey,
        min_zs: Vec<((usize, usize), f64)>,
    ) {
        let objects = BTreeSet::from([target.0]);
        if same_object {
            self.finish_parts_edit(target.0);
        }
        self.finish_transform(&objects, min_zs);
    }

    fn translate_target(
        &mut self,
        same_object: bool,
        target: VolumeKey,
        displacement: [f64; 3],
    ) -> Result<(), SliceError> {
        if same_object {
            self.project
                .translate_volume(target.0, target.1, target.2, displacement)?;
        } else {
            let old = self.project.objects()[target.0].instances()[target.1].transform();
            self.project.set_instance_transform(
                target.0,
                target.1,
                translation_transform(displacement).then(old),
            );
        }
        Ok(())
    }

    fn rotate_parallel(
        &mut self,
        same_object: bool,
        target: VolumeKey,
        matrix: [[f64; 3]; 3],
        min_zs: Vec<((usize, usize), f64)>,
    ) -> Result<(), SliceError> {
        let inst = self.project.objects()[target.0].instances()[target.1].transform();
        if same_object {
            let volume = self.project.objects()[target.0].volumes()[target.2].transform();
            let world = inst.then(volume);
            let rotated = affine(
                multiply3(matrix, linear_matrix(*world.as_matrix())),
                translation(world),
            );
            let inverse = inst.try_inverse_affine().ok_or_else(|| {
                SliceError::InvalidInput("assembly instance transform is singular".into())
            })?;
            self.project
                .set_volume_transform(target.0, target.2, inverse.then(rotated));
        } else {
            self.project
                .set_instance_transform(target.0, target.1, rotated_instance(inst, matrix));
        }
        self.finish_assembly_edit(same_object, target, min_zs);
        Ok(())
    }

    fn set_parallel_internal(&mut self, same_object: bool, anti: bool) -> Result<(), SliceError> {
        let (first, second, _) = self.assembly_parts()?;
        let target = Self::target_key(&second)?;
        let (_, n1, _) = first.feature.get_plane();
        let (_, n2, _) = second.feature.get_plane();
        let dot = n1.dot(n2);
        let rotate = if anti {
            dot > -1.0 + 1e-3
        } else {
            dot < 1.0 - 1e-3
        };
        if !rotate {
            return Ok(());
        }
        let (_, _, matrix) = rotation_from_two_vectors(n2.0, n1.scale(-1.0).0);
        let before = self.worlds();
        let min_zs = self.min_zs();
        self.rotate_parallel(same_object, target, matrix, min_zs)?;
        self.update_selected_features_after(&before, 1.0);
        Ok(())
    }

    fn set_to_parallel_impl(&mut self) -> Result<(), SliceError> {
        let (first, second, same) = self.assembly_parts()?;
        if first.feature.get_type() != SurfaceFeatureType::Plane
            || second.feature.get_type() != SurfaceFeatureType::Plane
        {
            return Ok(());
        }
        self.set_parallel_internal(same, false)
    }

    fn set_to_center_coincidence_impl(&mut self) -> Result<(), SliceError> {
        let (first, second, same) = self.assembly_parts()?;
        if first.feature.get_type() != SurfaceFeatureType::Plane
            || second.feature.get_type() != SurfaceFeatureType::Plane
        {
            return Ok(());
        }
        self.set_parallel_internal(same, true)?;
        let (_, n1, p1) = self.measure.selected[0]
            .as_ref()
            .unwrap()
            .feature
            .get_plane();
        let (_, _, p2) = self.measure.selected[1]
            .as_ref()
            .unwrap()
            .feature
            .get_plane();
        let displacement = [p1.0[0] - p2.0[0], p1.0[1] - p2.0[1], p1.0[2] - p2.0[2]];
        let _ = n1;
        if displacement.iter().any(|v| v.abs() > 0.0) {
            let target = Self::target_key(&self.measure.selected[1].as_ref().unwrap())?;
            let before = self.worlds();
            let min_zs = self.min_zs();
            self.translate_target(same, target, displacement)?;
            self.finish_assembly_edit(same, target, min_zs);
            self.update_selected_features_after(&before, 1.0);
        }
        Ok(())
    }

    fn set_reverse_rotation_impl(&mut self) -> Result<(), SliceError> {
        let (first, second, same) = self.assembly_parts()?;
        if first.feature.get_type() != SurfaceFeatureType::Plane
            || second.feature.get_type() != SurfaceFeatureType::Plane
        {
            return Ok(());
        }
        let (_, normal, center) = second.feature.get_plane();
        let helper = get_one_point_in_plane(center, normal);
        let axis = helper.minus(center).normalized();
        if axis.norm() < 0.1 {
            return Ok(());
        }
        let target = Self::target_key(&second)?;
        let before = self.worlds();
        let min_zs = self.min_zs();
        let angle = (std::f64::consts::PI as f32) as f64;
        let inst = self.project.objects()[target.0].instances()[target.1].transform();
        if same {
            let volume = self.project.objects()[target.0].volumes()[target.2].transform();
            let out = mat_around_a_point_rotate(inst.then(volume), center.0, axis.0, angle);
            let inverse = inst.try_inverse_affine().ok_or_else(|| {
                SliceError::InvalidInput("assembly instance transform is singular".into())
            })?;
            self.project
                .set_volume_transform(target.0, target.2, inverse.then(out));
        } else {
            self.project.set_instance_transform(
                target.0,
                target.1,
                mat_around_a_point_rotate(inst, center.0, axis.0, angle),
            );
        }
        self.finish_assembly_edit(same, target, min_zs);
        self.update_selected_features_after(&before, 1.0);
        Ok(())
    }

    fn set_around_center_impl(&mut self, degrees: f32) -> Result<(), SliceError> {
        let (first, second, same) = self.assembly_parts()?;
        if first.feature.get_type() != SurfaceFeatureType::Plane
            || second.feature.get_type() != SurfaceFeatureType::Plane
        {
            return Ok(());
        }
        let (_, normal, center) = second.feature.get_plane();
        let radians: f32 = (degrees as f64).to_radians() as f32;
        let angle = radians as f64;
        let target = Self::target_key(&second)?;
        let before = self.worlds();
        let min_zs = self.min_zs();
        let inst = self.project.objects()[target.0].instances()[target.1].transform();
        if same {
            let volume = self.project.objects()[target.0].volumes()[target.2].transform();
            let out = mat_around_a_point_rotate(inst.then(volume), center.0, normal.0, angle);
            let inverse = inst.try_inverse_affine().ok_or_else(|| {
                SliceError::InvalidInput("assembly instance transform is singular".into())
            })?;
            self.project
                .set_volume_transform(target.0, target.2, inverse.then(out));
        } else {
            self.project.set_instance_transform(
                target.0,
                target.1,
                mat_around_a_point_rotate(inst, center.0, normal.0, angle),
            );
        }
        self.finish_assembly_edit(same, target, min_zs);
        self.update_selected_features_after(&before, 1.0);
        Ok(())
    }

    fn set_parallel_distance_impl(&mut self, distance: f32) -> Result<(), SliceError> {
        let (first, second, same) = self.assembly_parts()?;
        if first.feature.get_type() != SurfaceFeatureType::Plane
            || second.feature.get_type() != SurfaceFeatureType::Plane
        {
            return Ok(());
        }
        let (_, normal1, pt1) = first.feature.get_plane();
        let (_, _, pt2) = second.feature.get_plane();
        let mut proj = Vec3::ZERO;
        get_point_projection_to_plane(pt2, pt1, normal1, &mut proj);
        let new_pt = proj.plus(normal1.scale(f64::from(distance)));
        let displacement = new_pt.minus(pt2);
        let target = Self::target_key(&second)?;
        let before = self.worlds();
        let min_zs = self.min_zs();
        self.translate_target(same, target, displacement.0)?;
        self.finish_assembly_edit(same, target, min_zs);
        self.update_selected_features_after(&before, 1.0);
        Ok(())
    }

    fn move_by_displacement(&mut self, displacement: [f64; 3]) -> Result<(), SliceError> {
        let (_, second, same) = self.assembly_parts()?;
        let target = Self::target_key(&second)?;
        let before = self.worlds();
        let min_zs = self.min_zs();
        self.translate_target(same, target, displacement)?;
        self.finish_assembly_edit(same, target, min_zs);
        self.update_selected_features_after(&before, 1.0);
        Ok(())
    }

    pub fn assemble_action(&mut self, action: &str, value: f64) -> Result<String, SliceError> {
        self.measure.sync(&self.project);
        if self.measure.mode == MeasureMode::OnlyAssembly {
            match action {
                "parallel" => self.set_to_parallel_impl()?,
                "center_coincidence" => self.set_to_center_coincidence_impl()?,
                "reverse_rotation" => self.set_reverse_rotation_impl()?,
                "around_center" => self.set_around_center_impl(value as f32)?,
                "parallel_distance" => self.set_parallel_distance_impl(value as f32)?,
                _ => {}
            }
        }
        Ok(self.measure_snapshot().to_string())
    }

    pub fn assemble_set_xyz(&mut self, axis: usize, value: f64) -> Result<String, SliceError> {
        self.measure.sync(&self.project);
        if axis >= 3 || !value.is_finite() {
            return Err(SliceError::InvalidInput(
                "invalid assembly distance value".into(),
            ));
        }
        let (first, second, _) = self.assembly_parts()?;
        let distance = get_measurement(&first.feature, &second.feature, true);
        let model_vector = distance
            .distance_xyz
            .or_else(|| distance.distance_infinite.map(|d| d.to.minus(d.from)))
            .or_else(|| distance.distance_strict.map(|d| d.to.minus(d.from)))
            .unwrap_or(Vec3::ZERO);
        let scale = if self.measure.use_inches {
            super::MM_TO_IN
        } else {
            1.0
        };
        let current = model_vector.0[axis] * scale;
        let delta_display = value - current;
        if delta_display.abs() <= EPSILON {
            return Ok(self.measure_snapshot().to_string());
        }
        let delta_mm = if self.measure.use_inches {
            delta_display / super::MM_TO_IN
        } else {
            delta_display
        };
        let mut displacement = [0.0; 3];
        displacement[axis] = delta_mm;
        self.move_by_displacement(displacement)?;
        Ok(self.measure_snapshot().to_string())
    }
}
