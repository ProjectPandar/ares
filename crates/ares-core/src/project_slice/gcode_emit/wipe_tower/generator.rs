//! Mutable `WipeTower2` generation state; planning and emission share this state.
use super::{
    filament::Filament, geometry::Shape, plan::Plan, result::ToolChangeResult, writer::Writer,
};
use crate::{
    GCodeFlavor, ProcessPrintSourceOptions, ProcessWipeTowerWallType, ProjectSettings,
    geometry::{BoundingBox, CoordinateScale, Point, Polygon},
};

pub(super) struct Generator<'a> {
    pub(super) settings: &'a ProjectSettings,
    pub(super) scale: CoordinateScale,
    pub(super) flavor: GCodeFlavor,
    pub(super) position: [f32; 2],
    pub(super) bed: Polygon,
    pub(super) filaments: Vec<Filament>,
    pub(super) plan: Plan,
    pub(super) wipe_volumes: Vec<Vec<f32>>,
    pub(super) current_tool: usize,
    perimeter_speed: f32,
    // WipeTower2.cpp:1060–1081 snapshots the initial tool, not the current tool.
    pub(super) travel_speed: f32,
    first_layer_speed: f32,
    infill_speed: f32,
    pub(super) layer_index: usize,
    pub(super) z: f32,
    pub(super) layer_height: f32,
    pub(super) extrusion_flow: f32,
    pub(super) current_height: f32,
    pub(super) depth_traversed: f32,
    pub(super) layer_finished: bool,
    pub(super) y_shift: f32,
    pub(super) rotation: f32,
    pub(super) previous_interface: bool,
    pub(super) current_interface: bool,
    pub(super) layer_changes: usize,
    pub(super) tool_changes: usize,
    pub(super) left_to_right: bool,
    pub(super) old_temperature: i32,
    pub(super) mk4_mmu3: bool,
    pub(super) used_filament: Vec<f32>,
    pub(super) used_until_layer: Vec<(f32, Vec<f32>)>,
    pub(super) rib_width: f32,
    pub(super) rib_length: f32,
    pub(super) rib_offset: [f32; 2],
    pub(super) brim_width: f32,
    pub(super) first_layer_bounds: Option<BoundingBox>,
    pub(super) wall_skip_points: Vec<Vec<[f32; 2]>>,
}

/// `WipeTower2::use_gap_wall` (`WipeTower2.cpp:1029-1033`).
pub(super) fn use_gap_wall(print: &ProcessPrintSourceOptions) -> bool {
    print.prime_tower_skip_points.0 && print.wipe_tower_wall_type != ProcessWipeTowerWallType::Cone
}

impl<'a> Generator<'a> {
    pub(super) fn new(
        settings: &'a ProjectSettings,
        filaments: Vec<Filament>,
        (scale, flavor, position): (CoordinateScale, GCodeFlavor, [f32; 2]),
        initial_tool: usize,
        wipe_volumes: Vec<Vec<f32>>,
    ) -> Self {
        let notes = settings
            .printer
            .remaining
            .printer_notes
            .0
            .to_ascii_uppercase();
        let plan = Plan::new(settings, &filaments);
        let used_filament = vec![0.0; filaments.len()];
        // WipeTower2.cpp:1062,1086-1087 / PrintConfig.cpp:140-147:
        // snapshot the initial filament's physical-nozzle speed once.
        let slot = settings
            .project
            .gcode
            .filament_map
            .0
            .get(initial_tool)
            .map_or(0, |id| (id.0 - 1) as usize);
        let perimeter_speed = settings.process.region.inner_wall_speed.get_at(slot) as f32;
        Self {
            settings,
            scale,
            flavor,
            position,
            bed: Polygon::new(
                settings
                    .printer
                    .remaining
                    .printable_area
                    .0
                    .iter()
                    .map(|point| {
                        Point::new(
                            (point.x / scale.factor()) as i64,
                            (point.y / scale.factor()) as i64,
                        )
                    })
                    .collect(),
            ),
            filaments,
            plan,
            wipe_volumes,
            current_tool: initial_tool,
            travel_speed: settings.process.gcode.travel_speed.get_at(slot) as f32,
            first_layer_speed: settings.process.print.initial_layer_speed.get_at(slot) as f32,
            infill_speed: settings.process.region.sparse_infill_speed.get_at(slot) as f32,
            perimeter_speed: if perimeter_speed == 0.0 {
                80.0
            } else {
                perimeter_speed
            },
            layer_index: 0,
            z: 0.0,
            layer_height: 0.0,
            extrusion_flow: 0.038,
            current_height: 0.0,
            depth_traversed: 0.0,
            layer_finished: false,
            y_shift: 0.0,
            rotation: 0.0,
            previous_interface: false,
            current_interface: false,
            layer_changes: 0,
            tool_changes: 0,
            left_to_right: true,
            old_temperature: -1,
            mk4_mmu3: notes.contains("PRINTER_MODEL_MK4") && notes.contains("MMU"),
            used_filament,
            used_until_layer: Vec::new(),
            rib_width: settings.process.print.wipe_tower_rib_width.0 as f32,
            rib_length: 0.0,
            rib_offset: [0.0; 2],
            brim_width: 0.0,
            first_layer_bounds: None,
            wall_skip_points: Vec::new(),
        }
    }

