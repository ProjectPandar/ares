//! `CutUtils.cpp::perform_with_groove` for every object shape.

pub(super) use super::groove_piece::calculate_groove_width;
use super::groove_piece::{Piece, Plane, flap_rotation, merge, split_pieces};
use super::multi::CutResultRequest;
use super::multi::modifiers::{attach_modifiers, volume_bounds};
use super::{
    CutMesh, CutPart, Point3d, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType,
    Transform3d,
};
use crate::plater::{CutPlacementChoice, CutPlane};
use crate::{CutGroove, SliceError};

pub(super) mod admission;

pub(crate) struct GrooveMetrics {
    pub width: f32,
    pub valid: bool,
}

impl ProjectObject {
    pub(crate) fn groove_metrics(
        &self,
        instance: &ProjectInstance,
        volume: &ProjectVolume,
        frame: Transform3d,
        groove: CutGroove,
    ) -> GrooveMetrics {
        let source_transform = instance
            .transform()
            .without_translation()
            .then(volume.transform);
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for &point in volume.mesh.vertices() {
            let point = source_transform.transform_point(point);
            for (i, coordinate) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[i] = min[i].min(coordinate);
                max[i] = max[i].max(coordinate);
            }
        }
        let extent = std::array::from_fn(|i| max[i] - min[i]);
        let radius = (0.5
            * extent
                .into_iter()
                .map(|size| size.powi(2))
                .sum::<f64>()
                .sqrt()) as f32;
        let source = CutMesh {
            vertices: volume
                .mesh
                .vertices()
                .iter()
                .map(|v| [v.x as f32, v.y as f32, v.z as f32])
                .collect(),
            triangles: volume.mesh.triangles().to_vec(),
        };
        let valid = groove.validate_count().is_ok()
            && groove.validate_angles().is_ok()
            && groove.validate_geometry(extent).is_ok()
            && admission::lines_hit(&source, source_transform, frame, radius, groove);
        GrooveMetrics {
            width: calculate_groove_width(groove, radius),
            valid,
        }
    }

    pub(super) fn cut_groove(
        &self,
        selected_index: usize,
        plane: &CutPlane,
        (groove, placements): (CutGroove, [Option<CutPlacementChoice>; 2]),
        ids: (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let mut cut = GrooveCut::new(self, selected_index, plane, (groove, placements), ids)?;
        cut.groove_sources()?;
        for index in 0..cut.groove.count {
            cut.cut_one_groove(index)?;
        }
        cut.groove_objects()
    }
}

fn object_extent(object: &ProjectObject) -> Result<([f64; 3], f32), SliceError> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut any = false;
    for instance in &object.instances {
        for volume in &object.volumes {
            if volume.volume_type != ProjectVolumeType::ModelPart
                || volume.mesh.triangles().is_empty()
            {
                continue;
            }
            let (low, high) = volume_bounds(instance.transform().then(volume.transform), volume);
            min = std::array::from_fn(|axis| min[axis].min(low[axis]));
            max = std::array::from_fn(|axis| max[axis].max(high[axis]));
            any = true;
        }
    }
    if !any {
        return Err(SliceError::InvalidInput(
            "Dovetail groove requires a solid volume".into(),
        ));
    }
    let extent = std::array::from_fn(|axis| max[axis] - min[axis]);
    let radius = (0.5
        * extent
            .into_iter()
            .map(|size| size.powi(2))
            .sum::<f64>()
            .sqrt()) as f32;
    Ok((extent, radius))
}

struct GrooveCut<'a> {
    object: &'a ProjectObject,
    selected_index: usize,
    plane: &'a CutPlane,
    groove: CutGroove,
    placements: [Option<CutPlacementChoice>; 2],
    ids: (u32, u32, u32),
    frame: Transform3d,
    instance_linear: Transform3d,
    groove_width: f32,
    half_depth: f64,
    side_shift: f64,
    left_rotation: Transform3d,
    right_rotation: Transform3d,
    isolate_rotation: Transform3d,
    upper: Vec<Piece>,
    middle: Vec<Piece>,
    lower: Vec<Piece>,
}

