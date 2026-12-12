use crate::{
    OrcaInts, ProcessPrintSequence, SliceError,
    project_slice::{
        island_print_order::PreparedPostIslandPrintOrder,
        perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

use super::super::{
    layers::Schedule,
    tool_ordering::{ToolOrdering, nozzle_volume_types_by_nozzle_id},
    value,
};

mod used_mask;

/// `ToolOrdering::cal_non_support_filaments` and the physical-hotend remap in
/// `GCode.cpp:2721-2851`. Unused physical hotends remain `-1`.
/// This export metadata shell also caches the non-tower total-change
/// prediction installed by `DoExport` (`GCode.cpp:2289–2309,2896`).
#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct InitialFilaments {
    initial: usize,
    initial_bed_temperature: i32,
    first_layer_tools: Vec<usize>,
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
    non_support_nozzle: i64,
    nozzle_ids: Vec<i64>,
    unmapped_nozzle: i64,
    total_toolchanges: usize,
    used_extruders: Option<value::Value>,
}

impl InitialFilaments {
    pub(in crate::project_slice::gcode_emit) fn total_toolchanges(&self) -> usize {
        self.total_toolchanges
    }

    pub(in crate::project_slice::gcode_emit) fn initial(&self) -> usize {
        self.initial
    }

    pub(in crate::project_slice::gcode_emit) fn initial_bed_temperature(&self) -> i32 {
        self.initial_bed_temperature
    }

    // GCode.cpp:3681–3687: snapshot both values before the object loop.
    // project_variants::materialize_project_variants has already selected
    // source variant columns into full's logical-filament order.
    pub(in crate::project_slice::gcode_emit) fn compat_temperatures(
        &self,
        traversal: &PreparedPostClassicTraversal,
    ) -> (i32, i32) {
        (
            self.initial_bed_temperature,
            super::initial_layer_nozzle_temperature(&traversal.resolved.views.full, self.initial),
        )
    }

    pub(in crate::project_slice::gcode_emit) fn first_layer_tools(&self) -> &[usize] {
        &self.first_layer_tools
    }

    pub(in crate::project_slice::gcode_emit) fn non_support(&self) -> usize {
        self.non_support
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

    pub(in crate::project_slice::gcode_emit) fn non_support_nozzle_id(&self) -> i64 {
        self.non_support_nozzle
    }

    pub(in crate::project_slice::gcode_emit) fn insert(&self, config: &mut value::Config) {
        for name in ["initial_nozzle_id", "current_nozzle_id"] {
            config.insert(name, value::Value::Integer(self.initial_nozzle));
        }
        config.insert(
            "bed_temperature_initial_layer_single",
            value::Value::Integer(i64::from(self.initial_bed_temperature)),
        );
        if let Some(used) = &self.used_extruders {
            config.insert("is_extruder_used", used.clone());
        }
        config.insert(
            "total_toolchanges",
            value::Value::Integer(self.total_toolchanges as i64),
        );
        config.insert(
            "nozzle_diameter_at_nozzle_id",
            value::Value::List(
                self.nozzle_diameters
                    .iter()
                    .copied()
                    .map(value::Value::Number)
                    .collect(),
            ),
        );
        config.insert(
            "nozzle_volume_types",
            value::Value::List(
                self.nozzle_volume_types
                    .iter()
                    .map(|name| value::Value::String((*name).to_owned()))
                    .collect(),
            ),
        );
        for (name, id) in [
            ("initial_tool", self.initial),
            ("initial_extruder", self.initial),
            ("initial_no_support_tool", self.non_support),
            ("initial_no_support_extruder", self.non_support),
        ] {
            config.insert(name, value::Value::Integer(id as i64));
        }
        config.insert(
            "initial_no_support_hotend",
            value::Value::Integer(i64::from(self.non_support_hotend)),
        );
        for name in ["first_tools", "first_filaments"] {
            config.insert(name, as_value(&self.first));
        }
        for name in ["first_non_support_tools", "first_non_support_filaments"] {
            config.insert(name, as_value(&self.first_non_support));
        }
        config.insert(
            "first_non_support_hotend",
            as_value(&self.first_non_support_hotends),
        );
    }

    pub(super) fn insert_machine(&self, config: &mut value::Config) {
        self.insert(config);
        config.insert(
            "initial_no_support_filament_id",
            value::Value::Integer(self.non_support as i64),
        );
        for name in [
            "current_extruder",
            "filament_extruder_id",
            "current_filament_id",
            "initial_filament_id",
        ] {
            config.insert(name, value::Value::Integer(self.initial as i64));
        }
        config.insert(
            "current_hotend",
            value::Value::Integer(i64::from(self.initial_hotend)),
        );
        // GCode.cpp:3763-3766: the physical extruder of the initial filament.
        config.insert(
            "current_extruder_id",
            value::Value::Integer(self.extruder_id(self.initial)),
        );
    }
}

pub(in crate::project_slice::gcode_emit) fn resolve(
    traversal: &PreparedPostClassicTraversal,
    prepared: &PreparedPostIslandPrintOrder,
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
    let manual = traversal.resolved.manual_nozzle_maps.as_ref();
    let nozzle_map = manual.map_or(&settings.project.gcode.filament_nozzle_map, |maps| {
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
        nozzle(filament).map_or_else(|| extruder(filament), |group| group.group_id as i64)
    };
    let no_group_result = manual.is_none() && ordering.nozzle_groups.is_empty();
    let unmapped_nozzle = if no_group_result { 0 } else { -1 };
    let nozzle_ids = (0..filament_map.0.len().max(nozzle_map.0.len()))
        .map(|filament| {
            if no_group_result {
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
    let startup_tools = || {
        sequential_tools().chain(
            ordering
                .ordered_tools()
                .filter(|_| scoped_orderings.is_empty()),
        )
    };
    let has_non_support = startup_tools().any(|id| !is_support(id));
    let mut non_support = None;
    let mut found_first = 0;
    let mut found_non_support = 0;
    for filament in startup_tools() {
        let slot = (!filament_map.0.is_empty()).then(|| (filament_map.0[filament].0 - 1) as usize);
        if let Some(slot) = slot
            && first[slot] == -1
        {
            first[slot] = filament as i32;
            found_first += 1;
        }
        if !has_non_support {
            if found_first == physical_count || slot.is_none() {
                break;
            }
            continue;
        }
        if is_support(filament) {
            continue;
        }
        non_support.get_or_insert(filament);
        let Some(slot) = slot else {
            break;
        };
        if first_non_support[slot] == -1 {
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
    let hotend = |filament: usize| {
        if settings
            .printer
            .remaining
            .printer_model
            .0
            .starts_with("Bambu Lab")
        {
            -1
        } else {
            filament_map.0.get(filament).map_or(0, |value| value.0 - 1)
        }
    };
    // GCode.cpp:3742–3754 maps the already remapped physical slots.
    let first_non_support_hotends = first_non_support
        .iter()
        .map(|&filament| usize::try_from(filament).map_or(-1, hotend))
        .collect();
    let belt = settings.printer.remaining.belt_printer.0;
    let first_layer_tools = if belt && !scoped_orderings.is_empty() {
        // Print.cpp:3679–3696 publishes the union of the physical first tool
        // layers, before GCode.cpp:4714 drops the empty belt lead-in.
        let mut tools = scoped_orderings
            .iter()
            .filter_map(|ordering| ordering.layers.first())
            .flat_map(|layer| layer.extruders.iter().copied())
            .collect::<Vec<_>>();
        tools.sort_unstable();
        tools.dedup();
        tools
    } else {
        ordering.layers.first().map_or_else(Vec::new, |layer| {
            // Print.cpp:3809–3813 queries the physical first layer.
            if belt && layer.print_z - traversal.objects[0].physical_layers()[0].print_z > 1e-4 {
                Vec::new()
            } else {
                layer.extruders.clone()
            }
        })
    };
    let initial_bed_temperature =
        super::temperature::first_layer_bed_temperature(traversal, initial, &first_layer_tools);
    Ok(InitialFilaments {
        initial,
        initial_bed_temperature,
        first_layer_tools,
        non_support,
        initial_nozzle: first_nozzle(initial),
        non_support_nozzle: first_nozzle(non_support),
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
            ordering
                .grouped_filaments
                .iter()
                .filter_map(|&filament| nozzle(filament).map(|group| group.group_id)),
        ),
        used_extruders: used_mask::resolve(traversal, prepared, schedule)?,
        // Sequential upstream leaves the global Print tool ordering empty.
        total_toolchanges: match settings.process.print.print_sequence {
            ProcessPrintSequence::ByLayer => ordering.total_toolchanges(),
            ProcessPrintSequence::ByObject => 0,
        },
    })
}

fn int_at(values: &OrcaInts, index: usize) -> i32 {
    values
        .0
        .get(index)
        .or_else(|| values.0.first())
        .map_or(0, |value| value.0)
}

fn apply_physical_map(filaments: Vec<i32>, physical_map: &OrcaInts) -> Vec<i32> {
    let mut remapped = vec![-1; filaments.len()];
    for (index, filament) in filaments.into_iter().enumerate() {
        let target = int_at(physical_map, index);
        if let Ok(target) = usize::try_from(target)
            && target < remapped.len()
        {
            remapped[target] = filament;
        }
    }
    remapped
}

fn as_value(filaments: &[i32]) -> value::Value {
    value::Value::List(
        filaments
            .iter()
            .map(|&filament| value::Value::Integer(i64::from(filament)))
            .collect(),
    )
}
