//! Dovetail groove cuts on multi-volume / multi-instance objects
//! (`CutUtils.cpp:422-447,550-760`).

use super::{
    CutMesh, CutPart, CutPlane, Point3d, ProjectObject, ProjectVolume, ProjectVolumeType,
    Transform3d,
    groove::admission,
    groove_piece::{Piece, Plane, calculate_groove_width, flap_rotation, merge},
    multi::{CutResultRequest, modifier_volume},
};
use crate::{CutGroove, SliceError};

fn split_pieces(pieces: Vec<Piece>, plane: Plane) -> Result<(Vec<Piece>, Vec<Piece>), SliceError> {
    let mut upper = Vec::new();
    let mut lower = Vec::new();
    for piece in pieces {
        let [up, low] = piece.split_mesh(&plane)?;
        if !up.triangles.is_empty() {
            upper.push(Piece::from_half(up, &plane));
        }
        if !low.triangles.is_empty() {
            lower.push(Piece::from_half(low, &plane));
        }
    }
    Ok((upper, lower))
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
            let transform = instance.transform().then(volume.transform);
            let (low, high) = volume_bounds(transform, volume);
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

fn volume_bounds(matrix: Transform3d, volume: &ProjectVolume) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for &point in volume.mesh.vertices() {
        let point = matrix.transform_point(point);
        for (axis, coordinate) in [point.x, point.y, point.z].into_iter().enumerate() {
            min[axis] = min[axis].min(coordinate);
            max[axis] = max[axis].max(coordinate);
        }
    }
    (min, max)
}

