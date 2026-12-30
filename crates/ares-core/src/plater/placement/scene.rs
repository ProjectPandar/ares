//! `GLVolumeCollection::check_outside_state` (`3DScene.cpp:1442-1795`):
//! every scene model-part volume is tested against the selected plate.

use std::collections::{BTreeMap, BTreeSet};

use super::PlacementNotices;
use crate::bed_exclusion::{
    BedExcludeRegion, get_bed_excluded_regions_by_extruder, has_bed_exclude_volumes,
    model_part_intersects_region,
};
use crate::geometry::{Point, Polygon};
use crate::project_slice::gcode_emit::wipe_tower_estimate::{
    config::DynamicPrintConfig, expand_mixed_filaments,
};
use crate::project_slice::{ObjectState, PrintVolume};
use crate::{Project, ProjectObject, ProjectVolume, ProjectVolumeType};

#[derive(Default)]
pub(super) struct SceneNotices {
    pub(super) partly_objects: Vec<usize>,
    pub(super) objects_unprintable: BTreeMap<usize, BTreeMap<i32, BTreeSet<i32>>>,
    pub(super) unprintable_by_extruder: Vec<BTreeSet<i32>>,
    pub(super) extruder_count: usize,
}

fn model_parts(object: &ProjectObject) -> impl Iterator<Item = &ProjectVolume> {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
}

fn translated_regions(
    config: &DynamicPrintConfig,
    origin: (f64, f64),
) -> Vec<Vec<BedExcludeRegion>> {
    if !has_bed_exclude_volumes(config) {
        return Vec::new();
    }
    let (ox, oy) = (
        (origin.0 / 1e-6).round() as i64,
        (origin.1 / 1e-6).round() as i64,
    );
    get_bed_excluded_regions_by_extruder(config)
        .into_iter()
        .map(|group| {
            group
                .into_iter()
                .filter(BedExcludeRegion::is_collision_volume)
                .map(|mut region| {
                    region.polygon = Polygon::new(
                        region
                            .polygon
                            .points()
                            .iter()
                            .map(|point| Point::new(point.x() + ox, point.y() + oy))
                            .collect(),
                    );
                    region
                })
                .collect()
        })
        .collect()
}

fn instance_intersects(
    project: &Project,
    (object_index, instance_index): (usize, usize),
    regions: &[BedExcludeRegion],
) -> bool {
    let object = &project.objects()[object_index];
    let instance = &object.instances()[instance_index];
    let instance_matrix = instance.transform();
    model_parts(object).any(|volume| {
        let matrix = instance_matrix.then(volume.transform());
        let mesh = volume.mesh();
        regions.iter().any(|region| {
            model_part_intersects_region(mesh.vertices(), mesh.triangles(), matrix, region)
        })
    })
}

fn mixed_volume_filaments(
    object: &ProjectObject,
    volume: &ProjectVolume,
    config: &DynamicPrintConfig,
) -> Vec<i32> {
    let mut filaments = crate::plater::volume_extruders(object, volume);
    let mixed = config.option("filament_is_mixed");
    if !mixed.bools().iter().any(|&value| value) {
        return filaments;
    }
    let components = config.option("filament_mixed_components");
    let slots: Vec<u32> = filaments
        .iter()
        .filter(|&&id| id >= 1)
        .map(|&id| id as u32 - 1)
        .collect();
    filaments = expand_mixed_filaments(&slots, mixed.bools(), components.strings())
        .into_iter()
        .map(|id| id as i32 + 1)
        .collect();
    filaments
}

struct Classified {
    state: ObjectState,
    area_inside: Option<Vec<bool>>,
}

struct Walk<'a> {
    scene: &'a Project,
    print_volume: &'a PrintVolume,
    config: &'a DynamicPrintConfig,
    groups: Vec<Vec<BedExcludeRegion>>,
    build_extruder_count: usize,
    extruder_count: usize,
    exclusion_cache: BTreeMap<(usize, usize), Vec<bool>>,
    instance_states: BTreeMap<(usize, usize), ObjectState>,
    partly: BTreeSet<usize>,
    result: SceneNotices,
}

