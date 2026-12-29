//! `TreeSupport.cpp:1519-1598` roof, floor and first-roof extrusion.

use super::super::drawing::groups::{AreaGroup, AreaKind};
use super::{
    ToolpathInput,
    fill::{FillSettings, Filler},
    geometry_error,
    loops::perimeter_and_inner_brim,
    perimeter::PerimeterInfill,
};
use crate::{
    ExtrusionRole, ProcessSupportInterfacePattern, SliceError,
    geometry::{ExPolygon, JoinType, Point, difference_ex, offset_expolygon},
    project_slice::{
        perimeters::types::Flow,
        raft::fill_params::RaftFillPattern,
        support_material::{
            SupportExtrusionEntity,
            ironing::{IroningInput, append_support_ironing},
        },
    },
};

pub(super) struct InterfaceArea<'a, 's> {
    pub(super) input: &'a ToolpathInput<'s>,
    pub(super) area: &'a ExPolygon,
    pub(super) group: &'a AreaGroup,
    pub(super) support_flow: Flow,
    pub(super) interface_flow: Flow,
    pub(super) layer_id: usize,
    pub(super) ironing_layer_id: usize,
    pub(super) print_z: f64,
    pub(super) support_above: &'a [ExPolygon],
}

impl InterfaceArea<'_, '_> {
    pub(super) fn append(
        &self,
        destination: &mut Vec<SupportExtrusionEntity>,
    ) -> Result<(), SliceError> {
        let input = self.input;
        let roof_density = if input.object.support_ironing.0 {
            input.parameters.top_interface_density
        } else {
            input.interface_density(false)
        };
        let wall_count = input.object.tree_support_wall_count.0 as usize;
        // Support/TreeSupport.cpp:1705–1718 skips interface brim walls on the belt.
        let areas = if self.layer_id == 0 && !input.belt_floor {
            let flow = if input.raft_layers == 0 {
                input.brim_flow
            } else {
                self.support_flow
            };
            let role = if self.group.kind == AreaKind::Roof && !self.group.interface_as_base {
                ExtrusionRole::SupportMaterialInterface
            } else {
                ExtrusionRole::SupportMaterial
            };
            destination.extend(
                perimeter_and_inner_brim(self.area, wall_count, flow, role, input.scale)
                    .map_err(geometry_error)?,
            );
            offset_expolygon(
                self.area,
                -flow.scaled_spacing(input.scale) as f32,
                JoinType::Miter,
                3.0,
            )
            .map_err(geometry_error)?
        } else if self.group.kind == AreaKind::RoofFirst {
            offset_expolygon(
                self.area,
                (0.5 * self.support_flow.scaled_width(input.scale) as f64) as f32,
                JoinType::Miter,
                3.0,
            )
            .map_err(geometry_error)?
        } else {
            vec![self.area.clone()]
        };
        let fill = FillSettings {
            density: match self.group.kind {
                AreaKind::Floor => input.interface_density(true),
                AreaKind::Roof => roof_density,
                AreaKind::RoofFirst => roof_density,
                AreaKind::Base => input.interface_density(false),
            },
            dont_sort: false,
            flow: if self.group.interface_as_base {
                self.support_flow
            } else {
                self.interface_flow
            },
            role: if self.group.interface_as_base {
                ExtrusionRole::SupportMaterial
            } else {
                ExtrusionRole::SupportMaterialInterface
            },
        };
        let mut filler = Filler {
            scale: input.scale,
            pattern: input.parameters.contact_fill_pattern,
            spacing: f64::from(self.interface_flow.spacing),
            angle: (f64::from(input.base_angle()) + std::f64::consts::FRAC_PI_2) as f32,
            reference: Some(Point::new(0, 0)),
        };
        if self.group.kind == AreaKind::RoofFirst {
            filler.pattern = RaftFillPattern::Rectilinear;
            filler.angle = input
                .parameters
                .support_interface_angle(input.object, self.group.interface_id);
            let mut entities = Vec::new();
            filler
                .perimeter_and_infill(
                    &mut entities,
                    self.area,
                    PerimeterInfill {
                        wall_count: 1,
                        fill: FillSettings {
                            density: roof_density,
                            dont_sort: true,
                            ..fill
                        },
                        infill_first: false,
                    },
                )
                .map_err(geometry_error)?;
            if !entities.is_empty() {
                destination.push(SupportExtrusionEntity::NoSort(entities));
            }
            self.iron_uncovered_roof(destination)?;
            return Ok(());
        }
        let mut fill = fill;
        match input.object.support_interface_pattern {
            ProcessSupportInterfacePattern::Grid => {
                filler.angle = input.base_angle();
                fill.dont_sort = true;
            }
            ProcessSupportInterfacePattern::RectilinearInterlaced => {
                filler.angle = input
                    .parameters
                    .support_interface_angle(input.object, self.group.interface_id);
                fill.dont_sort = true;
            }
            ProcessSupportInterfacePattern::Auto
            | ProcessSupportInterfacePattern::Rectilinear
            | ProcessSupportInterfacePattern::Concentric
            | ProcessSupportInterfacePattern::SpiralInset => {}
        }
        filler
            .append(destination, &areas, fill)
            .map_err(geometry_error)?;
        if self.group.kind == AreaKind::Roof {
            self.iron_uncovered_roof(destination)?;
        }
        Ok(())
    }

    fn iron_uncovered_roof(
        &self,
        destination: &mut Vec<SupportExtrusionEntity>,
    ) -> Result<(), SliceError> {
        let input = self.input;
        if !input.object.support_ironing.0 || self.group.interface_as_base {
            return Ok(());
        }
        let inset = 0.5 * self.interface_flow.scaled_spacing(input.scale) as f64;
        let mut polys = offset_expolygon(self.area, -inset as f32, JoinType::Square, 3.0)
            .map_err(geometry_error)?;
        if !self.support_above.is_empty() {
            polys = difference_ex(&polys, self.support_above).map_err(geometry_error)?;
        }
        if polys.is_empty() {
            return Ok(());
        }
        let angle = input
            .parameters
            .support_interface_angle(input.object, self.group.interface_id);
        let ironing_input = IroningInput {
            object: input.object,
            parameters: input.parameters,
            upper: None,
            layer_id: self.ironing_layer_id,
            print_z: self.print_z,
            scale: input.scale,
        };
        append_support_ironing(destination, polys, angle, &ironing_input)
    }
}
