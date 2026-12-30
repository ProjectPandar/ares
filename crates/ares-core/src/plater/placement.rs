//! Live placement checks the GUI shows outside `Print::validate`
//! (`GLCanvas3D.cpp:1911-2028,3780-3805`, `Plater.cpp:11422-11436`).

use std::collections::{BTreeMap, BTreeSet};

use crate::arrangement::imex_zones::{
    IMEX_PRIMARY_MODE, compute_imex_zone_layout, imex_hull_violates_zones,
};
use crate::plater::convex_hull_2d;
use crate::plater::volume_extruders;
use crate::project::effective_config::types::BoundedResolvedProjectConfig;
use crate::project_slice::{
    ObjectState, PrintVolume, bed_open_edge::infinite_axis_edge,
    gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig,
};
use crate::{Project, ProjectSettings, ProjectVolume, SliceError, ValidationWarning};

mod extruders;
mod text;
mod tower;

/// Placement notices shown alongside validation (`GLCanvas3D.cpp:3780-3848`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlacementNotices {
    pub object_clashed: Option<String>,
    pub left_extruder_unprintable: Option<String>,
    pub right_extruder_unprintable: Option<String>,
    pub prime_tower_outside: bool,
    pub imex_error: Option<String>,
    pub regroup: bool,
}

impl PlacementNotices {
    pub fn is_empty(&self) -> bool {
        self.object_clashed.is_none()
            && self.left_extruder_unprintable.is_none()
            && self.right_extruder_unprintable.is_none()
            && !self.prime_tower_outside
            && self.imex_error.is_none()
    }
}

/// Validation warnings plus the placement checks the window adds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlateValidationOutcome {
    pub warnings: Vec<ValidationWarning>,
    pub placement: PlacementNotices,
}

type InstanceKey = (usize, usize);

fn find_instance(project: &Project, object_id: u32, instance_id: u32) -> Option<InstanceKey> {
    project
        .objects()
        .iter()
        .enumerate()
        .find_map(|(object, item)| {
            (item.id() == object_id)
                .then(|| {
                    item.instances()
                        .iter()
                        .position(|instance| instance.instance_id() == instance_id)
                })
                .flatten()
                .map(|instance| (object, instance))
        })
}

fn plate_keys(project: &Project, plate_index: usize) -> Vec<InstanceKey> {
    project
        .plates()
        .get(plate_index)
        .into_iter()
        .flat_map(|plate| plate.instances())
        .filter_map(|[object, instance, _]| find_instance(project, *object, *instance))
        .collect()
}

fn model_parts(object: &crate::ProjectObject) -> impl Iterator<Item = &ProjectVolume> {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
}

