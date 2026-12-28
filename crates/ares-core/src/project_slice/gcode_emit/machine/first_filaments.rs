use crate::{
    ProcessPrintSequence, SliceError,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::super::{
    layers::Schedule,
    tool_ordering::{ToolOrdering, nozzle_volume_types_by_nozzle_id},
    value,
};

mod export;
mod remap;
mod used_mask;
use remap::apply_physical_map;

/// `ToolOrdering::cal_non_support_filaments` and the physical-hotend remap in
/// `GCode.cpp:2721-2851`. Unused physical hotends remain `-1`.
/// This export metadata shell also caches the non-tower total-change
/// prediction installed by `DoExport` (`GCode.cpp:2289–2309,2896`).
pub(in crate::project_slice::gcode_emit) struct InitialFilaments {
    initial: usize,
    initial_bed_temperature: i32,
    initial_nozzle_temperature: i32,
    first_layer_tools: Vec<usize>,
    first_layer_filaments: Vec<usize>,
    non_support: usize,
    initial_hotend: i32,
    extruder_ids: Vec<i64>,
    non_support_hotend: i32,
    first: Vec<i32>,
    first_non_support: Vec<i32>,
    first_non_support_hotends: Vec<i32>,
    nozzle_diameters: Vec<f64>,
    nozzle_volume_types: Vec<&'static str>,
    initial_nozzle: i64,
    nozzle_ids: Vec<i64>,
    unmapped_nozzle: i64,
    total_toolchanges: usize,
    max_additional_fan: f64,
    has_tpu_in_first_layer: bool,
    is_all_bbl_filament: bool,
    used_extruders: Option<value::Value>,
}

impl Default for InitialFilaments {
    fn default() -> Self {
        Self {
            initial: 0,
            initial_bed_temperature: 0,
            initial_nozzle_temperature: 0,
            first_layer_tools: Vec::new(),
            first_layer_filaments: Vec::new(),
            non_support: 0,
            initial_hotend: 0,
            extruder_ids: Vec::new(),
            non_support_hotend: 0,
            first: Vec::new(),
            first_non_support: Vec::new(),
            first_non_support_hotends: Vec::new(),
            nozzle_diameters: Vec::new(),
            nozzle_volume_types: Vec::new(),
            initial_nozzle: 0,
            nozzle_ids: Vec::new(),
            unmapped_nozzle: 0,
            total_toolchanges: 0,
            max_additional_fan: 0.0,
            has_tpu_in_first_layer: false,
            is_all_bbl_filament: false,
            used_extruders: None,
        }
    }
}

impl InitialFilaments {
    pub(in crate::project_slice::gcode_emit) fn total_toolchanges(&self) -> usize {
        self.total_toolchanges
    }

    pub(in crate::project_slice::gcode_emit) fn initial(&self) -> usize {
        self.initial
    }

    pub(in crate::project_slice::gcode_emit) fn initial_nozzle_id(&self) -> i64 {
        self.initial_nozzle
    }

    pub(in crate::project_slice::gcode_emit) fn initial_hotend(&self) -> i32 {
        self.initial_hotend
    }

    pub(in crate::project_slice::gcode_emit) fn initial_bed_temperature(&self) -> i32 {
        self.initial_bed_temperature
    }

    // GCode.cpp:3681–3687,3712: snapshot both values before the object loop.
    pub(in crate::project_slice::gcode_emit) fn compat_temperatures(
        &self,
        _traversal: &PreparedPostClassicTraversal,
    ) -> (i32, i32) {
        (
            self.initial_bed_temperature,
            self.initial_nozzle_temperature,
        )
    }

    pub(in crate::project_slice::gcode_emit) fn first_layer_tools(&self) -> &[usize] {
        &self.first_layer_tools
    }

    pub(in crate::project_slice::gcode_emit) fn record_first_layer_filament(
        &mut self,
        tool: usize,
    ) {
        if !self.first_layer_filaments.contains(&tool) {
            self.first_layer_filaments.push(tool);
            self.first_layer_filaments.sort_unstable();
        }
    }

    pub(in crate::project_slice::gcode_emit) fn first_layer_filaments(&self) -> &[usize] {
        &self.first_layer_filaments
    }

    pub(in crate::project_slice::gcode_emit) fn non_support(&self) -> usize {
        self.non_support
    }

    pub(in crate::project_slice::gcode_emit) fn max_additional_fan(&self) -> f64 {
        self.max_additional_fan
    }

    pub(in crate::project_slice::gcode_emit) fn extruder_id(&self, filament: usize) -> i64 {
        self.extruder_ids.get(filament).copied().unwrap_or(0)
    }
    pub(in crate::project_slice::gcode_emit) fn nozzle_id(&self, filament: usize) -> i64 {
        self.nozzle_ids
            .get(filament)
            .copied()
            .unwrap_or(self.unmapped_nozzle)
    }
}

/// `ToolOrdering.cpp:1345-1356`: a plan that moves filaments names the head on
/// each of the ordering's own layers; otherwise the print-wide head applies.
fn filament_heads(
    ordering: &ToolOrdering,
    print_wide: impl Fn(usize) -> i64 + Copy,
) -> impl Iterator<Item = (usize, i64)> {
    let plan = ordering
        .layered_group
        .as_ref()
        .filter(|group| group.is_dynamic());
    let head = move |layer: usize, filament: usize| {
        plan.map_or_else(
            || print_wide(filament),
            |group| i64::from(group.extruder_id(filament, layer as i32)),
        )
    };
    ordering
        .layers
        .iter()
        .enumerate()
        .flat_map(move |(layer, tools)| {
            tools
                .extruders
                .iter()
                .map(move |&filament| (filament, head(layer, filament)))
        })
}

pub(in crate::project_slice::gcode_emit) fn resolve(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
) -> Result<InitialFilaments, SliceError> {
    let ordering = &schedule.tool_ordering;
    let scoped_orderings = &schedule.scoped_orderings;
    let settings = &traversal.resolved.views.full;
    let physical_count = settings.project.print.nozzle_diameter.0.len().max(1);
    let mut first = vec![-1; physical_count];
    let mut first_non_support = vec![-1; physical_count];
    let filament_map = &settings.project.gcode.filament_map;
    // GCode.cpp:241–276 and 3421: use the published result, even when the
    // saved map is unchanged or grouping returned no nozzles.
    let published = traversal.resolved.published_maps.as_ref();
    let nozzle_map = published.map_or(&settings.project.gcode.filament_nozzle_map, |maps| {
        &maps.nozzles
    });
    // GCode.cpp:241-276; Print.cpp:5008-5014: preserve each helper's fallback.
    let extruder = |filament: usize| {
        filament_map
            .0
            .get(filament)
            .map_or(0, |id| i64::from(id.0 - 1))
    };
    let nozzle = |filament: usize| {
        nozzle_map
            .0
            .get(filament)
            .and_then(|id| usize::try_from(id.0).ok())
            .and_then(|id| ordering.nozzle_groups.get(id))
    };
    let first_nozzle = |filament| {
        ordering
            .layered_group
            .as_ref()
            .and_then(|group| group.first_nozzle_for_filament(filament))
            .map_or_else(
                || {
                    nozzle(filament)
                        .map_or_else(|| extruder(filament), |group| group.group_id as i64)
                },
                |group| group.group_id as i64,
            )
    };
    let no_group_result = published.is_none() && ordering.nozzle_groups.is_empty();
    let unmapped_nozzle = if no_group_result { 0 } else { -1 };
    let nozzle_ids = (0..filament_map.0.len().max(nozzle_map.0.len()))
        .map(|filament| {
            if let Some(group) = &ordering.layered_group {
                group
                    .nozzle_for_filament(filament, -1)
                    .map_or(-1, |nozzle| nozzle.group_id as i64)
            } else if no_group_result {
                extruder(filament)
            } else {
                nozzle(filament).map_or(-1, |group| group.group_id as i64)
            }
        })
        .collect();

    let is_support = |filament| {
        settings
            .filament
            .gcode
            .filament_is_support
            .0
            .get(filament)
            .or_else(|| settings.filament.gcode.filament_is_support.0.first())
            .is_some_and(|value| value.0)
    };
    // GCode.cpp:3612–3641 chooses the first printing tool in model order for by-object jobs.
    let sequential_tools = || {
        scoped_orderings
            .iter()
            .flat_map(ToolOrdering::ordered_tools)
    };
    let initial = sequential_tools()
        .next()
        .unwrap_or_else(|| ordering.initial_extruder(settings));
    let startup_orderings = if scoped_orderings.is_empty() {
        std::slice::from_ref(ordering)
    } else {
        scoped_orderings
    };
    let startup_tools = || {
        startup_orderings
            .iter()
            .flat_map(|ordering| filament_heads(ordering, extruder))
    };
    let has_non_support = startup_tools().any(|(id, _)| !is_support(id));
    let mut non_support = None;
    let mut found_first = 0;
    let mut found_non_support = 0;
    let mapped = !filament_map.0.is_empty();
    for (filament, head) in startup_tools() {
        // ToolOrdering.cpp:1359,1379: skip a head without a slot.
        let slot = usize::try_from(head)
            .ok()
            .filter(|&slot| mapped && slot < physical_count);
        if let Some(slot) = slot
            && first[slot] == -1
        {
            first[slot] = filament as i32;
            found_first += 1;
        }
        if !has_non_support {
            if found_first == physical_count || !mapped {
                break;
            }
            continue;
        }
        if is_support(filament) {
            continue;
        }
        non_support.get_or_insert(filament);
        if !mapped {
            break;
        }
        if let Some(slot) = slot
            && first_non_support[slot] == -1
        {
            first_non_support[slot] = filament as i32;
            found_non_support += 1;
        }
        if found_non_support == physical_count {
            break;
        }
    }

    // `GCode.cpp:2834-2842` applies the physical-extruder remap
    // UNCONDITIONALLY (`physical[map.get_at(i)] = filaments[i]`) — no
    // heterogeneous-extruder gate.
    first = apply_physical_map(first, &settings.printer.gcode.physical_extruder_map);
    first_non_support = apply_physical_map(
        first_non_support,
        &settings.printer.gcode.physical_extruder_map,
    );

    let non_support = non_support.unwrap_or(initial);
    let extruder_ids = (0..filament_map.0.len()).map(extruder).collect(); // GCode.cpp:3714,4424
    let is_bbl = traversal.resolved.is_bbl;
    let hotend = |filament: usize| {
        if is_bbl {
            ordering
                .layered_group
                .as_ref()
                .filter(|group| group.is_dynamic())
                .and_then(|group| group.first_nozzle_for_filament(filament))
                .map_or(-1, |group| group.group_id as i32)
        } else {
            filament_map.0.get(filament).map_or(0, |value| value.0 - 1)
        }
    };
    // GCode.cpp:3742–3754 maps the already remapped physical slots.
    let first_non_support_hotends = first_non_support
        .iter()
        .map(|&filament| usize::try_from(filament).map_or(-1, hotend))
        .collect();
    let first_layer_tools = schedule.slice_first_layer_filaments.clone();
    let volume_group_ids = if let Some(group) = &ordering.layered_group {
        ordering
            .grouped_filaments
            .iter()
            .flat_map(|&filament| {
                group
                    .nozzles_for_filament(filament)
                    .into_iter()
                    .map(|nozzle| nozzle.group_id)
            })
            .collect::<Vec<_>>()
    } else {
        ordering
            .grouped_filaments
            .iter()
            .filter_map(|&filament| nozzle(filament).map(|group| group.group_id))
            .collect::<Vec<_>>()
    };
    let initial_bed_temperature =
        super::temperature::first_layer_bed_temperature(traversal, initial, &first_layer_tools);
    let initial_fi = super::super::motion::tool_selection::filament_config_index(
        traversal,
        ordering.layered_group.as_ref(),
        initial,
        0,
    );
    let initial_nozzle_temperature = super::initial_layer_nozzle_temperature(settings, initial_fi);
    let max_additional_fan = if settings.process.print.print_sequence
        == ProcessPrintSequence::ByObject
        && !scoped_orderings.is_empty()
    {
        scoped_orderings
            .iter()
            .map(|ordering| ordering.cal_max_additional_fan(settings))
            .fold(0.0, f64::max)
    } else {
        ordering.cal_max_additional_fan(settings)
    };
    let filament_type = &settings.filament.gcode.filament_type.0;
    let has_tpu_in_first_layer = schedule.slice_first_layer_filaments.iter().any(|&idx| {
        filament_type
            .get(idx)
            .or_else(|| filament_type.first())
            .is_some_and(|value| value == "TPU")
    });
    let filament_vendor = &settings.filament.gcode.filament_vendor.0;
    let is_all_bbl_filament = schedule.slice_used_filaments.iter().all(|&idx| {
        filament_vendor
            .get(idx)
            .or_else(|| filament_vendor.first())
            .is_some_and(|value| value == "Bambu Lab")
    });
    let total_toolchanges = schedule.tower.as_ref().map_or_else(
        || match settings.process.print.print_sequence {
            ProcessPrintSequence::ByLayer => schedule.tool_ordering.total_toolchanges(),
            ProcessPrintSequence::ByObject => 0,
        },
        |tower| tower.tool_changes(),
    );
    Ok(InitialFilaments {
        initial,
        initial_bed_temperature,
        initial_nozzle_temperature,
        first_layer_tools,
        first_layer_filaments: Vec::new(),
        non_support,
        initial_nozzle: first_nozzle(initial),
        nozzle_ids,
        unmapped_nozzle,
        initial_hotend: hotend(initial),
        extruder_ids,
        non_support_hotend: hotend(non_support),
        first,
        first_non_support,
        first_non_support_hotends,
        // GCode.cpp:278-291: admitted retained groups have consecutive IDs in order.
        nozzle_diameters: ordering
            .nozzle_groups
            .iter()
            .map(|group| group.diameter)
            .collect(),
        nozzle_volume_types: nozzle_volume_types_by_nozzle_id(
            (!no_group_result).then_some(&ordering.nozzle_groups),
            volume_group_ids.into_iter(),
        ),
        max_additional_fan,
        used_extruders: used_mask::resolve(traversal, schedule, initial)?,
        has_tpu_in_first_layer,
        is_all_bbl_filament,
        total_toolchanges,
    })
}
