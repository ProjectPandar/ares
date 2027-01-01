use super::*;
use crate::{PlaterSession, Point3d, Transform3d};

const SCALED_ROTATED: &[u8] =
    include_bytes!("../../../../../../tests/parity/fix-model-info/scaled-rotated.3mf");
const NON_ROUND: &[u8] =
    include_bytes!("../../../../../../tests/parity/fix-model-info/non-round.3mf");
const MODIFIER: &[u8] =
    include_bytes!("../../../../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");

fn reference_merge_bounds(
    min: &mut [f64; 3],
    max: &mut [f64; 3],
    part: &crate::ProjectVolume,
    matrix: Transform3d,
) {
    let mut merge = |point: Point3d| {
        let point = matrix.transform_point(point);
        for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    };
    if let Some(hull) = part.mesh().convex_hull_3d() {
        for vertex in &hull.vertices {
            merge(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
        }
    } else {
        for vertex in part.mesh().vertices() {
            merge(*vertex);
        }
    }
}

fn reference_report(
    session: &PlaterSession,
    object: usize,
    instance: usize,
    volume: Option<usize>,
) -> ObjectInfoReport {
    let item = &session.project().objects()[object];
    let instance_transform = item.instances()[instance].transform();
    if let Some(volume) = volume {
        let part = &item.volumes()[volume];
        let matrix = instance_transform.then(part.transform());
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        reference_merge_bounds(&mut min, &mut max, part, matrix);
        let volume_value =
            f64::from(part.mesh().stats_volume()) * matrix.linear_determinant().abs();
        line(
            format!("Part name: {}\n", part.name()),
            LineMetrics {
                face_count: part.mesh().triangles().len(),
                size: size_from(min, max),
                volume_value,
                health: part.mesh_health(),
                repair: Some(ObjectInfoRepair {
                    object,
                    volume: Some(volume),
                }),
            },
            false,
        )
    } else {
        let mut face_count = 0;
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for part in item
            .volumes()
            .iter()
            .filter(|part| part.volume_type() == ProjectVolumeType::ModelPart)
        {
            face_count += part.mesh().triangles().len();
            let matrix = instance_transform.then(part.transform());
            reference_merge_bounds(&mut min, &mut max, part, matrix);
        }
        let first_transform = item
            .instances()
            .first()
            .map(crate::ProjectInstance::transform)
            .unwrap_or(Transform3d::IDENTITY);
        let mut volume_value = 0.0_f32;
        for part in item
            .volumes()
            .iter()
            .filter(|part| part.volume_type() == ProjectVolumeType::ModelPart)
        {
            let matrix = first_transform.then(part.transform());
            volume_value +=
                (f64::from(part.mesh().stats_volume()) * matrix.linear_determinant().abs()) as f32;
        }
        line(
            format!("Object name: {}\n", item.name()),
            LineMetrics {
                face_count,
                size: size_from(min, max),
                volume_value: f64::from(volume_value),
                health: item.mesh_health(),
                repair: Some(ObjectInfoRepair {
                    object,
                    volume: None,
                }),
            },
            false,
        )
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as u32
    }

    fn angle(&mut self) -> f64 {
        let unit = f64::from(self.next()) / f64::from(u32::MAX);
        (unit * 2.0 - 1.0) * std::f64::consts::PI
    }
}

#[test]
fn object_info_texts_match_the_hull_reference_after_fifty_rotations() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for bytes in [SCALED_ROTATED, NON_ROUND] {
        let mut session = PlaterSession::load(bytes.to_vec()).unwrap();
        for _ in 0..50 {
            let rotation = [rng.angle(), rng.angle(), rng.angle()];
            session.rotate_instance(0, 0, rotation).unwrap();
            let actual = session.object_info(0, 0, None).unwrap();
            let expected = reference_report(&session, 0, 0, None);
            assert_eq!(actual.text, expected.text, "rotation {rotation:?}");
        }
    }
    let mut session = PlaterSession::load(MODIFIER.to_vec()).unwrap();
    for _ in 0..50 {
        let rotation = [rng.angle(), rng.angle(), rng.angle()];
        session.rotate_instance(0, 0, rotation).unwrap();
        let actual = session.object_info(0, 0, None).unwrap();
        let expected = reference_report(&session, 0, 0, None);
        assert_eq!(actual.text, expected.text, "modifier rotation {rotation:?}");
    }
}