impl Walk<'_> {
    fn exclusion_limited(&mut self, key: (usize, usize)) -> bool {
        let clear = self.exclusion_cache.entry(key).or_insert_with(|| {
            self.groups
                .iter()
                .map(|regions| !instance_intersects(self.scene, key, regions))
                .collect()
        });
        clear.iter().any(|&inside| !inside)
    }

    fn classify(
        &mut self,
        volume: &ProjectVolume,
        matrix: crate::Transform3d,
        key: (usize, usize),
    ) -> Classified {
        let initial = self.print_volume.volume_state(volume, matrix);
        if initial == ObjectState::Below {
            return Classified {
                state: initial,
                area_inside: None,
            };
        }
        let area_inside = if initial == ObjectState::Inside && self.build_extruder_count > 1 {
            self.print_volume.extruder_inside(volume, matrix)
        } else {
            None
        };
        let mut state = initial;
        if area_inside
            .as_ref()
            .is_some_and(|inside| inside.iter().any(|&value| !value))
        {
            state = ObjectState::Limited;
        }
        if matches!(state, ObjectState::Inside | ObjectState::Limited)
            && !self.groups.is_empty()
            && self.exclusion_limited(key)
            && state == ObjectState::Inside
        {
            state = if self.extruder_count > 1 {
                ObjectState::Limited
            } else {
                ObjectState::Colliding
            };
        }
        Classified { state, area_inside }
    }

    fn record_limited(
        &mut self,
        object_index: usize,
        object: &ProjectObject,
        volume: &ProjectVolume,
        area_inside: Option<Vec<bool>>,
    ) {
        let Some(inside) = area_inside else {
            return;
        };
        let filaments = mixed_volume_filaments(object, volume, self.config);
        for (extruder, inside) in inside.into_iter().enumerate() {
            if inside {
                continue;
            }
            if let Some(set) = self.result.unprintable_by_extruder.get_mut(extruder) {
                set.extend(filaments.iter().copied());
            }
            let entry = self
                .result
                .objects_unprintable
                .entry(object_index)
                .or_default()
                .entry(extruder as i32 + 1)
                .or_default();
            entry.extend(filaments.iter().copied());
        }
    }

    fn track_instance(&mut self, key: (usize, usize), state: ObjectState, printable: bool) {
        if !printable {
            return;
        }
        let (object_index, _) = key;
        if state == ObjectState::Colliding {
            self.partly.insert(object_index);
        }
        let volume_state = match state {
            ObjectState::Colliding => ObjectState::Colliding,
            ObjectState::Outside => ObjectState::Outside,
            ObjectState::Inside | ObjectState::Limited => ObjectState::Inside,
            ObjectState::Below => return,
        };
        let entry = self.instance_states.entry(key).or_insert(volume_state);
        if *entry != ObjectState::Colliding
            && (volume_state == ObjectState::Colliding || *entry != volume_state)
        {
            *entry = ObjectState::Colliding;
        }
        if *entry == ObjectState::Colliding {
            self.partly.insert(object_index);
        }
    }

    fn visit_volume(
        &mut self,
        key: (usize, usize),
        volume: &ProjectVolume,
        matrix: crate::Transform3d,
        printable: bool,
    ) {
        let object_index = key.0;
        let classified = self.classify(volume, matrix, key);
        if classified.state == ObjectState::Below {
            return;
        }
        if classified.state == ObjectState::Limited {
            self.record_limited(
                object_index,
                &self.scene.objects()[object_index],
                volume,
                classified.area_inside,
            );
        }
        self.track_instance(key, classified.state, printable);
    }
}

pub(super) fn collect(
    scene: &Project,
    config: &DynamicPrintConfig,
    origin: (f64, f64),
    print_volume: &PrintVolume,
) -> Result<SceneNotices, crate::SliceError> {
    let build_extruder_count = print_volume.extruder_count();
    let groups = translated_regions(config, origin);
    let extruder_count = build_extruder_count.max(groups.len());
    let mut walk = Walk {
        scene,
        print_volume,
        config,
        groups,
        build_extruder_count,
        extruder_count,
        exclusion_cache: BTreeMap::new(),
        instance_states: BTreeMap::new(),
        partly: BTreeSet::new(),
        result: SceneNotices {
            unprintable_by_extruder: vec![BTreeSet::new(); extruder_count],
            extruder_count,
            ..SceneNotices::default()
        },
    };
    for (object_index, object) in scene.objects().iter().enumerate() {
        for (instance_index, instance) in object.instances().iter().enumerate() {
            let matrix = instance.transform();
            for volume in model_parts(object) {
                walk.visit_volume(
                    (object_index, instance_index),
                    volume,
                    matrix.then(volume.transform()),
                    instance.printable(),
                );
            }
        }
    }
    walk.result.partly_objects = walk.partly.into_iter().collect();
    Ok(walk.result)
}

pub(super) fn apply_partly(scene: &Project, result: &SceneNotices, notices: &mut PlacementNotices) {
    if result.partly_objects.is_empty() {
        return;
    }
    let names: Vec<String> = result
        .partly_objects
        .iter()
        .map(|&index| scene.objects()[index].name().to_owned())
        .collect();
    notices.object_clashed = Some(super::text::object_clashed(&names));
}