fn intersects(a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])) -> bool {
    (0..3).all(|axis| a.0[axis] < b.1[axis] && a.1[axis] > b.0[axis])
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

impl ProjectObject {
    pub(super) fn cut_groove_multi(
        &self,
        selected_index: usize,
        plane: &CutPlane,
        (groove, placements): (CutGroove, [Option<crate::CutPlacementChoice>; 2]),
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let selected = &self.instances[selected_index];
        let instance_matrix = selected.transform();
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (frame, _) = plane.in_instance_frame(offset);
        let instance_linear = instance_matrix.without_translation();
        let (extent, radius) = object_extent(self)?;
        groove.validate_geometry(extent)?;
        let first = self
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
        let depth_tolerance = f64::from(groove.depth_tolerance as f32);
        let width_tolerance = f64::from(groove.width_tolerance as f32);
        let half_depth = 0.5 * f64::from(depth);
        let side_shift = 0.5 * f64::from(width + depth / flap_angle.tan());
        let groove_width = calculate_groove_width(groove, radius);
        let shifted = |x, z| frame.translated(Point3d::new(x, 0.0, z));
        let at_z = |z| Plane::new(shifted(0.0, z));
        let side = |sign: f64| flap_rotation(sign * f64::from(flap_angle), sign * groove_angle);
        let left_rotation = side(-1.0);
        let right_rotation = side(1.0);
        let isolate_rotation = flap_rotation(std::f64::consts::FRAC_PI_2, 0.0);
        let mut upper_pieces = Vec::new();
        let mut lower_pieces = Vec::new();
        let mut middle = Vec::new();
        for volume in &self.volumes {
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
                transform: instance_linear.then(volume.transform),
            };
            let (shoulder, below) = split_pieces(vec![source], at_z(half_depth))?;
            upper_pieces.extend(shoulder);
            let (strip, lower_shoulder) = split_pieces(below, at_z(-half_depth))?;
            middle.extend(strip);
            lower_pieces.extend(lower_shoulder);
        }
        let gap = groove.gap as f32;
        for index in 0..groove.count {
            let factor = -0.5_f32 * (groove.count - 1) as f32 + index as f32;
            let offset = factor * (gap + groove_width);
            let groove_shifted =
                |x, z| frame.translated(Point3d::new(f64::from(offset) + x, 0.0, z));
            let groove_at_z = |z| Plane::new(groove_shifted(0.0, z));
            let groove_left =
                |shift: f64| Plane::new(groove_shifted(-shift, 0.0).then(left_rotation));
            let groove_right = |shift| Plane::new(groove_shifted(shift, 0.0).then(right_rotation));
            let mut groove_pieces = middle.clone();
            if index != 0 {
                let position = -0.5_f32 * gap - 0.5_f32 * groove_width;
                let (keep, _) = split_pieces(
                    groove_pieces,
                    Plane::new(shifted(f64::from(offset + position), 0.0).then(isolate_rotation)),
                )?;
                groove_pieces = keep;
            }
            if index + 1 != groove.count {
                let position = 0.5_f32 * gap + 0.5_f32 * groove_width;
                let (_, keep) = split_pieces(
                    groove_pieces,
                    Plane::new(shifted(f64::from(offset + position), 0.0).then(isolate_rotation)),
                )?;
                groove_pieces = keep;
            }
            let (left_flap, tongue) = split_pieces(groove_pieces, groove_left(side_shift))?;
            lower_pieces.extend(left_flap);
            let (right_flap, tongue) = split_pieces(tongue, groove_right(side_shift))?;
            lower_pieces.extend(right_flap);
            let (tongue, _) = split_pieces(tongue, groove_at_z(-half_depth + depth_tolerance))?;
            let side_tolerance = side_shift - 0.5 * width_tolerance;
            let (_, tongue) = split_pieces(tongue, groove_left(side_tolerance))?;
            let (_, lower_side) = split_pieces(tongue, groove_right(side_tolerance))?;
            upper_pieces.extend(lower_side);
        }
        let upper_mesh = merge(upper_pieces);
        let lower_mesh = merge(lower_pieces);
        if upper_mesh.triangles.is_empty() || lower_mesh.triangles.is_empty() {
            return Err(SliceError::InvalidInput(
                "the Dovetail groove would keep no result".into(),
            ));
        }
        let upper_name = format!("{}_A", self.name);
        let lower_name = format!("{}_B", self.name);
        let upper_part = CutPart::centered(
            upper_mesh,
            volume_id,
            &self.source_model_path,
            (
                upper_name.clone(),
                ProjectVolumeType::ModelPart,
                Default::default(),
            ),
        );
        let lower_part = CutPart::centered(
            lower_mesh,
            volume_id + 1,
            &self.source_model_path,
            (
                lower_name.clone(),
                ProjectVolumeType::ModelPart,
                Default::default(),
            ),
        );
        let source_matrix = selected.transform();
        let upper_bounds = volume_bounds(
            source_matrix.then(upper_part.volume.transform),
            &upper_part.volume,
        );
        let lower_bounds = volume_bounds(
            source_matrix.then(lower_part.volume.transform),
            &lower_part.volume,
        );
        let mut upper_volumes = vec![upper_part.volume];
        let mut lower_volumes = vec![lower_part.volume];
        let mut next_id = volume_id + 2;
        for volume in &self.volumes {
            if volume.volume_type == ProjectVolumeType::ModelPart {
                continue;
            }
            let bounds = volume_bounds(source_matrix.then(volume.transform), volume);
            if intersects(upper_bounds, bounds) {
                upper_volumes.push(modifier_volume(volume, next_id, volume.transform));
                next_id += 1;
            }
            if intersects(lower_bounds, bounds) {
                lower_volumes.push(modifier_volume(volume, next_id, volume.transform));
                next_id += 1;
            }
        }
        upper_volumes.sort_by_key(volume_rank);
        lower_volumes.sort_by_key(volume_rank);
        let mut results = Vec::new();
        for (side, (choice, mut volumes, name)) in [
            (0usize, (placements[0], upper_volumes, upper_name)),
            (1usize, (placements[1], lower_volumes, lower_name)),
        ] {
            let Some(choice) = choice else {
                continue;
            };
            let mut result = self.cut_result_with(
                object_id + side as u32,
                std::mem::take(&mut volumes),
                CutResultRequest {
                    selected_index,
                    plane,
                    placement: Some((side, choice)),
                    prune: false,
                    label: label + side as u32 * self.instances.len() as u32,
                },
            );
            result.name = name;
            results.push(result);
        }
        Ok(results)
    }
}
