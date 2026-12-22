//! Belt-printer terms of `AutoArranger`'s objective (`Arrange.cpp:534-584,847-941`).

use std::collections::BTreeSet;

use super::super::nest::Alignment;
use super::super::nest::geometry::NBox;
use super::super::nest::item::Item;
use super::super::{Point, SCALING_FACTOR};
use super::Arranger;

fn at(point: Point, axis: i32) -> f64 {
    if axis == 0 {
        point.x() as f64
    } else {
        point.y() as f64
    }
}

impl Arranger {
    /// `corner_packing`: belt printers also pack from the leading corner.
    pub(super) fn corner_packing(&self) -> bool {
        self.params.is_belt || self.starting_point == Alignment::BottomLeft
    }

    /// Position along the belt in print order: increasing from the end that prints first.
    fn belt_pos(&self, point: Point) -> f64 {
        let position = at(point, self.params.belt_axis);
        if self.params.belt_reversed {
            -position
        } else {
            position
        }
    }

    fn belt_start(&self, bb: NBox) -> f64 {
        let corner = if self.params.belt_reversed {
            bb.max
        } else {
            bb.min
        };
        self.belt_pos(corner)
    }

    fn belt_end(&self, bb: NBox) -> f64 {
        let corner = if self.params.belt_reversed {
            bb.min
        } else {
            bb.max
        };
        self.belt_pos(corner)
    }

    /// An item's far edge in print order, with the pull toward the near lateral edge and the
    /// bottom-left heuristic's penalty for sitting behind the belt start.
    fn dist_along_belt(&self, ibb: NBox) -> f64 {
        let bin = self.bin.bounding_box();
        let lateral = 1 - self.params.belt_axis;
        let lat = at(ibb.min, lateral) - at(bin.min, lateral);
        let mut d = self.belt_end(ibb) - self.belt_start(bin);
        d += if lat < 0.0 { 10.0 * -lat } else { 0.1 * lat };
        let behind = self.belt_start(ibb) - self.belt_start(bin);
        if behind < 0.0 {
            d += 10.0 * -behind;
        }
        self.norm(d)
    }

    pub(super) fn corner_bindist(&self, ibb: NBox, origin: Point) -> f64 {
        if self.params.is_belt {
            self.dist_along_belt(ibb)
        } else {
            self.dist_for_bottom_left(ibb, origin)
        }
    }

    /// On a belt, parts print in belt order, so every colour change between parts is a filament
    /// change. Charge an item for every packed item of another colour it does not fully follow,
    /// counting the tilted layers that reach `belt_tilt_slope * height` past the far edge.
    pub(super) fn belt_color_penalty(&self, packed: &[&Item], item: &Item, ibb: NBox) -> f64 {
        if !self.params.is_belt || self.params.is_seq_print {
            return 0.0;
        }
        let item_colours: BTreeSet<i32> = item.extrude_ids.iter().copied().collect();
        let item_start = self.belt_start(ibb);
        let mut penalty = 0.0;
        for packed in packed {
            if packed.is_virt_object {
                continue;
            }
            let packed_colours: BTreeSet<i32> = packed.extrude_ids.iter().copied().collect();
            let same_colour =
                item_colours.is_subset(&packed_colours) || packed_colours.is_subset(&item_colours);
            if same_colour {
                continue;
            }
            let slope = packed.height * f64::from(self.params.belt_tilt_slope);
            if item_start < self.belt_end(packed.bounding_box()) + slope / SCALING_FACTOR {
                penalty += 10.0;
            }
        }
        penalty
    }
}