pub(crate) fn validate_placement(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<PlacementNotices, SliceError> {
    validate_placement_with(
        project,
        &resolved.views.full,
        resolved.is_bbl,
        &resolved.usage.supported_used_filaments,
    )
}

pub(crate) fn validate_placement_with(
    project: &Project,
    settings: &ProjectSettings,
    is_bbl: bool,
    used_filaments: &[usize],
) -> Result<PlacementNotices, SliceError> {
    validate_placement_plate(
        project,
        settings,
        is_bbl,
        used_filaments,
        (0, project.current_plate_index(), project.plate_origin()),
    )
}

pub(crate) fn validate_full_project_placement(
    project: &Project,
    settings: &ProjectSettings,
    is_bbl: bool,
    used_filaments: &[usize],
    plate_index: usize,
) -> Result<PlacementNotices, SliceError> {
    let count = project.plates().len();
    if plate_index >= count {
        return Ok(PlacementNotices::default());
    }
    let cols = crate::project::plate_bounds::compute_colum_count(count);
    let origin = crate::project::plate_bounds::plate_origin_at(
        plate_index,
        cols,
        crate::project::plate_bounds::plate_dimensions(settings),
    );
    validate_placement_plate(
        project,
        settings,
        is_bbl,
        used_filaments,
        (plate_index, plate_index, origin),
    )
}

fn validate_placement_plate(
    project: &Project,
    settings: &ProjectSettings,
    is_bbl: bool,
    used_filaments: &[usize],
    (plate_index, source, (origin_x, origin_y)): (usize, usize, (f64, f64)),
) -> Result<PlacementNotices, SliceError> {
    let mut notices = PlacementNotices {
        regroup: is_bbl,
        ..PlacementNotices::default()
    };
    let keys = plate_keys(project, plate_index);
    if keys.is_empty() {
        return Ok(notices);
    }
    let config = DynamicPrintConfig::new(settings)?;
    let edge = infinite_axis_edge(&settings.printer.remaining);
    let print_volume = PrintVolume::from_settings(settings, (origin_x, origin_y), edge)?;

    let extruder_count = settings.printer.remaining.extruder_printable_area.0.len();
    let mut unprintable_by_extruder: Vec<BTreeSet<i32>> = vec![BTreeSet::new(); extruder_count];
    let mut objects_unprintable: BTreeMap<usize, BTreeMap<i32, BTreeSet<i32>>> = BTreeMap::new();
    let mut partly_names: Vec<String> = Vec::new();

    for &(object_index, instance_index) in &keys {
        let object = &project.objects()[object_index];
        let instance = &object.instances()[instance_index];
        let matrix = instance.transform();
        let mut colliding = false;
        let mut has_inside = false;
        let mut has_outside = false;
        for volume in model_parts(object) {
            let volume_matrix = matrix.then(volume.transform());
            let state = print_volume.volume_state(volume, volume_matrix);
            let extruder_inside = if state == ObjectState::Inside {
                print_volume.extruder_inside(volume, volume_matrix)
            } else {
                None
            };
            let limited = state == ObjectState::Inside
                && extruder_inside
                    .as_ref()
                    .is_some_and(|inside| inside.iter().any(|&inside| !inside));
            if let Some(inside) = extruder_inside.filter(|_| limited) {
                record_limited(
                    object_index,
                    mixed_volume_filaments(object, volume, &config),
                    inside,
                    &mut unprintable_by_extruder,
                    &mut objects_unprintable,
                );
            }
            match state {
                ObjectState::Inside => has_inside = true,
                ObjectState::Colliding => {
                    colliding = true;
                    has_inside = true;
                    has_outside = true;
                }
                ObjectState::Outside => has_outside = true,
                ObjectState::Below => {}
            }
            if limited {
                has_inside = true;
            }
        }
        if instance.printable()
            && (colliding || (has_inside && has_outside))
            && !partly_names.contains(&object.name().to_owned())
        {
            partly_names.push(object.name().to_owned());
        }
    }
    if !partly_names.is_empty() {
        notices.object_clashed = Some(text::object_clashed(&partly_names));
    }
    if extruder_count > 1 && !objects_unprintable.is_empty() {
        extruders::apply(extruders::ExtruderInputs {
            project,
            settings,
            is_bbl,
            config: &config,
            source,
            extruder_count,
            objects_unprintable: &objects_unprintable,
            unprintable_by_extruder: &unprintable_by_extruder,
            notices: &mut notices,
        });
    }

    let shape = crate::project::plate_bounds::shape(settings);
    let extents = crate::arrangement::imex::BoundingBoxf {
        min: [shape.0[0] + origin_x, shape.0[1] + origin_y],
        max: [shape.1[0] + origin_x, shape.1[1] + origin_y],
    };
    let process_mode = config.option("imex_parallel_mode").text().to_owned();
    let plate_mode = project
        .plate_imex_mode(source)
        .filter(|mode| !mode.is_empty())
        .unwrap_or(IMEX_PRIMARY_MODE);
    let zones = compute_imex_zone_layout(&config, plate_mode, &process_mode, extents);
    if !zones.secondary_zone_boxes.is_empty() || !zones.collision_zones.is_empty() {
        for &(object_index, instance_index) in &keys {
            let object = &project.objects()[object_index];
            let hull = convex_hull_2d(object, object.instances()[instance_index].transform());
            if imex_hull_violates_zones(&zones.secondary_zone_boxes, &hull)
                || imex_hull_violates_zones(&zones.collision_zones, &hull)
            {
                notices.imex_error = Some(text::IMEX_OBJECT.to_owned());
                break;
            }
        }
    }
    let (imex_tower, tower_outside) = tower::tower_imex_or_outside(
        &tower::TowerContext {
            project,
            settings,
            is_bbl,
            used_filaments,
            config: &config,
            plate_keys: &keys,
            source,
            origin: (origin_x, origin_y),
        },
        &zones,
    )?;
    if notices.imex_error.is_none() {
        notices.imex_error = imex_tower.map(str::to_owned);
    }
    notices.prime_tower_outside = tower_outside;
    Ok(notices)
}

fn record_limited(
    object_index: usize,
    filaments: Vec<i32>,
    inside: Vec<bool>,
    unprintable_by_extruder: &mut [BTreeSet<i32>],
    objects_unprintable: &mut BTreeMap<usize, BTreeMap<i32, BTreeSet<i32>>>,
) {
    for (extruder, inside) in inside.into_iter().enumerate() {
        if inside || extruder >= unprintable_by_extruder.len() {
            continue;
        }
        let entry = objects_unprintable
            .entry(object_index)
            .or_default()
            .entry(extruder as i32 + 1)
            .or_default();
        for &filament in &filaments {
            unprintable_by_extruder[extruder].insert(filament);
            entry.insert(filament);
        }
    }
}

fn mixed_volume_filaments(
    object: &crate::ProjectObject,
    volume: &ProjectVolume,
    config: &DynamicPrintConfig,
) -> Vec<i32> {
    let mut filaments = volume_extruders(object, volume);
    let mixed = config.option("filament_is_mixed");
    if mixed.bools().iter().any(|&value| value) {
        let components = config.option("filament_mixed_components");
        let slots: Vec<u32> = filaments
            .iter()
            .filter(|&&id| id >= 1)
            .map(|&id| id as u32 - 1)
            .collect();
        filaments = crate::project_slice::gcode_emit::wipe_tower_estimate::expand_mixed_filaments(
            &slots,
            mixed.bools(),
            components.strings(),
        )
        .into_iter()
        .map(|id| id as i32 + 1)
        .collect();
    }
    filaments
}
