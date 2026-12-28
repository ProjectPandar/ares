use super::instance_bounding_box;
use crate::Project;
use crate::plater::PlaterSession;

const ASSEMBLE_MODIFIER_BOUNDS: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-cut/assemble-modifier-bounds.3mf");
const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-cut/align-front-two-objects.3mf");

fn direct_bbox(project: &Project, (object, instance): (usize, usize)) -> ([f64; 3], [f64; 3]) {
    let object = &project.objects()[object];
    let transform = object.instances()[instance].transform();
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in object.volumes() {
        if volume.volume_type() != crate::ProjectVolumeType::ModelPart {
            continue;
        }
        let matrix = transform.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(*vertex);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                bbox.0[axis] = bbox.0[axis].min(value);
                bbox.1[axis] = bbox.1[axis].max(value);
            }
        }
    }
    bbox
}

fn assert_matches_vertex_scan(session: &PlaterSession) {
    let project = session.project();
    for (object, item) in project.objects().iter().enumerate() {
        for instance in 0..item.instances().len() {
            let key = (object, instance);
            assert_eq!(
                instance_bounding_box(project, key),
                direct_bbox(project, key),
                "instance {key:?}"
            );
        }
    }
}

#[test]
fn axis_aligned_cached_bounds_equal_vertex_scan() {
    let session = PlaterSession::load(ASSEMBLE_MODIFIER_BOUNDS.to_vec()).unwrap();
    assert_matches_vertex_scan(&session);
}

#[test]
fn rotated_bounds_equal_vertex_scan_exactly() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    session.rotate_instance(0, 0, [0.41, 0.27, 0.63]).unwrap();
    assert_matches_vertex_scan(&session);
}
