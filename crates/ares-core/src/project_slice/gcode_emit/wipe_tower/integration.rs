//! `GCode.hpp::WipeTowerIntegration` and `GCode.cpp:1497–1534` Type2 cursor.
use super::{Data, wait_position::WaitPosition};
use crate::{
    SliceError, geometry::CoordinateScale,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Priming {
    Disabled,
    Clear,
    Overlapping,
}

pub(in crate::project_slice::gcode_emit) struct Integration {
    pub(super) data: Rc<Data>,
    pub(super) position: [f32; 2],
    pub(super) angle: f32,
    pub(super) offsets: Vec<[f32; 2]>,
    pub(super) semm: bool,
    pub(super) priming: Priming,
    pub(super) wait_position: WaitPosition,
    no_sparse: bool,
    layer: Option<usize>,
    change: usize,
    last_z: f64,
    first_print: bool,
    layer_joined: bool,
    z_offset: f64,
    extra_wall: bool,
}

impl Integration {
    pub(in crate::project_slice::gcode_emit) fn timelapse_footprint(
        &self,
        rotation_degrees: f32,
        scale: CoordinateScale,
    ) -> ([[f64; 2]; 2], [f32; 2]) {
        let bounds = self.data.bounding_box_mm(scale);
        let position = if self.data.type1 {
            // Print.cpp:5491–5494: Type1 applies its rib offset without rotation.
            let [x, y] = self.position;
            let [dx, dy] = self.data.rib_offset;
            [x + dx, y + dy]
        } else {
            // Print.cpp:5613–5622: rotate the Type2 rib offset, not the bounds.
            let angle = std::f32::consts::PI * rotation_degrees / 180.0;
            super::postprocess::transform(self.data.rib_offset, self.position, angle)
        };
        (bounds, position)
    }

    pub(in crate::project_slice::gcode_emit) fn used_filament(&self, tool: usize) -> f64 {
        f64::from(self.data.used_filament[tool])
    }

    pub(in crate::project_slice::gcode_emit) fn tool_changes(&self) -> usize {
        self.data.tool_changes
    }
    pub(in crate::project_slice::gcode_emit) fn priming_enabled(&self) -> bool {
        self.priming != Priming::Disabled
    }

    /// Whether the tower is the Type1 generation (`Data::type1`), the
    /// distinction `GCode::wipe_tower_type()` reports upstream.
    pub(in crate::project_slice::gcode_emit) fn is_type1(&self) -> bool {
        self.data.type1
    }

    pub(in crate::project_slice::gcode_emit) fn insert_placeholders(
        &self,
        config: &mut super::super::value::Config,
    ) {
        use super::super::value::Value;
        config.insert("has_wipe_tower", Value::option_bool(true));
        self.wait_position.insert_startup(config);
        config.insert(
            "total_toolchanges",
            Value::Integer(self.tool_changes() as i64),
        );
        config.insert(
            "has_single_extruder_multi_material_priming",
            Value::option_bool(self.priming_enabled()),
        );
    }
    pub(in crate::project_slice::gcode_emit) fn new(
        data: Data,
        traversal: &PreparedPostClassicTraversal,
        used_filaments: &[usize],
        priming_overlap: bool,
    ) -> Result<Self, SliceError> {
        let settings = &traversal.resolved.views.full;
        let position = super::plate_position(traversal).map(|value| value as f32);
        let project = &settings.project.print;
        Ok(Self {
            position,
            wait_position: WaitPosition::new(&data, position, settings, traversal.scale)?,
            angle: settings.process.print.wipe_tower_rotation_angle.0 as f32 / 180.0
                * std::f32::consts::PI,
            offsets: settings
                .project
                .gcode
                .filament_map
                .0
                .iter()
                .map(|id| {
                    let offset = crate::options::vector_at::opt(
                        &project.extruder_offset.0,
                        (id.0 - 1) as usize,
                    );
                    offset.map_or([0.0, 0.0], |offset| [offset.x as f32, offset.y as f32])
                })
                .collect(),
            semm: settings.printer.gcode.single_extruder_multi_material.0,
            priming: if data.type1
                || !settings
                    .process
                    .gcode
                    .single_extruder_multi_material_priming
                    .0
            {
                Priming::Disabled
            } else if priming_overlap {
                Priming::Overlapping
            } else {
                Priming::Clear
            },
            no_sparse: super::sparse_layers_skipped(settings),
            layer: None,
            change: 0,
            first_print: true,
            layer_joined: false,
            z_offset: settings.printer.remaining.z_offset.0,
            extra_wall: settings.process.print.timelapse_type
                == crate::ProcessTimelapseType::Smooth
                || (settings.process.gcode.enable_wrapping_detection.0
                    && settings.printer.gcode.wrapping_exclude_area.0.len() > 2
                    && used_filaments.len() <= 1),
            last_z: settings.printer.remaining.z_offset.0,
            data: Rc::new(data),
        })
    }

    pub(in crate::project_slice::gcode_emit) fn next_layer(&mut self) {
        self.layer = Some(self.layer.map_or(0, |layer| layer + 1));
        self.change = 0;
        self.first_print = true;
        self.layer_joined = false;
    }

    /// `WipeTowerIntegration::join_layer` (v2.5.5 135f383e): continue the
    /// current tower layer for a joined layer; do not reset the change index
    /// or the first-print state.
    pub(in crate::project_slice::gcode_emit) fn join_layer(&mut self) {
        self.layer_joined = true;
    }

    fn joined_tower_z(&self, layer: usize) -> Option<f64> {
        let changes = self.data.changes.get(layer)?;
        changes
            .first()
            .map(|change| f64::from(change.print_z) + self.z_offset)
    }

    /// `GCode.cpp:2142–2166`.
    pub(in crate::project_slice::gcode_emit) fn has_gcode(
        &self,
        needs_change: bool,
        finish_layer: bool,
        traversal: &PreparedPostClassicTraversal,
    ) -> Result<bool, SliceError> {
        let layer = self.layer.expect("tower dispatch follows next_layer");
        let Some(changes) = self.data.changes.get(layer) else {
            return Ok(false);
        };
        if self.extra_wall && self.first_print {
            return Ok(true);
        }
        if !needs_change && !finish_layer {
            return Ok(false);
        }
        if self.change >= changes.len() {
            return Err(super::slicing_error(traversal, super::MISSING_TOWER_RESULT));
        }
        Ok(if self.no_sparse {
            !layer_is_sparse(changes)
        } else {
            !layer_combined_away(changes)
        })
    }

    pub(super) fn first_wall(&mut self) -> Option<(usize, Option<f64>)> {
        let layer = self.layer.expect("tower dispatch follows next_layer");
        let changes = self.data.changes.get(layer)?;
        if !self.data.type1 || !self.extra_wall || !self.first_print {
            return None;
        }
        let ignore = layer_is_sparse(changes);
        let z = if self.no_sparse {
            Some(
                self.last_z
                    + if ignore {
                        0.0
                    } else {
                        f64::from(changes[0].layer_height)
                    },
            )
        } else if self.layer_joined {
            self.joined_tower_z(layer)
        } else {
            None
        };
        self.change += 1;
        self.first_print = false;
        Some((layer, z))
    }

    pub(super) fn next(
        &mut self,
        needs_change: bool,
        finish_layer: bool,
        traversal: &PreparedPostClassicTraversal,
    ) -> Result<Option<(usize, usize, Option<f64>)>, SliceError> {
        let layer = self.layer.expect("tower dispatch follows next_layer");
        let Some(changes) = self.data.changes.get(layer) else {
            return Ok(None);
        };
        if !needs_change && !finish_layer {
            return Ok(None);
        }
        if self.change >= changes.len() {
            return Err(super::slicing_error(traversal, super::MISSING_TOWER_RESULT));
        }
        let ignore = if self.no_sparse {
            (self.data.type1 || layer != 0) && layer_is_sparse(changes)
        } else {
            layer_combined_away(changes)
        };
        if ignore {
            return Ok(None);
        }
        let z = if self.no_sparse {
            Some(
                self.last_z
                    + if self.change == 0 {
                        f64::from(changes[0].layer_height)
                    } else {
                        0.0
                    },
            )
        } else if self.layer_joined {
            self.joined_tower_z(layer)
        } else {
            None
        };
        let change = self.change;
        self.change += 1;
        self.last_z = z.unwrap_or(-1.0);
        Ok(Some((layer, change, z)))
    }
}

fn layer_combined_away(changes: &[super::result::ToolChangeResult]) -> bool {
    changes.first().is_some_and(|result| result.combined_away)
}

fn layer_is_sparse(changes: &[super::result::ToolChangeResult]) -> bool {
    changes.len() == 1 && changes[0].initial_tool == changes[0].new_tool
}
