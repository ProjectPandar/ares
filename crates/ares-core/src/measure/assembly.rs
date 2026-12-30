use super::types::{AssemblyAction, SurfaceFeature, SurfaceFeatureType, Vec3};

pub fn get_assembly_action(a: &SurfaceFeature, b: &SurfaceFeature) -> AssemblyAction {
    let mut action = AssemblyAction::default();
    let (f1, f2) = (a, b);
    if f1.get_type() != SurfaceFeatureType::Plane {
        return action;
    }
    action.can_set_feature_1_reverse_rotation = true;
    if f2.get_type() != SurfaceFeatureType::Plane {
        return action;
    }
    let (_idx1, normal1, pt1) = f1.get_plane();
    let (_idx2, normal2, pt2) = f2.get_plane();
    action.can_set_to_center_coincidence = true;
    action.can_set_feature_2_reverse_rotation = true;
    if !super::types::are_parallel_vec(normal1, normal2) {
        action.can_set_to_parallel = true;
        action.angle_radian = normal2.dot(normal1.scale(-1.0)).clamp(-1.0, 1.0).acos() as f32;
        return action;
    }
    action.can_set_to_parallel = false;
    action.has_parallel_distance = true;
    action.can_around_center_of_faces = true;
    let mut proj_pt2 = Vec3::ZERO;
    super::types::get_point_projection_to_plane(pt2, pt1, normal1, &mut proj_pt2);
    let diff = pt2.minus(proj_pt2);
    let magnitude = diff.norm() as f32;
    action.parallel_distance = if diff.dot(normal1) < 0.0 {
        -magnitude
    } else {
        magnitude
    };
    action.angle_radian = 0.0;
    action
}
