use crate::{
    ObjectOptions, Project, ProjectObject, ProjectSettings, ProjectVolumeType, RegionOptions,
    gcode_processor::CustomGCodeType,
    options::{RegionBase, RegionOverrideSources},
    plater::volume_extruders,
    project::raw_settings::RawConfigValue,
    project_slice::gcode_emit::wipe_tower_estimate::expand_mixed_filaments,
};

use super::usage::has_wipe_tower;

// PrintApply.cpp:1267–1334 collects possible slots before building print-object transforms.
pub(super) fn compensation(
    project: &Project,
    settings: &ProjectSettings,
    slots: usize,
    variants: &[usize],
) -> (f64, f64, bool) {
    let xy = &settings.filament.print.filament_shrink.0;
    let z = &settings.filament.print.filament_shrinkage_compensation_z.0;
    let pair = |slot: usize| {
        (
            xy.get(slot).unwrap_or(&xy[0]).0,
            z.get(slot).unwrap_or(&z[0]).0,
        )
    };
    let factors = |(xy, z)| (100.0 / xy, 100.0 / z);
    let first = pair(0);
    if (1..slots).all(|slot| pair(slot) == first) {
        let factors = factors(first);
        return (factors.0, factors.1, true);
    }

    let mut used = Vec::new();
    for object in project.objects().iter().filter(|object| {
        object
            .instances()
            .iter()
            .any(|instance| instance.is_printable())
    }) {
        append_object_slots(&mut used, settings, object, slots, variants);
    }
    let colours = settings.filament.gcode.filament_colour.0.len();
    used.extend(
        project
            .curr_plate_custom_gcodes()
            .gcodes
            .into_iter()
            .filter(|item| {
                item.kind == CustomGCodeType::ToolChange && item.extruder as usize <= colours
            })
            .map(|item| item.extruder.wrapping_sub(1) as u32),
    );
    let raw = &project.documents().project_settings_raw;
    let flags: Vec<_> = tokens(raw.get("filament_is_mixed"))
        .map(|flag| matches!(flag.as_str(), "1" | "true"))
        .collect();
    let components: Vec<_> = raw.get("filament_mixed_components").map_or_else(
        || vec![String::new()],
        |value| tokens(Some(value)).collect(),
    );
    used = expand_mixed_filaments(&used, &flags, &components);
    let tower = settings.process.print.wipe_tower_filament.0;
    if used.len() > 1 && tower > 0 && has_wipe_tower(settings, slots) {
        used.push(tower as u32 - 1);
    }
    used = expand_mixed_filaments(&used, &flags, &components);
    if let Some((first, rest)) = used.split_first() {
        let first = pair(*first as usize);
        if rest.iter().all(|&slot| pair(slot as usize) == first) {
            let factors = factors(first);
            return (factors.0, factors.1, true);
        }
    }
    (1.0, 1.0, false)
}

fn append_object_slots(
    used: &mut Vec<u32>,
    settings: &ProjectSettings,
    object: &ProjectObject,
    slots: usize,
    variants: &[usize],
) {
    let object_options = ObjectOptions::resolve(
        &settings.process.object,
        object.object_overrides(),
        slots,
        variants,
    );
    if object_options.enable_support.0
        || object_options.enforce_support_layers.0 > 0
        || object_options.raft_layers.0 > 0
    {
        used.extend(
            [
                object_options.support_filament.0,
                object_options.support_interface_filament.0,
            ]
            .into_iter()
            .filter(|&id| id > 0)
            .map(|id| feature_slot(id, slots)),
        );
    }
    if let Some(painted) =
        crate::project_slice::extruders::painted_everywhere_filaments(object, &object_options)
    {
        used.extend(painted.into_iter().map(|slot| slot as u32));
        return;
    }
    for part in object
        .volumes()
        .iter()
        .filter(|part| part.volume_type() == ProjectVolumeType::ModelPart)
    {
        let ranges = std::iter::once(None).chain(
            object
                .layer_config_ranges()
                .iter()
                .map(|range| Some(range.region_overrides())),
        );
        for layer_range in ranges {
            let parent = RegionOptions::resolve(
                &settings.filament.region,
                RegionOverrideSources {
                    base: RegionBase::ModelPart {
                        process: &settings.process.region,
                        object: Some(object.region_overrides()),
                        layer_range,
                    },
                    volume: part.region_overrides(),
                    material: None,
                },
                slots,
                variants,
            );
            append_feature_slots(used, &parent, slots);
            for modifier in object
                .volumes()
                .iter()
                .filter(|modifier| modifier.volume_type() == ProjectVolumeType::ParameterModifier)
            {
                let region = RegionOptions::resolve(
                    &settings.filament.region,
                    RegionOverrideSources {
                        base: RegionBase::Modifier { parent: &parent },
                        volume: modifier.region_overrides(),
                        material: None,
                    },
                    slots,
                    variants,
                );
                append_feature_slots(used, &region, slots);
            }
        }
    }
    // Print.cpp:706–726 includes raw volume/paint and positive layer-range selections.
    used.extend(object.volumes().iter().flat_map(|volume| {
        volume_extruders(object, volume)
            .into_iter()
            .map(|id| id as u32 - 1)
    }));
    used.extend(object.layer_config_ranges().iter().filter_map(|range| {
        let id = range.region_overrides().extruder?.0;
        (id > 0).then(|| id as u32 - 1)
    }));
}

fn append_feature_slots(used: &mut Vec<u32>, region: &RegionOptions, slots: usize) {
    used.extend(
        [
            region.outer_wall_filament_id.0,
            region.inner_wall_filament_id.0,
            region.sparse_infill_filament_id.0,
            region.internal_solid_filament_id.0,
            region.top_surface_filament_id.0,
            region.bottom_surface_filament_id.0,
        ]
        .into_iter()
        .map(|id| feature_slot(id, slots)),
    );
}

fn feature_slot(id: i32, slots: usize) -> u32 {
    if id > 0 && id as usize <= slots {
        id as u32 - 1
    } else {
        0
    }
}

fn tokens(value: Option<&RawConfigValue>) -> impl Iterator<Item = String> + '_ {
    value.into_iter().flat_map(|value| {
        (0..value.len()).map(move |index| {
            value
                .element(index)
                .and_then(RawConfigValue::token)
                .unwrap_or_default()
        })
    })
}
