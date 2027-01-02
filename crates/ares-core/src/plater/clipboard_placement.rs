//! Paste placement (`Selection.cpp:3293-3362`) and the post-paste grounding
//! (`Plater.cpp:22339-22364`).

use super::clipboard_grid::{self, BBox};
use super::selection;
use super::{PlaterSession, transformation};
use crate::{ProjectObject, ProjectVolumeType, SliceError};

fn object_instance_bbox(object: &ProjectObject, instance: usize) -> BBox {
    let transform = object.instances()[instance].transform();
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let matrix = transform.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(*vertex);
            merge(&mut bbox, [point.x, point.y, point.z]);
        }
    }
    bbox
}

fn merge(bbox: &mut BBox, point: [f64; 3]) {
    for (axis, value) in point.into_iter().enumerate() {
        bbox.0[axis] = bbox.0[axis].min(value);
        bbox.1[axis] = bbox.1[axis].max(value);
    }
}

/// `Selection::paste_objects_from_clipboard` (`Selection.cpp:3293-3362`) for whole objects:
/// append each clipboard object, place the clone on the current plate, ground it and register
/// every instance with the plate list.
pub(super) fn paste_objects(
    session: &mut PlaterSession,
    src_objects: &[ProjectObject],
) -> Result<(), SliceError> {
    let build_volume = clipboard_grid::build_volume(session);
    let bed_center = clipboard_grid::center(&build_volume);
    let mut shift_all = [0.0; 2];
    if src_objects.len() > 1 {
        let mut bbox_all = object_instance_bbox(&src_objects[0], 0);
        for object in &src_objects[1..] {
            let bbox = object_instance_bbox(object, 0);
            merge(&mut bbox_all, [bbox.0[0], bbox.0[1], bbox.0[2]]);
            merge(&mut bbox_all, [bbox.1[0], bbox.1[1], bbox.1[2]]);
        }
        let (width, depth) = (bbox_all.1[0] - bbox_all.0[0], bbox_all.1[1] - bbox_all.0[1]);
        if width < depth {
            shift_all = [width, 0.0];
        } else {
            shift_all = [0.0, depth];
        }
    }
    let first_offset = transformation::get_offset(src_objects[0].instances()[0].transform());
    let mut empty_cell_all = [0.0f32; 2];
    for (index, src_object) in src_objects.iter().enumerate() {
        let identify = session.next_identify_id();
        let appended = session
            .project
            .append_clipboard_object(src_object, identify);
        let bbox = object_instance_bbox(src_object, 0);
        let in_current = clipboard_grid::intersects(session, &bbox);
        let start_point = if in_current {
            [0.5 * (bbox.0[0] + bbox.1[0]), 0.5 * (bbox.0[1] + bbox.1[1])]
        } else {
            [bed_center[0], bed_center[1]]
        };
        let source_offset = transformation::get_offset(src_object.instances()[0].transform());
        let start_offset = if in_current {
            source_offset
        } else {
            bed_center
        };
        let step = [
            (bbox.1[0] - bbox.0[0] + 1.0) as f32,
            (bbox.1[1] - bbox.0[1] + 1.0) as f32,
        ];
        let start = [start_point[0] as f32, start_point[1] as f32];
        let displacement = if shift_all[0] != 0.0 || shift_all[1] != 0.0 {
            if index == 0 {
                empty_cell_all =
                    clipboard_grid::nearest_empty_cell(session, &build_volume, start, step);
            }
            let instance_shift = [
                source_offset[0] - first_offset[0],
                source_offset[1] - first_offset[1],
            ];
            [
                shift_all[0] + f64::from(empty_cell_all[0]) + instance_shift[0],
                shift_all[1] + f64::from(empty_cell_all[1]) + instance_shift[1],
                start_offset[2],
            ]
        } else {
            let point_offset = [
                start_offset[0] - start_point[0],
                start_offset[1] - start_point[1],
            ];
            let empty_cell =
                clipboard_grid::nearest_empty_cell(session, &build_volume, start, step);
            [
                f64::from(empty_cell[0]) + point_offset[0],
                f64::from(empty_cell[1]) + point_offset[1],
                start_offset[2],
            ]
        };
        session
            .project
            .place_clipboard_object(appended, displacement);
        let min_z = selection::instance_min_z(&session.project, (appended, 0));
        if min_z >= selection::SINKING_Z_THRESHOLD {
            session.project.ensure_objects_on_bed(&[appended]);
        }
        let instances = session.project.objects()[appended].instances().len();
        for instance in 0..instances {
            if instance == 0 {
                session.notify_instance_update((appended, instance), true)?;
            } else {
                session.register_instance_update((appended, instance));
            }
        }
    }
    Ok(())
}
