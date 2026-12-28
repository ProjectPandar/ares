//! Static ToolOrdering.cpp:1752–1805,1869–1908 → Print.cpp:4656–4745.
use crate::{
    SliceError,
    options::{
        NozzleVolumeType, OrcaInt, OrcaInts, ProjectSettings,
        project_config_views::ProjectConfigViews, scalar_int_prefix,
    },
    project::{effective_config::types::ManualNozzleMaps, raw_settings::ProjectSettingsRaw},
};

pub(crate) struct StaticFilamentMapInput<'a> {
    pub(crate) checkpoint: &'a mut ProjectSettings,
    pub(crate) current: &'a ProjectSettings,
    pub(crate) raw: &'a ProjectSettingsRaw,
    pub(crate) used: &'a [usize],
    pub(crate) is_bbl: bool,
    pub(crate) tpu_split_map: Option<&'a OrcaInts>,
    pub(crate) write_back: bool,
}

pub(crate) struct StaticFilamentMapOutput {
    pub(crate) views: Option<ProjectConfigViews>,
    pub(crate) published: ManualNozzleMaps,
}

pub(crate) fn update_static_filament_maps(
    input: StaticFilamentMapInput<'_>,
) -> Result<Option<StaticFilamentMapOutput>, SliceError> {
    let StaticFilamentMapInput {
        checkpoint,
        current,
        raw,
        used,
        is_bbl,
        tpu_split_map,
        write_back,
    } = input;
    let multiple_nozzles = raw
        .get("extruder_max_nozzle_count")
        .and_then(|v| v.token())
        .is_some_and(|wire| {
            wire.split(';').any(|v| {
                v != "nil"
                    && scalar_int_prefix(v)
                        .and_then(|prefix| prefix.parse::<i64>().ok())
                        .is_some_and(|count| crate::options::has_multi_nozzle_extruder(&[count]))
            })
        });
    let physical_count = current.project.print.nozzle_diameter.0.len();
    let automatic_mode = matches!(
        current.project.gcode.filament_map_mode,
        crate::ProjectFilamentMapMode::AutoForFlush | crate::ProjectFilamentMapMode::AutoForMatch
    );
    let non_bbl_multi_extruder = !is_bbl && physical_count > 1;
    if multiple_nozzles && !(non_bbl_multi_extruder && automatic_mode) {
        return Ok(None);
    }
    let volumes = (0..physical_count)
        .map(|head| {
            current
                .project
                .gcode
                .nozzle_volume_type
                .0
                .get(head)
                .copied()
                .unwrap_or(NozzleVolumeType::Standard) as i32
        })
        .collect::<Vec<_>>();
    // LayeredNozzleGroupResult::create stores the complete 0-based map.
    let assignments: Vec<i32> = if let Some(map) = tpu_split_map {
        map.0.iter().map(|id| id.0 - 1).collect()
    } else {
        match current.project.gcode.filament_map_mode {
            crate::ProjectFilamentMapMode::NozzleManual => return Ok(None),
            crate::ProjectFilamentMapMode::Manual => current
                .project
                .gcode
                .filament_map
                .0
                .iter()
                .map(|id| id.0 - 1)
                .collect(),
            crate::ProjectFilamentMapMode::AutoForFlush
            | crate::ProjectFilamentMapMode::AutoForMatch
                if physical_count == 1 =>
            {
                vec![
                    current.printer.gcode.master_extruder_id.0 - 1;
                    current.filament.gcode.filament_colour.0.len()
                ]
            }
            crate::ProjectFilamentMapMode::AutoForFlush
            | crate::ProjectFilamentMapMode::AutoForMatch
                if !is_bbl =>
            {
                let master = current.printer.gcode.master_extruder_id.0 - 1;
                (0..current.filament.gcode.filament_colour.0.len())
                    .map(|index| non_bbl_assignment(index, physical_count, master))
                    .collect()
            }
            crate::ProjectFilamentMapMode::AutoForFlush
            | crate::ProjectFilamentMapMode::AutoForMatch => current
                .project
                .gcode
                .filament_map
                .0
                .iter()
                .map(|id| id.0 - 1)
                .collect(),
        }
    };
    if assignments.is_empty() {
        return Ok(None);
    }
    // MultiNozzleUtils.cpp:319–369: one nozzle per head; group_id == extruder_id.
    let derived_extruders = OrcaInts(
        assignments
            .iter()
            .map(|id| {
                OrcaInt(if (0..physical_count as i32).contains(id) {
                    *id + 1
                } else {
                    0
                })
            })
            .collect(),
    );
    let derived_volumes = OrcaInts(
        assignments
            .iter()
            .map(|id| OrcaInt(volumes.get(*id as usize).copied().unwrap_or(-1)))
            .collect(),
    );
    let nozzles = OrcaInts(
        assignments
            .iter()
            .map(|id| {
                OrcaInt(if (0..physical_count as i32).contains(id) {
                    *id
                } else {
                    -1
                })
            })
            .collect(),
    );
    let count = assignments.len();
    let extruder_base = sized_base(&current.project.gcode.filament_map, count, 1);
    let volume_base = sized_base(&current.project.gcode.filament_volume_map, count, 0);
    let extruders = update_used_filament_values(extruder_base, &derived_extruders, used);
    let volumes = update_used_filament_values(volume_base, &derived_volumes, used);
    let published = ManualNozzleMaps {
        extruders: extruders.clone(),
        volumes: volumes.clone(),
        nozzles: nozzles.clone(),
    };
    if !write_back {
        return Ok(Some(StaticFilamentMapOutput {
            views: None,
            published,
        }));
    }
    let mut refreshed = current.clone();
    // Print.cpp:4658 compares all three maps, not only the extruder assignment.
    if current.project.gcode.filament_map != extruders
        || current.project.gcode.filament_volume_map != volumes
        || current.project.gcode.filament_nozzle_map != nozzles
    {
        for config in [&mut checkpoint.project.gcode, &mut refreshed.project.gcode] {
            config.filament_map.clone_from(&extruders);
            config.filament_volume_map.clone_from(&volumes);
            config.filament_nozzle_map.clone_from(&nozzles);
        }
    }
    let views = super::refresh_filament_map(
        checkpoint,
        &refreshed.project.gcode.filament_map,
        &refreshed,
        raw,
    )?;
    Ok(Some(StaticFilamentMapOutput {
        views: Some(views),
        published,
    }))
}

fn non_bbl_assignment(index: usize, physical_count: usize, master: i32) -> i32 {
    if index < physical_count {
        index as i32
    } else {
        master
    }
}

fn sized_base(values: &OrcaInts, count: usize, default: i32) -> OrcaInts {
    if values.0.len() == count {
        values.clone()
    } else {
        OrcaInts(vec![OrcaInt(default); count])
    }
}

// FilamentGroupUtils.cpp:346–358 preserves unused entries and source bounds.
fn update_used_filament_values(mut base: OrcaInts, derived: &OrcaInts, used: &[usize]) -> OrcaInts {
    for &index in used {
        if let (Some(value), Some(replacement)) = (base.0.get_mut(index), derived.0.get(index)) {
            *value = *replacement;
        }
    }
    base
}
