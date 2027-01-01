//! Multi-volume and multi-instance planar cuts (`CutUtils.cpp:316-367`).

use super::{
    CutPart, Point3d, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType,
    Transform3d, cut_vertex,
};
use crate::geometry::cut_mesh::{CutMesh, cut_mesh};
use crate::plater::{CutOutput, CutPlane, transformation};
use crate::{CutPlacementChoice, SliceError};

mod modifiers;

use modifiers::prune_extra_modifiers;

struct ResultSpec<'a> {
    selected_index: usize,
    plane: &'a CutPlane,
    placement: Option<(usize, CutPlacementChoice)>,
    prune: bool,
    label: u32,
}

pub(super) struct CutResultRequest<'a> {
    pub(super) selected_index: usize,
    pub(super) plane: &'a CutPlane,
    pub(super) placement: Option<(usize, CutPlacementChoice)>,
    pub(super) prune: bool,
    pub(super) label: u32,
}

struct CutState {
    from_cut: Transform3d,
    instance_linear: Transform3d,
    instance_to_cut: Transform3d,
    placements: Option<[Option<CutPlacementChoice>; 2]>,
    next_id: u32,
    upper: Vec<ProjectVolume>,
    lower: Vec<ProjectVolume>,
}

impl CutState {
    fn to_cut(&self, volume: &ProjectVolume) -> Transform3d {
        self.instance_to_cut
            .then(self.instance_linear)
            .then(volume.transform)
    }

    fn next_part(
        &mut self,
        part: CutMesh,
        volume: &ProjectVolume,
        suffix: Option<&str>,
    ) -> Option<ProjectVolume> {
        if part.triangles.is_empty() {
            return None;
        }
        let mut cut = CutPart::new(part, self.from_cut, volume, self.next_id);
        self.next_id += 1;
        if let Some(suffix) = suffix {
            cut.volume.name.push_str(suffix);
        }
        Some(cut.volume)
    }

    fn cut_solid(&mut self, volume: &ProjectVolume) -> Result<(), SliceError> {
        let to_cut = self.to_cut(volume);
        let mut triangles = volume.mesh.triangles().to_vec();
        if to_cut.linear_determinant() < 0.0 {
            for facet in &mut triangles {
                facet.swap(1, 2);
            }
        }
        let vertices = volume
            .mesh
            .vertices()
            .iter()
            .map(|&point| cut_vertex(to_cut, point))
            .collect();
        let [upper, lower] = cut_mesh(vertices, &triangles, 0.0)?;
        match self.placements {
            None => self.push_parts(volume, upper, lower),
            Some(placements) => self.push_separate(volume, placements, upper, lower),
        }
        Ok(())
    }

    fn push_parts(&mut self, volume: &ProjectVolume, upper: CutMesh, lower: CutMesh) {
        let upper = self.next_part(upper, volume, Some("_A"));
        self.upper.extend(upper);
        let lower = self.next_part(lower, volume, Some("_B"));
        self.upper.extend(lower);
    }

    fn push_separate(
        &mut self,
        volume: &ProjectVolume,
        placements: [Option<CutPlacementChoice>; 2],
        upper: CutMesh,
        lower: CutMesh,
    ) {
        if placements[0].is_some() {
            let part = self.next_part(upper, volume, None);
            self.upper.extend(part);
        }
        if placements[1].is_some() {
            let part = self.next_part(lower, volume, None);
            self.lower.extend(part);
        }
    }

    fn distribute_modifier(&mut self, volume: &ProjectVolume) {
        let to_cut = self.to_cut(volume);
        let (min_z, max_z) = volume.mesh.vertices().iter().fold(
            (f64::INFINITY, f64::NEG_INFINITY),
            |(min, max), &point| {
                let z = to_cut.transform_point(point).z;
                (min.min(z), max.max(z))
            },
        );
        let (upper, lower) = modifier_sides(self.placements, (min_z, max_z));
        let transform = self.instance_linear.then(volume.transform);
        if upper {
            let copy = modifier_volume(volume, self.next_id, transform);
            self.next_id += 1;
            self.upper.push(copy);
        }
        if lower {
            let copy = modifier_volume(volume, self.next_id, transform);
            self.next_id += 1;
            self.lower.push(copy);
        }
    }
}

