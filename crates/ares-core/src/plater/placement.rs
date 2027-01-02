//! Live placement checks the GUI shows outside `Print::validate`
//! (`GLCanvas3D.cpp:1911-2028,3780-3805`, `Plater.cpp:11422-11436`).

use crate::arrangement::imex_zones::{
    IMEX_PRIMARY_MODE, compute_imex_zone_layout, imex_hull_violates_zones,
};
use crate::plater::convex_hull_2d;
use crate::plater::plate_list::PlateList;
use crate::plater::plate_notices::{self, PlateNotices};
use crate::project::effective_config::types::BoundedResolvedProjectConfig;
use crate::project_slice::{
    PrintVolume, bed_open_edge::infinite_axis_edge,
    gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig,
};
use crate::{Project, ProjectSettings, SliceError, ValidationWarning};

mod extruders;
mod scene;
mod text;
mod tower;

/// Placement notices shown alongside validation (`GLCanvas3D.cpp:3780-3848`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlacementNotices {
    pub object_clashed: Option<String>,
    pub left_extruder_unprintable: Option<String>,
    pub right_extruder_unprintable: Option<String>,
    pub imex_error: Option<String>,
    pub regroup: bool,
    pub plate: PlateNotices,
}

impl PlacementNotices {
    pub fn is_empty(&self) -> bool {
        self.object_clashed.is_none()
            && self.left_extruder_unprintable.is_none()
            && self.right_extruder_unprintable.is_none()
            && self.imex_error.is_none()
            && self.plate.is_empty()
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

fn validation_plate_list(
    scene: &Project,
    project: &Project,
    settings: &ProjectSettings,
    origin: (f64, f64),
    source: usize,
) -> PlateList {
    let mut keys = std::collections::BTreeSet::new();
    if let Some(plate) = project.plates().first() {
        for [object_id, instance_id, _] in plate.instances() {
            if let Some(key) = find_instance(scene, *object_id, *instance_id) {
                keys.insert(key);
            }
        }
    }
    let (width, depth) = crate::project::plate_bounds::plate_dimensions(settings);
    let height = settings.printer.remaining.printable_height.0 as i32;
    let shape = crate::project::plate_bounds::shape(settings);
    let mut list = PlateList::new(vec![keys], (width, depth), height, shape);
    list.plates[0].origin = [origin.0, origin.1];
    list.plates[0].source = Some(source);
    list
}

pub(crate) fn validate_placement(
    scene: &Project,
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<PlacementNotices, SliceError> {
    let settings = &resolved.views.full;
    let is_bbl = resolved.is_bbl;
    let config = DynamicPrintConfig::new(settings)?;
    let source = project.current_plate_index();
    let origin = project.plate_origin();
    let edge = infinite_axis_edge(&settings.printer.remaining);
    let print_volume = PrintVolume::from_settings(settings, origin, edge)?;
    let scene_notices = scene::collect(scene, &config, origin, &print_volume)?;
    let shape = crate::project::plate_bounds::shape(settings);
    let extents = crate::arrangement::imex::BoundingBoxf {
        min: [shape.0[0] + origin.0, shape.0[1] + origin.1],
        max: [shape.1[0] + origin.0, shape.1[1] + origin.1],
    };
    let process_mode = config.option("imex_parallel_mode").text().to_owned();
    let plate_mode = project
        .plate_imex_mode(source)
        .filter(|mode| !mode.is_empty())
        .unwrap_or(IMEX_PRIMARY_MODE);
    let zones = compute_imex_zone_layout(&config, plate_mode, &process_mode, extents);
    let mut plate_list = validation_plate_list(scene, project, settings, origin, source);
    plate_list.plates[0].print_sequence = project.saved_plate_sequence(source);
    let plate = plate_notices::collect(plate_notices::CollectInput {
        project,
        scene,
        settings,
        is_bbl,
        full_config: &config,
        plate_list: &plate_list,
        zones: std::slice::from_ref(&zones),
    })?;
    let mut notices = PlacementNotices {
        regroup: is_bbl,
        plate,
        ..PlacementNotices::default()
    };
    scene::apply_partly(scene, &scene_notices, &mut notices);
    if scene_notices.extruder_count > 1 && !scene_notices.objects_unprintable.is_empty() {
        extruders::apply(extruders::ExtruderInputs {
            project,
            scene,
            settings,
            is_bbl,
            config: &config,
            source,
            extruder_count: scene_notices.extruder_count,
            objects_unprintable: &scene_notices.objects_unprintable,
            unprintable_by_extruder: &scene_notices.unprintable_by_extruder,
            notices: &mut notices,
        });
    }
    let keys = plate_keys(project, 0);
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
    if notices.imex_error.is_none() {
        notices.imex_error = tower::tower_imex(
            &tower::TowerContext {
                project,
                settings,
                is_bbl,
                used_filaments: &resolved.usage.supported_used_filaments,
                config: &config,
                plate_keys: &keys,
                source,
                print_sequence: plate_list.plates[0].print_sequence,
                origin,
            },
            &zones,
        )?
        .map(str::to_owned);
    }
    Ok(notices)
}
