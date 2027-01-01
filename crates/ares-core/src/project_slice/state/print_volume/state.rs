use super::super::PlateValidation;
use super::bounds::transformed_hull_bounds;
use super::object_state::ObjectStateOptions;
use super::{Circle, ObjectState, PrintVolume, SCENE_EPSILON};
use crate::bed_shape::classify::point_in_convex;
use crate::{
    Project, ProjectObject, ProjectVolume, ProjectVolumeType, SliceError, Transform3d,
    project::InstancePvs,
};

impl PrintVolume {
    /// `BuildVolume::volume_state_bbox` (`BuildVolume.cpp:429-440`): bbox
    /// containment with `SceneEpsilon` inflation, `m_max_print_height == 0.0`
    /// raising the ceiling to `DBL_MAX`, `ignore_bottom` lowering `min.z` to
    /// `-DBL_MAX`, and `:437` testing `build_volume.max.z() <= -SceneEpsilon`.
    pub(super) fn volume_state_bbox(
        &self,
        bbox_min: [f64; 3],
        bbox_max: [f64; 3],
        min: [f64; 2],
        max: [f64; 2],
    ) -> ObjectState {
        let mut inflated = [
            [min[0] - SCENE_EPSILON, min[1] - SCENE_EPSILON],
            [max[0] + SCENE_EPSILON, max[1] + SCENE_EPSILON],
        ];
        let (lower, upper) = inflated.split_at_mut(1);
        crate::project_slice::bed_open_edge::open_edge(
            &mut lower[0],
            &mut upper[0],
            self.open_edge,
        );
        let z_max = if self.max_z == f64::MAX {
            f64::MAX
        } else {
            self.max_z + SCENE_EPSILON
        };
        if z_max <= -SCENE_EPSILON {
            return ObjectState::Below;
        }
        let contains = bbox_min[0] >= inflated[0][0]
            && bbox_min[1] >= inflated[0][1]
            && bbox_max[0] <= inflated[1][0]
            && bbox_max[1] <= inflated[1][1]
            && bbox_max[2] <= z_max;
        if contains {
            return ObjectState::Inside;
        }
        let intersects = bbox_min[0] <= inflated[1][0]
            && bbox_min[1] <= inflated[1][1]
            && bbox_max[0] >= inflated[0][0]
            && bbox_max[1] >= inflated[0][1]
            && bbox_min[2] <= z_max;
        if intersects {
            return ObjectState::Colliding;
        }
        ObjectState::Outside
    }
}

/// `Model::update_print_volume_state` (`Model.cpp:839-852` at v2.5.0-beta `345efec64`) through
/// `ModelObject::update_instances_print_volume_state` (`:2548-2562`): every instance stores its
/// `calc_print_volume_state`, and the inside ones are counted.
pub(crate) fn update_print_volume_state(project: &mut Project) -> Result<usize, SliceError> {
    let volume = PrintVolume::new(project)?;
    update_print_volume_state_with(project, &volume)
}

fn update_print_volume_state_with(
    project: &mut Project,
    volume: &PrintVolume,
) -> Result<usize, SliceError> {
    let states: Vec<Vec<InstancePvs>> = project
        .objects()
        .iter()
        .map(|object| {
            let parts = contributing_parts(object);
            object
                .instances()
                .iter()
                .map(|instance| calc_print_volume_state(&parts, instance.transform(), volume))
                .collect()
        })
        .collect();
    let mut count = 0;
    for (object, states) in states.into_iter().enumerate() {
        for (instance, state) in states.into_iter().enumerate() {
            count += usize::from(state == InstancePvs::Inside);
            project.set_instance_print_volume_state(object, instance, state);
        }
    }
    Ok(count)
}

pub(crate) fn check_volume_gate(
    project: &mut Project,
    validation: &PlateValidation,
) -> Result<(), SliceError> {
    let inside_count = update_print_volume_state(project)?;
    check_volume_inside(project, validation, inside_count)
}

pub(crate) fn check_volume_gate_with_settings(
    project: &mut Project,
    validation: &PlateValidation,
    settings: &crate::ProjectSettings,
) -> Result<(), SliceError> {
    let edge = crate::project_slice::bed_open_edge::infinite_axis_edge(&settings.printer.remaining);
    let volume = PrintVolume::from_settings(settings, project.plate_origin(), edge)?;
    let inside_count = update_print_volume_state_with(project, &volume)?;
    check_volume_inside(project, validation, inside_count)
}

