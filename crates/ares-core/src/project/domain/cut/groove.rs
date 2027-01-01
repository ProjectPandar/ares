//! `CutUtils.cpp::perform_with_groove` for one groove.

pub(super) use super::groove_piece::calculate_groove_width;
use super::groove_piece::{Piece, Plane, TrimSide, flap_rotation, inverse_rotation, merge};
use super::{
    CutMesh, CutPart, Point3d, ProjectInstance, ProjectObject, ProjectVolume, Transform3d,
    placed_min_z,
};
use crate::{CutGroove, SliceError, plater::transformation};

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
        instance: &ProjectInstance,
        volume: &ProjectVolume,
        (frame, groove, rotations): (Transform3d, CutGroove, [Option<Transform3d>; 2]),
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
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
        groove.validate_geometry(extent)?;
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
            transform: source_transform,
        };
        let radius = (0.5
            * extent
                .into_iter()
                .map(|size| size.powi(2))
                .sum::<f64>()
                .sqrt()) as f32;
        if !admission::lines_hit(&source.mesh, source_transform, frame, radius, groove) {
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

        let [upper_shoulder, below] = source.split(at_z(half_depth))?;
        let [strip, lower_shoulder] = below.split(at_z(-half_depth))?;
        let mut upper_pieces = vec![upper_shoulder];
        let mut lower_pieces = vec![lower_shoulder];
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
            let mut groove_piece = strip.clone();
            if index != 0 {
                let position = -0.5_f32 * gap - 0.5_f32 * groove_width;
                let [keep, _] = groove_piece.split(Plane::new(
                    shifted(f64::from(offset + position), 0.0).then(isolate_rotation),
                ))?;
                groove_piece = keep;
            }
            if index + 1 != groove.count {
                let position = 0.5_f32 * gap + 0.5_f32 * groove_width;
                let [_, keep] = groove_piece.split(Plane::new(
                    shifted(f64::from(offset + position), 0.0).then(isolate_rotation),
                ))?;
                groove_piece = keep;
            }
            let [left_flap, tongue] = groove_piece.split(groove_left(side_shift))?;
            let [right_flap, tongue] = tongue.split(groove_right(side_shift))?;
            let tongue =
                tongue.trim(groove_at_z(-half_depth + depth_tolerance), TrimSide::Upper)?;
            let side_tolerance = side_shift - 0.5 * width_tolerance;
            let tongue = tongue.trim(groove_left(side_tolerance), TrimSide::Lower)?;
            let tongue = tongue.trim(groove_right(side_tolerance), TrimSide::Lower)?;
            upper_pieces.push(tongue);
            lower_pieces.extend([left_flap, right_flap]);
        }

        let halves = [merge(upper_pieces), merge(lower_pieces)];
        Ok(halves
            .into_iter()
            .zip(rotations)
            .enumerate()
            .filter_map(|(side, (mesh, rotation))| {
                let rotation = rotation?;
                let side = side as u32;
                let suffix = if side == 0 { "_A" } else { "_B" };
                let name = format!("{}{suffix}", self.name);
                // The final merged solid gets the result object's name and fresh volume config.
                let mut part = CutPart::centered(
                    mesh,
                    volume_id + side,
                    &volume.source_model_path,
                    (name.clone(), volume.volume_type, Default::default()),
                );
                // Deleting the last unmerged volume folds the remaining component's
                // translation into the instance (`ModelObject::delete_volume`).
                let center = part
                    .volume
                    .transform
                    .transform_point(Point3d::new(0.0, 0.0, 0.0));
                let center = rotation.transform_point(center);
                part.volume
                    .set_transform_and_preparation(Transform3d::IDENTITY);
                part.volume.paint_origin = Some(center);
                let min_z = placed_min_z(&part.volume, rotation);
                let mut result = self.cut_object(
                    instance,
                    vec![part.volume],
                    (object_id + side, label + side),
                    (rotation, min_z),
                );
                let offset = Point3d::new(center.x, center.y, 0.0);
                for instance in result
                    .instances
                    .iter_mut()
                    .chain(&mut result.import_instances)
                {
                    instance.transform = instance.transform.pretranslated(offset);
                }
                result.name = name;
                Some(result)
            })
            .collect())
    }
}