/// `distribute_modifiers_from_object` (`CutUtils.cpp:394-420`) for `perform_by_contour`.
pub(super) fn distribute_modifiers(
    volumes: &[ProjectVolume],
    parts: &[super::CutPartSelection],
    instance_matrix: Transform3d,
    upper: &mut Vec<ProjectVolume>,
    lower: &mut Vec<ProjectVolume>,
) {
    let bounds = |volumes: &[ProjectVolume]| -> Option<([f64; 3], [f64; 3])> {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for volume in volumes {
            extend_bounds(
                &mut min,
                &mut max,
                instance_matrix.then(volume.transform),
                volume,
            );
        }
        min[0].is_finite().then_some((min, max))
    };
    let upper_bounds = bounds(upper);
    let lower_bounds = bounds(lower);
    let intersects = |bounds: Option<([f64; 3], [f64; 3])>, volume: &ProjectVolume| {
        let Some((min, max)) = bounds else {
            return false;
        };
        let mut vmin = [f64::INFINITY; 3];
        let mut vmax = [f64::NEG_INFINITY; 3];
        extend_bounds(
            &mut vmin,
            &mut vmax,
            instance_matrix.then(volume.transform),
            volume,
        );
        (0..3).all(|axis| max[axis] > vmin[axis] && min[axis] < vmax[axis])
    };
    for (volume, part) in volumes.iter().zip(parts) {
        if !part.is_modifier {
            continue;
        }
        if intersects(upper_bounds, volume) {
            upper.push(volume.clone());
        }
        if intersects(lower_bounds, volume) {
            lower.push(volume.clone());
        }
    }
}

fn extend_bounds(
    min: &mut [f64; 3],
    max: &mut [f64; 3],
    matrix: Transform3d,
    volume: &ProjectVolume,
) {
    for vertex in volume.mesh.vertices() {
        let point = matrix.transform_point(*vertex);
        for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
}

fn modifier_sides(
    placements: Option<[Option<CutPlacementChoice>; 2]>,
    (min_z, max_z): (f64, f64),
) -> (bool, bool) {
    let Some(placements) = placements else {
        return (true, false);
    };
    let crossed = min_z <= 0.0 && max_z >= 0.0;
    (
        placements[0].is_some() && (min_z >= 0.0 || crossed),
        placements[1].is_some() && (max_z <= 0.0 || crossed),
    )
}

pub(super) fn modifier_volume(
    volume: &ProjectVolume,
    id: u32,
    transform: Transform3d,
) -> ProjectVolume {
    let mut copy = ProjectVolume::new(
        volume.source_model_path.clone(),
        id,
        volume.mesh.clone(),
        transform,
        (
            volume.name.clone(),
            volume.volume_type,
            volume.region_overrides.clone(),
            volume.source_transform(),
        ),
    );
    copy.cut_connector = volume.cut_connector;
    copy.precise_seam = volume.precise_seam;
    // `CutUtils.cpp:347-358` / `Model.cpp:2147-2165`: default keep_painting=false resets
    // every volume's facet annotations before the cut, modifier copies included.
    copy.mesh.clear_painted_facets();
    copy
}

impl ProjectObject {
    pub(super) fn cut_multi(
        &self,
        selected_index: usize,
        plane: &CutPlane,
        output: CutOutput<'_>,
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let selected = &self.instances[selected_index];
        let instance_matrix = selected.transform();
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (from_cut, instance_to_cut) = plane.in_instance_frame(offset);
        let placements = match output {
            CutOutput::Separate(placements) => Some(placements),
            CutOutput::Parts | CutOutput::Selection => None,
            CutOutput::Groove(_, _) | CutOutput::Connectors(_) => unreachable!(),
        };
        let mut state = CutState {
            from_cut,
            instance_linear: instance_matrix.without_translation(),
            instance_to_cut,
            placements,
            next_id: volume_id,
            upper: Vec::new(),
            lower: Vec::new(),
        };
        for volume in &self.volumes {
            match volume.volume_type {
                ProjectVolumeType::ModelPart if !volume.mesh.triangles().is_empty() => {
                    state.cut_solid(volume)?;
                }
                ProjectVolumeType::ModelPart => {}
                _ => state.distribute_modifier(volume),
            }
        }
        let CutState {
            upper,
            lower,
            placements,
            ..
        } = state;
        let Some(placements) = placements else {
            if upper.is_empty() {
                return Err(SliceError::InvalidInput(
                    "the cut would keep no result".into(),
                ));
            }
            let spec = ResultSpec {
                selected_index,
                plane,
                placement: None,
                prune: false,
                label,
            };
            return Ok(vec![self.cut_result(object_id, upper, spec)]);
        };
        let mut results = Vec::new();
        for (side, (placement, volumes)) in [
            (0usize, (placements[0], upper)),
            (1usize, (placements[1], lower)),
        ] {
            let Some(choice) = placement else {
                continue;
            };
            if volumes.is_empty() {
                continue;
            }
            let result_index = results.len() as u32;
            let id = object_id + result_index;
            let spec = ResultSpec {
                selected_index,
                plane,
                placement: Some((side, choice)),
                prune: true,
                label: label + result_index * self.instances.len() as u32,
            };
            results.push(self.cut_result(id, volumes, spec));
        }
        if results.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut would keep no result".into(),
            ));
        }
        Ok(results)
    }

    pub(super) fn cut_result_with(
        &self,
        object_id: u32,
        volumes: Vec<ProjectVolume>,
        request: CutResultRequest<'_>,
    ) -> Self {
        let spec = ResultSpec {
            selected_index: request.selected_index,
            plane: request.plane,
            placement: request.placement,
            prune: request.prune,
            label: request.label,
        };
        self.cut_result(object_id, volumes, spec)
    }

    fn cut_result(
        &self,
        object_id: u32,
        mut volumes: Vec<ProjectVolume>,
        spec: ResultSpec<'_>,
    ) -> Self {
        let mut instances = Vec::with_capacity(self.instances.len());
        for (index, source) in self.instances.iter().enumerate() {
            let mut result = source.clone();
            result.object_id = object_id;
            result.set_loaded_label(spec.label + index as u32);
            result.auto_drop = true;
            let source_transform = source.transform();
            let selected_transform = self.instances[spec.selected_index].transform();
            let rotation = instance_rotation(
                source_transform,
                selected_transform,
                index == spec.selected_index,
                spec.plane,
                spec.placement,
            );
            let offset = source_transform.transform_point(Point3d::new(0.0, 0.0, 0.0));
            let base = Transform3d::IDENTITY.pretranslated(offset);
            result.transform = transformation::with_rotation(base, rotation);
            instances.push(result);
        }
        let min_z = instances
            .first()
            .map_or(0.0, |instance| model_part_min_z(instance, &volumes));
        if min_z.is_finite() && min_z != 0.0 {
            for instance in &mut instances {
                instance.transform = instance
                    .transform
                    .pretranslated(Point3d::new(0.0, 0.0, -min_z));
            }
        }
        if spec.prune {
            prune_extra_modifiers(&instances[spec.selected_index], &mut volumes);
        }
        let import_instances = instances.clone();
        Self {
            id: object_id,
            backup_id: None,
            cut_identity: None,
            volumes,
            import_instances,
            instances,
            ..self.clone()
        }
    }
}