fn check_volume_inside(
    project: &Project,
    validation: &PlateValidation,
    inside_count: usize,
) -> Result<(), SliceError> {
    let plate_id = project.first_plate_id();
    if inside_count == 0 {
        return Err(if validation.arranged_without_rotations {
            SliceError::EmptyVolumeAfterUnrotatedArrange {
                plate_index: plate_id,
            }
        } else {
            SliceError::EmptyVolumeBeforeApply
        });
    }
    // OrcaSlicer.cpp:6580–6589,6670–6673: fresh IDs match together after the volume gate.
    if validation.skip_fresh_stl {
        return Err(SliceError::NoPrintableObjectsAfterSkip {
            skipped: inside_count,
        });
    }
    Ok(())
}

/// `PartPlate::check_outside`'s sinking test (`PartPlate.cpp:4565-4572` at v2.5.0-beta
/// `345efec64`): the instance partly outside the build volume of the plate at `origin`.
pub(crate) fn instance_partly_outside(
    project: &Project,
    origin: (f64, f64),
    (object, instance): (usize, usize),
    open_edge: Option<crate::project_slice::bed_open_edge::BedOpenEdge>,
) -> Result<bool, SliceError> {
    let volume = PrintVolume::at_with_edge(project, origin, open_edge)?;
    let object = &project.objects()[object];
    let transform = object.instances()[instance].transform();
    let parts = contributing_parts(object);
    Ok(calc_print_volume_state(&parts, transform, &volume) == InstancePvs::PartlyOutside)
}

// Model.cpp:3981–3989 checks the local hull box before applying either transform.
// All instances of this object share the same local geometry.
fn contributing_parts(object: &ProjectObject) -> Vec<&ProjectVolume> {
    object
        .volumes()
        .iter()
        .filter(|part| part.volume_type() == ProjectVolumeType::ModelPart)
        .filter(|part| has_local_extent(part.mesh()))
        .collect()
}

fn has_local_extent(mesh: &crate::ProjectMesh) -> bool {
    let Some(hull) = mesh.convex_hull_3d() else {
        return false;
    };
    hull.vertices.first().is_some_and(|first| {
        (0..3).all(|axis| hull.vertices.iter().any(|p| p[axis] != first[axis]))
    })
}

/// `ModelInstance::calc_print_volume_state` (`Model.cpp:3973–4031`):
/// aggregates per-volume ObjectState into an instance-level PVS.
/// Inside requires every model-part volume to be Inside (no OUTSIDE flag);
/// Below volumes do not prevent Inside.
fn calc_print_volume_state(
    parts: &[&ProjectVolume],
    transform: Transform3d,
    volume: &PrintVolume,
) -> InstancePvs {
    let mut has_inside = false;
    let mut has_outside = false;
    for vol in parts {
        let matrix = transform.then(vol.transform());
        let hull = vol
            .mesh()
            .convex_hull_3d()
            .expect("contributing part has a local convex hull");
        let (hull_min, hull_max) = transformed_hull_bounds(hull, matrix);
        let state = calc_volume_state(volume, vol, matrix, (hull_min, hull_max));
        match state {
            ObjectState::Inside | ObjectState::Limited => has_inside = true,
            ObjectState::Outside => has_outside = true,
            // Below does not prevent Inside (`Model.cpp:4021–4023`).
            ObjectState::Below => {}
            // Colliding sets both flags (`Model.cpp:4024–4026`).
            ObjectState::Colliding => {
                has_inside = true;
                has_outside = true;
            }
        }
    }
    match (has_inside, has_outside) {
        (true, false) => InstancePvs::Inside,
        (false, true) => InstancePvs::FullyOutside,
        (true, true) => InstancePvs::PartlyOutside,
        (false, false) => InstancePvs::FullyOutside,
    }
}

fn calc_volume_state(
    volume: &PrintVolume,
    vol: &ProjectVolume,
    matrix: Transform3d,
    (hull_min, hull_max): ([f64; 3], [f64; 3]),
) -> ObjectState {
    volume.mesh_state(
        vol,
        matrix,
        (hull_min, hull_max),
        ObjectStateOptions {
            use_hull: false,
            may_be_below_bed: true,
            convex: false,
        },
    )
}