impl<'a> GrooveCut<'a> {
    fn new(
        object: &'a ProjectObject,
        selected_index: usize,
        plane: &'a CutPlane,
        (groove, placements): (CutGroove, [Option<CutPlacementChoice>; 2]),
        ids: (u32, u32, u32),
    ) -> Result<Self, SliceError> {
        let instance_matrix = object.instances[selected_index].transform();
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (frame, _) = plane.in_instance_frame(offset);
        let instance_linear = instance_matrix.without_translation();
        let (extent, radius) = object_extent(object)?;
        groove.validate_geometry(extent)?;
        let first = object
            .volumes
            .iter()
            .find(|volume| {
                volume.volume_type == ProjectVolumeType::ModelPart
                    && !volume.mesh.triangles().is_empty()
            })
            .ok_or_else(|| {
                SliceError::InvalidInput("Dovetail groove requires a solid volume".into())
            })?;
        let source_mesh = CutMesh {
            vertices: first
                .mesh
                .vertices()
                .iter()
                .map(|v| [v.x as f32, v.y as f32, v.z as f32])
                .collect(),
            triangles: first.mesh.triangles().to_vec(),
        };
        let source_transform = instance_linear.then(first.transform);
        if !admission::lines_hit(&source_mesh, source_transform, frame, radius, groove) {
            return Err(SliceError::InvalidInput(
                "Dovetail groove lines must intersect the selected solid".into(),
            ));
        }
        let depth = groove.depth as f32;
        let width = groove.width as f32;
        let flap_angle = groove.flap_angle_radians();
        let groove_angle = f64::from(groove.groove_angle_radians());
        let side = |sign: f64| flap_rotation(sign * f64::from(flap_angle), sign * groove_angle);
        Ok(Self {
            object,
            selected_index,
            plane,
            groove,
            placements,
            ids,
            frame,
            instance_linear,
            groove_width: calculate_groove_width(groove, radius),
            half_depth: 0.5 * f64::from(depth),
            side_shift: 0.5 * f64::from(width + depth / flap_angle.tan()),
            left_rotation: side(-1.0),
            right_rotation: side(1.0),
            isolate_rotation: flap_rotation(std::f64::consts::FRAC_PI_2, 0.0),
            upper: Vec::new(),
            middle: Vec::new(),
            lower: Vec::new(),
        })
    }

    fn groove_sources(&mut self) -> Result<(), SliceError> {
        let at_z = |z| Plane::new(self.frame.translated(Point3d::new(0.0, 0.0, z)));
        for volume in &self.object.volumes {
            if volume.volume_type != ProjectVolumeType::ModelPart
                || volume.mesh.triangles().is_empty()
            {
                continue;
            }
            let source = Piece {
                mesh: CutMesh {
                    vertices: volume
                        .mesh
                        .vertices()
                        .iter()
                        .map(|v| [v.x as f32, v.y as f32, v.z as f32])
                        .collect(),
                    triangles: volume.mesh.triangles().to_vec(),
                },
                transform: self.instance_linear.then(volume.transform),
            };
            let [shoulder, below] = split_pieces(vec![source], at_z(self.half_depth))?;
            self.upper.extend(shoulder);
            let [strip, lower_shoulder] = split_pieces(below, at_z(-self.half_depth))?;
            self.middle.extend(strip);
            self.lower.extend(lower_shoulder);
        }
        Ok(())
    }

    fn cut_one_groove(&mut self, index: u32) -> Result<(), SliceError> {
        let frame = self.frame;
        let gap = self.groove.gap as f32;
        let count = self.groove.count;
        let groove_width = self.groove_width;
        let half_depth = self.half_depth;
        let side_shift = self.side_shift;
        let depth_tolerance = f64::from(self.groove.depth_tolerance as f32);
        let width_tolerance = f64::from(self.groove.width_tolerance as f32);
        let left_rotation = self.left_rotation;
        let right_rotation = self.right_rotation;
        let isolate_rotation = self.isolate_rotation;
        let factor = -0.5_f32 * (count - 1) as f32 + index as f32;
        let offset = factor * (gap + groove_width);
        let groove_shifted = |x, z| frame.translated(Point3d::new(f64::from(offset) + x, 0.0, z));
        let groove_at_z = |z| Plane::new(groove_shifted(0.0, z));
        let groove_left = |shift: f64| Plane::new(groove_shifted(-shift, 0.0).then(left_rotation));
        let groove_right = |shift| Plane::new(groove_shifted(shift, 0.0).then(right_rotation));
        let mut pieces = self.middle.clone();
        if index != 0 {
            let position = -0.5_f32 * gap - 0.5_f32 * groove_width;
            let plane = Plane::new(
                frame
                    .translated(Point3d::new(f64::from(offset + position), 0.0, 0.0))
                    .then(isolate_rotation),
            );
            let [keep, _] = split_pieces(pieces, plane)?;
            pieces = keep;
        }
        if index + 1 != count {
            let position = 0.5_f32 * gap + 0.5_f32 * groove_width;
            let plane = Plane::new(
                frame
                    .translated(Point3d::new(f64::from(offset + position), 0.0, 0.0))
                    .then(isolate_rotation),
            );
            let [_, keep] = split_pieces(pieces, plane)?;
            pieces = keep;
        }
        let [left_flap, tongue] = split_pieces(pieces, groove_left(side_shift))?;
        self.lower.extend(left_flap);
        let [right_flap, tongue] = split_pieces(tongue, groove_right(side_shift))?;
        self.lower.extend(right_flap);
        let [tongue, _] = split_pieces(tongue, groove_at_z(-half_depth + depth_tolerance))?;
        let side_tolerance = side_shift - 0.5 * width_tolerance;
        let [_, tongue] = split_pieces(tongue, groove_left(side_tolerance))?;
        let [_, lower_side] = split_pieces(tongue, groove_right(side_tolerance))?;
        self.upper.extend(lower_side);
        Ok(())
    }