    pub(super) fn use_gap_wall(&self) -> bool {
        use_gap_wall(&self.settings.process.print)
    }

    /// `WipeTower2::toolchange_entry_pos` (`WipeTower2.hpp:341-347`).
    pub(super) fn toolchange_entry_pos(
        &self,
        depth_traversed: f32,
        ramming_depth: f32,
        first_layer: bool,
    ) -> [f32; 2] {
        let half = self.plan.perimeter_width / 2.0;
        let mut position = [half, half + depth_traversed];
        if !self.settings.printer.gcode.single_extruder_multi_material.0
            && self.use_gap_wall()
            && ramming_depth > 0.0
        {
            position[1] += self.wipe_start_offset_after_ram(ramming_depth, first_layer);
        }
        position
    }

    pub(super) fn is_first_layer(&self) -> bool {
        self.plan.first_layer == Some(self.layer_index)
    }

    pub(super) fn flow_for_height(&self, height: f32) -> f32 {
        height * (self.plan.perimeter_width - height * (1.0 - std::f32::consts::PI / 4.0))
            / self.filaments[0].area
    }

    pub(super) fn set_layer(&mut self, z: f32, height: f32) {
        self.z = z;
        self.layer_height = height;
        self.depth_traversed = 0.0;
        self.layer_finished = false;
        self.previous_interface = self.current_interface;
        while self.layer_index + 1 < self.plan.layers.len()
            && self.plan.layers[self.layer_index].z < z - 1e-3
        {
            self.layer_index += 1;
        }
        self.current_interface = self
            .plan
            .layers
            .get(self.layer_index)
            .is_some_and(|layer| layer.changes_depth() > 1e-3);
        if self.is_first_layer() {
            self.layer_changes = 0;
            self.tool_changes = 0;
        } else {
            self.layer_changes += 1;
        }
        self.extrusion_flow = self.flow_for_height(height);
    }

    pub(super) fn writer(&self) -> Writer {
        let mut writer = Writer::new(
            self.layer_height,
            self.plan.perimeter_width,
            self.flavor,
            self.filaments[0].area,
        );
        writer.set_flow(self.extrusion_flow);
        writer.set_tool(
            self.current_tool,
            self.filaments[self.current_tool].max_e_speed,
        );
        writer
    }

    pub(super) fn result(
        &self,
        writer: Writer,
        old_tool: usize,
        kind: super::result::Kind,
    ) -> ToolChangeResult {
        let (priming, contact) = match kind {
            super::result::Kind::Priming => (true, false),
            super::result::Kind::Finish => (false, false),
            super::result::Kind::Change { contact } => (false, contact),
        };
        let end = if priming {
            writer.position
        } else {
            writer.rotated(writer.position)
        };
        ToolChangeResult {
            type1: None,
            priming,
            initial_tool: old_tool,
            new_tool: self.current_tool,
            print_z: self.z,
            layer_height: self.layer_height,
            combined_away: false,
            start: writer.start,
            end,
            gcode: writer.gcode,
            extrusions: writer.extrusions,
            wipe_path: writer.wipe_path,
            contact,
            force_travel: false,
            unretract_on_arrival: true,
        }
    }

    pub(super) fn shape(&self) -> Shape {
        Shape {
            width: self.plan.width,
            depth: self.plan.depth,
            height: self.plan.height,
            z: self.z,
            y_shift: self.y_shift,
            rib_width: self.rib_width,
            rib_length: self.rib_length,
            fillet: self.settings.process.print.wipe_tower_fillet_wall.0,
        }
    }

    // WipeTower2.cpp:2405-2431: None finishes with the incoming filament.
    pub(super) fn first_nonsoluble_change(&self) -> Option<usize> {
        let changes = &self.plan.layers[self.layer_index].changes;
        let first = changes.first()?;
        if self.settings.process.print.wipe_tower_filament.0 > 0 {
            return changes
                .iter()
                .position(|change| !self.filaments[change.new_tool].soluble);
        }

        let wall_filament = |tool: usize| {
            let filament = &self.filaments[tool];
            !filament.soluble && !filament.support
        };
        changes
            .iter()
            .position(|change| wall_filament(change.new_tool))
            // If all filaments are soluble or support, retain the first change
            // so the finish-volume saving and minimum purge still apply.
            .or_else(|| (!wall_filament(first.old_tool)).then_some(0))
    }

    pub(super) fn first_layer_speed(&self) -> f32 {
        let speed = self.first_layer_speed;
        if speed == 0.0 { 30.0 } else { speed }
    }

    pub(super) fn perimeter_speed(&self) -> f32 {
        self.perimeter_speed
    }

    pub(super) fn infill_speed(&self) -> f32 {
        let speed = self.infill_speed;
        if speed == 0.0 { 80.0 } else { speed }
    }
}
