//! `Print.cpp:3444–3537`: Type1 nozzle-aware prime/purge planning.
use super::super::{
    super::tool_ordering::{
        ToolOrdering,
        wiping::{self, Layer, WipingExtrusions},
    },
    filament::at,
};
use super::{filament::Filament, plan::Plan};
use crate::options::flush_matrix::FlushTable;
use crate::project_slice::{
    extrusion_islands::PreparedPostExtrusionIslands,
    gcode_emit::tool_ordering::NozzleStatusRecorder,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};
use crate::{ProjectPrimeVolumeMode, ProjectSettings};

pub(in crate::project_slice::gcode_emit) struct Planned {
    pub(super) plan: Plan,
    pub(super) filaments: Vec<Filament>,
    pub(super) first_tool: usize,
    pub(super) used: Vec<usize>,
    pub(super) has_filament_switcher: bool,
}

pub(in crate::project_slice::gcode_emit) fn prepare(
    traversal: &PreparedPostClassicTraversal,
    original: &PreparedPostExtrusionIslands,
    support: &[Vec<InstalledSupportLayer>],
    ordering: &mut ToolOrdering,
) -> Planned {
    let settings = &traversal.resolved.views.full;
    let config = &settings.filament.gcode;
    let count = config.filament_colour.0.len();
    let print = &settings.project.print;
    let nozzle_count = print.nozzle_diameter.0.len();
    let raw_matrix = &print.flush_volumes_matrix.0;
    // PrintConfig.hpp:2133–2140: contiguous matrix per physical nozzle.
    let matrices = (0..nozzle_count)
        .map(|head| FlushTable::head(raw_matrix, nozzle_count, head, count))
        .collect::<Vec<_>>();
    let soluble = (0..count)
        .map(|i| {
            crate::options::vector_at::bool_def(&config.filament_soluble.0, i, "filament_soluble")
        })
        .collect::<Vec<_>>();
    let support_filaments = (0..count)
        .map(|i| {
            crate::options::vector_at::bool_def(
                &config.filament_is_support.0,
                i,
                "filament_is_support",
            )
        })
        .collect::<Vec<_>>();
    let first_tool = ordering
        .first_extruder
        .expect("active tower has a first tool");
    let nozzle_map = traversal
        .resolved
        .published_maps
        .as_ref()
        .map_or(&settings.project.gcode.filament_nozzle_map, |maps| {
            &maps.nozzles
        });
    let group_ids = traversal
        .resolved
        .process_nozzle_assignments
        .as_ref()
        .map(|_| nozzle_map);
    let layered = if ordering.nozzle_groups.is_empty() {
        Some(Default::default())
    } else {
        ordering.layered_group.clone()
    };
    let mut plan = Plan::new(settings, group_ids, layered, nozzle_map);
    let mut used = std::collections::BTreeSet::new();
    let mut current = first_tool;
    let mut nozzle_filaments = std::collections::BTreeMap::new();
    let mut nozzle_recorder = NozzleStatusRecorder::new();
    if plan.has_layered_group() {
        if let Some((extruder_id, nozzle_id)) = plan.layered_nozzle(current, -1) {
            nozzle_recorder.set_nozzle_status(nozzle_id, current as i32, extruder_id);
        }
    } else {
        nozzle_filaments.insert((plan.head_map[current], plan.nozzle_map[current]), current);
    }
    let mut layer_idx = -1_i32;
    let mut dynamic_purge = |plan: &Plan, next: usize, layer_idx: i32| {
        let (extruder_id, nozzle_id) = plan.layered_nozzle(next, layer_idx)?;
        let previous = nozzle_recorder.filament_in_nozzle(nozzle_id);
        let mut purge = None;
        if !nozzle_recorder.is_nozzle_empty(nozzle_id)
            && next as i32 != previous
            && let Ok(extruder) = usize::try_from(extruder_id)
            && let Ok(previous) = usize::try_from(previous)
            && let Some(matrix) = matrices.get(extruder)
        {
            purge = Some((extruder, matrix.cell_f32(previous, next)));
        }
        nozzle_recorder.set_nozzle_status(nozzle_id, next as i32, extruder_id);
        purge
    };
    let mut layers = ordering.layers.iter_mut().peekable();
    while let Some(tools) = layers.next() {
        layer_idx += 1;
        if !tools.has_wipe_tower {
            continue;
        }
        let position = (
            tools.wipe_tower_print_z as f32,
            tools.wipe_tower_layer_height as f32,
        );
        plan.add(position, (current, current), 0.0, 0.0);
        let plan_layer_idx = plan.layers.len() - 1;
        used.extend(tools.extruders.iter().copied());
        let objects = wiping::objects(traversal, original, support, tools);
        let layer = Layer {
            objects: &objects,
            tools: &tools.extruders,
            soluble: &soluble,
            support_filaments: &support_filaments,
        };
        let mut wiping = WipingExtrusions::new(&layer);
        for &next in &tools.extruders {
            if next == current {
                continue;
            }
            let head = plan.head_map[next];
            let pending = if plan.has_layered_group() {
                dynamic_purge(&plan, next, layer_idx)
            } else {
                let nozzle = (head, plan.nozzle_map[next]);
                nozzle_filaments
                    .get(&nozzle)
                    .copied()
                    .filter(|&previous| previous != next)
                    .map(|previous| (head, flush_volume(&matrices, head, previous, next)))
            };
            let mut purge = 0.0;
            if let Some((extruder, flush)) = pending {
                purge = scaled_purge(settings, extruder, flush);
                purge = wiping.mark(&layer, (current, next), purge);
            }
            let grab = (at(&settings.printer.remaining.grab_length.0, head).0 * 2.4) as f32;
            purge = (purge - grab).max(0.0);
            let volumes = if plan.same_extruder(current, next, plan_layer_idx)
                && plan.needs_ramming(current, next, plan_layer_idx)
            {
                &config.filament_prime_volume_nc
            } else {
                &config.filament_prime_volume
            };
            let prime = if settings.project.print.prime_volume_mode
                == crate::ProjectPrimeVolumeMode::Saving
            {
                15.0
            } else {
                volumes
                    .0
                    .get(next)
                    .unwrap_or(&settings.process.print.prime_volume)
                    .0 as f32
            };
            plan.add(position, (current, next), prime, purge);
            current = next;
            if !plan.has_layered_group() {
                nozzle_filaments.insert((head, plan.nozzle_map[next]), current);
            }
        }
        wiping.ensure_order(&layer);
        tools.wiping = wiping;
        if plan.wrapping || plan.smooth {
            if tools.wipe_tower_partitions == 0 {
                plan.layers.last_mut().unwrap().extruder_fill = false;
            }
            continue;
        }
        if layers
            .peek()
            .is_none_or(|next| next.wipe_tower_partitions == 0)
        {
            break;
        }
    }
    let runtime = &traversal.resolved.views.runtime.project;
    let filaments = (0..count)
        .map(|index| {
            Filament::new(
                settings,
                index,
                (
                    at(&runtime.gcode.retraction_length.0, index).0 as f32,
                    at(&runtime.gcode.retraction_speed.0, index).0 as f32,
                    at(&runtime.print.wipe_distance.0, index).0 as f32,
                ),
            )
        })
        .collect();
    Planned {
        plan,
        filaments,
        first_tool,
        used: used.into_iter().collect(),
        has_filament_switcher: super::has_filament_switcher(traversal),
    }
}

fn flush_volume(matrices: &[FlushTable<'_>], head: usize, previous: usize, next: usize) -> f32 {
    matrices
        .get(head)
        .map_or(0.0, |matrix| matrix.cell_f32(previous, next))
}

fn scaled_purge(settings: &ProjectSettings, nozzle: usize, volume: f32) -> f32 {
    let print = &settings.project.print;
    let multipliers = match print.prime_volume_mode {
        ProjectPrimeVolumeMode::Fast => &print.flush_multiplier_fast.0,
        ProjectPrimeVolumeMode::Default | ProjectPrimeVolumeMode::Saving => {
            &print.flush_multiplier.0
        }
    };
    volume * at(multipliers, nozzle).0 as f32
}