    fn groove_objects(&mut self) -> Result<Vec<ProjectObject>, SliceError> {
        let upper_mesh = merge(std::mem::take(&mut self.upper));
        let lower_mesh = merge(std::mem::take(&mut self.lower));
        let upper_nonempty = !upper_mesh.triangles.is_empty();
        let lower_nonempty = !lower_mesh.triangles.is_empty();
        let (object_id, volume_id, label) = self.ids;
        let source_path = self.object.source_model_path.clone();
        let upper_name = format!("{}_A", self.object.name);
        let lower_name = format!("{}_B", self.object.name);
        let upper_part = CutPart::centered(
            upper_mesh,
            volume_id,
            &source_path,
            (
                upper_name.clone(),
                ProjectVolumeType::ModelPart,
                Default::default(),
            ),
        );
        let lower_part = CutPart::centered(
            lower_mesh,
            volume_id + 1,
            &source_path,
            (
                lower_name.clone(),
                ProjectVolumeType::ModelPart,
                Default::default(),
            ),
        );
        let source_matrix = self.object.instances[self.selected_index].transform();
        let upper_bounds = volume_bounds(
            source_matrix.then(upper_part.volume.transform),
            &upper_part.volume,
        );
        let lower_bounds = volume_bounds(
            source_matrix.then(lower_part.volume.transform),
            &lower_part.volume,
        );
        let (mut upper_volumes, mut lower_volumes) = attach_modifiers(
            self.object,
            (source_matrix, upper_bounds, lower_bounds),
            (vec![upper_part.volume], vec![lower_part.volume]),
            volume_id + 2,
        );
        upper_volumes.sort_by_key(volume_rank);
        lower_volumes.sort_by_key(volume_rank);
        let mut results = Vec::new();
        for (side, (choice, volumes, name, nonempty)) in [
            (
                0usize,
                (
                    self.placements[0],
                    upper_volumes,
                    upper_name,
                    upper_nonempty,
                ),
            ),
            (
                1usize,
                (
                    self.placements[1],
                    lower_volumes,
                    lower_name,
                    lower_nonempty,
                ),
            ),
        ] {
            let Some(choice) = choice else {
                continue;
            };
            if !nonempty {
                continue;
            }
            let mut result = self.object.cut_result(
                object_id + side as u32,
                volumes,
                CutResultRequest {
                    selected_index: self.selected_index,
                    plane: self.plane,
                    placement: Some((side, choice)),
                    prune: false,
                    label: label + side as u32 * self.object.instances.len() as u32,
                },
            );
            result.name = name;
            super::part::collapse_single_volume(&mut result);
            results.push(result);
        }
        if results.is_empty() {
            return Err(SliceError::InvalidInput(
                "the Dovetail groove would keep no result".into(),
            ));
        }
        Ok(results)
    }
}

fn volume_rank(volume: &ProjectVolume) -> u8 {
    match volume.volume_type {
        ProjectVolumeType::ModelPart => 0,
        ProjectVolumeType::NegativeVolume => 1,
        ProjectVolumeType::ParameterModifier => 2,
        ProjectVolumeType::SupportBlocker => 3,
        ProjectVolumeType::SupportEnforcer => 4,
    }
}