fn instance_rotation(
    source_transform: Transform3d,
    selected_transform: Transform3d,
    selected: bool,
    plane: &CutPlane,
    placement: Option<(usize, CutPlacementChoice)>,
) -> [f64; 3] {
    let angle = if selected {
        0.0
    } else {
        relative_z_angle(source_transform, selected_transform)
    };
    let Some((side, choice)) = placement else {
        return [0.0, 0.0, angle];
    };
    if matches!(choice, CutPlacementChoice::KeepOrientation) {
        return [0.0, 0.0, angle];
    }
    let placed = plane.placement(side, choice);
    if selected {
        return transformation::rotation(placed);
    }
    let rz = transformation::with_rotation(Transform3d::IDENTITY, [0.0, 0.0, angle]);
    transformation::rotation(rz.then(placed))
}

/// `CutUtils.cpp:228-239`: the unscaled instance bases relative to the cut
/// instance, so a tilt or mirror shared by copies cancels out of their Z turn.
fn relative_z_angle(source_transform: Transform3d, selected_transform: Transform3d) -> f64 {
    let source_transform = transformation::without_scaling_factor(source_transform);
    let selected_transform = transformation::without_scaling_factor(selected_transform);
    let source = source_transform.as_matrix();
    let selected = selected_transform.as_matrix();
    let r10 = (0..3).map(|k| source[1][k] * selected[0][k]).sum::<f64>();
    let r00 = (0..3).map(|k| source[0][k] * selected[0][k]).sum::<f64>();
    r10.atan2(r00)
}

fn model_part_min_z(instance: &ProjectInstance, volumes: &[ProjectVolume]) -> f64 {
    let matrix = instance.transform();
    let mut min_z = f64::INFINITY;
    for volume in volumes
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
    {
        let volume_matrix = matrix.then(volume.transform);
        min_z = min_z.min(volume_min_z(volume_matrix, volume));
    }
    if min_z.is_finite() { min_z } else { 0.0 }
}

fn volume_min_z(matrix: Transform3d, volume: &ProjectVolume) -> f64 {
    volume
        .mesh
        .vertices()
        .iter()
        .fold(f64::INFINITY, |min_z, &point| {
            min_z.min(matrix.transform_point(point).z)
        })
}
