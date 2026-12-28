use crate::{
    FloatOrPercent,
    gcode_spiral_vase::{
        ProjectSpiralVaseConfig, ProjectSpiralVaseLayer, ProjectSpiralVaseRunState,
    },
    project_slice::{
        island_print_order::{IslandPrintEntity, OrderedExtrusionLayer},
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        region_slices::PostRegion,
    },
};

pub(super) struct SpiralVaseFilter {
    run: ProjectSpiralVaseRunState,
    enabled: bool,
    skirt_height: usize,
    has_brim: bool,
    infinite_skirt: bool,
    body_layer: bool,
    toolchange_layer: bool,
}

fn adjust_lift_without_z_move(state: &mut super::motion::EmitState, layer_z: f64) {
    if state.lifted_amount <= 0.0 {
        return;
    }
    let nominal_z = state.writer_z.unwrap_or(state.layer_z) - state.lifted_amount;
    state.lifted_amount -= layer_z - nominal_z;
    if state.lifted_amount.abs() < 1.0e-4 {
        state.lifted_amount = 0.0;
    }
    state.lifted = state.lifted_amount > 0.0;
}

impl SpiralVaseFilter {
    pub(super) fn from_traversal(traversal: &PreparedPostClassicTraversal, has_brim: bool) -> Self {
        let full = &traversal.resolved.views.full;
        let print = &full.process.print;
        let nozzle = full
            .project
            .print
            .nozzle_diameter
            .0
            .first()
            .map_or(0.4, |value| value.0);
        let max_xy_smoothing = match print.spiral_mode_max_xy_smoothing {
            FloatOrPercent::Float(value) => value,
            FloatOrPercent::Percent(value) => nozzle * value.0 * 0.01,
        };
        let enabled = print.spiral_mode.0;
        Self {
            run: ProjectSpiralVaseRunState::new(ProjectSpiralVaseConfig {
                enabled,
                smooth_xy: enabled && print.spiral_mode_smooth.0,
                max_xy_smoothing,
                starting_flow_ratio: print.spiral_starting_flow_ratio.0,
                finishing_flow_ratio: print.spiral_finishing_flow_ratio.0,
                resolution: print.resolution.0,
                relative_e: traversal
                    .resolved
                    .views
                    .runtime_gcode
                    .use_relative_e_distances
                    .0,
                high_precision: full.process.gcode.high_precision_gcode.0,
                z_offset: full.printer.remaining.z_offset.0,
            }),
            enabled,
            skirt_height: usize::try_from(print.skirt_height.0)
                .expect("normalized skirt_height is non-negative"),
            has_brim,
            infinite_skirt: !full.printer.remaining.belt_printer.0
                && print.draft_shield == crate::ProcessDraftShield::Enabled
                && print.skirt_loops.0 > 0,
            body_layer: false,
            toolchange_layer: false,
        }
    }

    /// `GCode.cpp:6656-6671`: each region of the layer must be past its bottom
    /// shell and hold at most one perimeter and no fill. Gap fill counts as fill
    /// (`Fill.cpp:1529-1537` copies `thin_fills` into `fills`).
    pub(super) fn begin_layer(&mut self) {
        self.body_layer = false;
        self.toolchange_layer = false;
    }

    pub(super) fn prepare_body_layer(
        &mut self,
        layer: &OrderedExtrusionLayer,
        layer_index: usize,
        spiral_scope: bool,
        regions: &[PostRegion],
    ) {
        let eligible = self.enabled
            && spiral_scope
            && !(layer_index == 0 && self.has_brim)
            && !self.infinite_skirt
            && layer_index >= self.skirt_height;
        let Some(perimeter_counts) = eligible
            .then(|| layer_perimeter_counts(layer, regions.len()))
            .flatten()
        else {
            self.body_layer = false;
            return;
        };
        self.body_layer = regions.iter().zip(perimeter_counts).all(|(region, count)| {
            // `GCode.cpp:6662`: `size_t(region.config().bottom_shell_layers.value) > layer.id()`.
            let bottom_shell_layers = region.options.bottom_shell_layers.0 as usize;
            bottom_shell_layers <= layer_index && count <= 1
        });
    }

    pub(super) fn note_toolchange(&mut self) {
        self.toolchange_layer = true;
    }

    pub(super) fn body_layer(&self) -> bool {
        self.body_layer
    }

    pub(super) fn toolchange_disabled(&self) -> bool {
        self.toolchange_layer
    }

    pub(super) fn append_layer_z(
        &self,
        output: &mut Vec<u8>,
        (layer_index, layer_z, will_move_z): (usize, f64, bool),
        state: &mut super::motion::EmitState,
    ) {
        // `change_layer` (`GCode.cpp:8474-8479`) travels to the new print Z on
        // every layer; `GCodeWriter::travel_to_z` (`GCodeWriter.cpp:1156-1173`)
        // suppresses the move when the live writer Z already matches and only
        // adjusts the tracked lift in that case.
        if !self.enabled {
            return;
        }
        if !will_move_z {
            adjust_lift_without_z_move(state, layer_z);
            return;
        }
        state.lifted = false;
        state.lifted_amount = 0.0;
        let feedrate = super::motion::lift_z_feedrate_at(state, layer_z);
        let comment = if state.options.gcode_comments {
            format!(" ; move to next layer ({layer_index})")
        } else {
            String::new()
        };
        output.extend_from_slice(
            format!(
                "G1 {} F{}{comment}\n",
                state.z_words(layer_z),
                state.feedrate.format(feedrate)
            )
            .as_bytes(),
        );
        state.current_feedrate = feedrate;
    }

    pub(super) fn process_layer(&mut self, output: &mut Vec<u8>, layer: ProjectSpiralVaseLayer) {
        self.run.process_layer(output, layer);
    }

    pub(super) fn process_finished_layer(
        &mut self,
        output: &mut Vec<u8>,
        start: usize,
        enabled: bool,
        final_layer: bool,
    ) {
        self.process_layer(
            output,
            Layer {
                start,
                enabled,
                final_layer,
            },
        );
    }

    pub(super) fn process_empty_layer(&mut self, final_layer: bool) {
        let mut empty = Vec::new();
        self.process_finished_layer(&mut empty, 0, false, final_layer);
    }
}

pub(super) type Layer = ProjectSpiralVaseLayer;

fn layer_perimeter_counts(
    layer: &OrderedExtrusionLayer,
    region_count: usize,
) -> Option<Vec<usize>> {
    let mut perimeter_counts = vec![0; region_count];
    for island in &layer.islands {
        let mut perimeter_regions = island.perimeter_regions.iter();
        for entity in &island.entities {
            let IslandPrintEntity::Perimeter(collection) = entity else {
                return None;
            };
            let region = perimeter_regions
                .next()
                .expect("each island perimeter has its region");
            perimeter_counts[*region] += collection.entities.len();
        }
    }
    Some(perimeter_counts)
}
