//! Support layer and floor frames on a belt.

use std::borrow::Cow;

use crate::{
    options::PrinterRemainingOptions,
    project_slice::{
        belt::{EPSILON, floor_context::BeltFloorContext},
        layers::{PlannedLayer, PlannedPrintObject},
        support_material::install_layers::InstalledSupportLayer,
    },
};

pub(super) struct SupportFrame<'a> {
    pub(super) layers: Cow<'a, [PlannedLayer]>,
    pub(super) floor: Option<BeltFloorContext>,
    pub(super) global_floor: Option<BeltFloorContext>,
    pub(super) tilt_slope: [f64; 2],
    offset: f64,
}

impl<'a> SupportFrame<'a> {
    pub(super) fn new(plan: &'a PlannedPrintObject, printer: &PrinterRemainingOptions) -> Self {
        // PrintObject.cpp:5095–5144 installs both normal and Organic layers in global Z.
        let offset = plan.belt_slice.map_or(0.0, |slice| slice.print_z_offset);
        let offset = if offset.abs() > EPSILON { offset } else { 0.0 };
        let mut layers = Cow::Borrowed(plan.layers.as_slice());
        if offset != 0.0 {
            for layer in layers.to_mut() {
                layer.print_z -= offset;
            }
        }
        let global_floor = super::super::global_belt_floor(plan, printer);
        let floor = global_floor.map(|floor| floor.local(offset));
        Self {
            layers,
            floor,
            global_floor,
            tilt_slope: super::super::build_plate_tilt_slope(printer),
            offset,
        }
    }

    pub(super) fn offset(&self) -> f64 {
        self.offset
    }

    pub(super) fn restore_if(&self, layers: &mut [InstalledSupportLayer], shifted: bool) {
        if shifted {
            self.restore(layers);
        }
    }

    pub(super) fn restore(&self, layers: &mut [InstalledSupportLayer]) {
        if self.offset != 0.0 {
            for layer in layers {
                layer.print_z += self.offset;
            }
        }
    }
}
