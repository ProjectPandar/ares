//! `WipeTower.cpp::generate_new` and `WipeTower.hpp::set_layer` state.
use super::{
    filament::Filament,
    plan::Plan,
    result::{NozzleChange, Result},
    writer::Writer,
};
use crate::{
    ProjectSettings,
    geometry::{BoundingBox, ClipperError, CoordinateScale, Polygon},
};

pub(super) struct Generator<'a> {
    pub(super) settings: &'a ProjectSettings,
    pub(super) scale: CoordinateScale,
    pub(super) plan: Plan,
    pub(super) filaments: Vec<Filament>,
    pub(super) current: usize,
    // WipeTower.cpp:1990,2033 selects the initial tool once.
    pub(super) travel_speed: f32,
    first_layer_speed: f32,
    pub(super) index: usize,
    pub(super) z: f32,
    pub(super) height: f32,
    pub(super) flow: f32,
    pub(super) y_shift: f32,
    pub(super) left_to_right: bool,
    pub(super) changes: usize,
    pub(super) used: Vec<f32>,
    pub(super) used_tools: Vec<usize>,
    pub(super) nozzle_change: NozzleChange,
    pub(super) outer_walls: Vec<Vec<Polygon>>,
    pub(super) rib_offset: [f32; 2],
    tower_x: f32,
    shared_bed_x: [f64; 2],
    pub(super) brim: f32,
    pub(super) finished: bool,
    pub(super) current_block: Option<usize>,
    pub(super) wall_gaps: Vec<[f32; 2]>,
}

impl<'a> Generator<'a> {
    pub(super) fn new(
        settings: &'a ProjectSettings,
        scale: CoordinateScale,
        planned: super::planning::Planned,
        position: [f32; 2],
    ) -> std::result::Result<Self, ClipperError> {
        let count = settings.filament.gcode.filament_colour.0.len();
        let slot = crate::options::mapped_extruder_id(settings, planned.first_tool);
        let shared_bed_x = if settings.process.print.enable_tower_interface_features.0 {
            let bed = super::super::route::shared_printable_polygons(settings, scale)?;
            BoundingBox::from_points(
                bed.iter()
                    .flat_map(|polygon| polygon.points().iter().copied()),
            )
            .map_or([0.0; 2], |bounds| {
                [
                    scale.unscale(bounds.min().x()),
                    scale.unscale(bounds.max().x()),
                ]
            })
        } else {
            [0.0; 2]
        };
        Ok(Self {
            settings,
            scale,
            plan: planned.plan,
            filaments: planned.filaments,
            current: planned.first_tool,
            travel_speed: settings.process.gcode.travel_speed.get_at(slot) as f32,
            first_layer_speed: settings.process.print.initial_layer_speed.get_at(slot) as f32,
            index: 0,
            z: 0.0,
            height: 0.0,
            flow: 0.0,
            y_shift: 0.0,
            left_to_right: true,
            changes: 0,
            used: vec![0.0; count],
            used_tools: planned.used,
            nozzle_change: NozzleChange::default(),
            outer_walls: Vec::new(),
            rib_offset: [0.0; 2],
            tower_x: position[0],
            shared_bed_x,
            brim: 0.0,
            finished: false,
            current_block: None,
            wall_gaps: Vec::new(),
        })
    }

    pub(super) fn first_layer(&self) -> bool {
        self.plan.first_layer == Some(self.index)
    }

    pub(super) fn contact_entry_x(&self, x: f32, tool: usize) -> f32 {
        let distance = self.filaments[tool].interface_distance;
        let x = if x < self.plan.width / 2.0 {
            x - distance
        } else {
            x + distance
        };
        let offset = f64::from(-self.tower_x - self.rib_offset[0]);
        let [min, max] = self.shared_bed_x.map(|x| x + offset);
        f64::from(x).clamp(min, max) as f32
    }

    pub(super) fn flow_at(&self, height: f32) -> f32 {
        height * (self.plan.perimeter - height * (1.0 - std::f32::consts::PI / 4.0))
            / self.filaments[0].area
    }

    pub(super) fn first_speed(&self) -> f32 {
        let speed = self.first_layer_speed;
        if speed == 0.0 { 30.0 } else { speed }
    }

    pub(super) fn max_speed(&self) -> f32 {
        self.settings.process.print.wipe_tower_max_purge_speed.0 as f32 * 60.0
    }

    pub(super) fn finish_speed(&self, tool: usize) -> f32 {
        if self.first_layer() {
            (self.first_speed() * 60.0).min(self.max_speed())
        } else {
            (60.0 * self.filaments[tool].max_e_speed / self.flow).min(self.max_speed())
        }
    }

    pub(super) fn new_writer(&self, height: f32, width: f32, tool: usize) -> Writer {
        Writer::new(
            height,
            width,
            self.filaments[0].area,
            tool,
            self.settings.process.gcode.enable_arc_fitting == crate::ArcFittingMode::Enabled,
        )
    }

    pub(super) fn writer(&self, tool: usize) -> Writer {
        let mut writer = self.new_writer(self.height, self.plan.perimeter, tool);
        writer.configure_accelerations(self.settings, self.index == 0);
        writer.flow = self.flow;
        writer.max_e_speed = self.filaments[tool].max_e_speed;
        writer.set_y_shift(self.y_shift);
        writer
    }

    pub(super) fn finish_result(&mut self, writer: Writer, tool: usize) -> Result {
        let layer = &self.plan.layers[self.index];
        if !layer.combined_away
            && (!super::super::sparse_layers_skipped(self.settings)
                || layer.changes.iter().map(|c| c.depth).sum::<f32>() > 1e-3)
        {
            self.used[tool] += writer.used;
        }
        Result::from_writer(writer, self.z, self.height, tool, true)
    }
}
