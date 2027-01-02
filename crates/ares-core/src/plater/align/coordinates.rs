//! Align and distribute whole instances in the chosen coordinate frame
//! (`GLGizmoAlignment.cpp:24-49, 57-94, 276-531, 581-619`). See
//! `docs/architecture/2026-12-25-plater-object-align.md`.

use std::collections::BTreeSet;

use super::super::PlaterSession;
use super::frame;
use super::{AlignParent, AlignType, DistributeType, MIN_DISPLACEMENT};
use crate::{CoordinateType, SliceError};

fn selected(
    session: &PlaterSession,
    instances: &[(usize, usize)],
) -> Result<Vec<(usize, usize)>, SliceError> {
    let mut out = BTreeSet::new();
    for &(object, instance) in instances {
        session.check(object, instance)?;
        out.insert((object, instance));
    }
    Ok(out.into_iter().collect())
}

fn box_coordinate(box_: ([f64; 3], [f64; 3]), align_type: AlignType, axis: usize) -> f64 {
    match align_type {
        AlignType::XMin | AlignType::YMin | AlignType::ZMin => box_.0[axis],
        AlignType::XMax | AlignType::YMax | AlignType::ZMax => box_.1[axis],
        AlignType::XCenter | AlignType::YCenter | AlignType::ZCenter => {
            (box_.0[axis] + box_.1[axis]) * 0.5
        }
    }
}

impl PlaterSession {
    /// `GLGizmoAlignment::align_objects` (`:57-76`, `:136-444`) in
    /// `coordinates` over explicit selected copies. Object basis follows
    /// `reference_basis` (`:581-592`): whole-object plate alignment stays world.
    pub fn align_instances(
        &mut self,
        instances: &[(usize, usize)],
        align_type: AlignType,
        parent: AlignParent,
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        let instances = selected(self, instances)?;
        let refusal = || {
            SliceError::InvalidInput(
                "aligning requires at least two selected instances".to_string(),
            )
        };
        if instances.is_empty() {
            return Err(refusal());
        }
        let plate = match parent {
            AlignParent::Selection => None,
            AlignParent::Plate => {
                if align_type.is_z() {
                    return Err(refusal());
                }
                let first = self.plates.holding_plate(instances[0]);
                match first {
                    Some(held)
                        if instances
                            .iter()
                            .all(|&key| self.plates.holding_plate(key) == Some(held)) =>
                    {
                        Some(held)
                    }
                    _ => return Err(refusal()),
                }
            }
        };
        let any_auto_drop = self.selected_auto_drop_on(&instances);
        if (parent == AlignParent::Selection && instances.len() < 2)
            || (align_type.is_z() && any_auto_drop)
        {
            return Err(refusal());
        }
        let basis = if parent == AlignParent::Plate {
            frame::IDENTITY
        } else {
            frame::basis(&self.project, instances[0], coordinates)
        };
        let boxes: Vec<_> = instances
            .iter()
            .map(|&key| frame::instance_box_in_frame(&self.project, key, basis))
            .collect();
        if boxes
            .iter()
            .any(|(min, max)| min.iter().zip(max).any(|(lo, hi)| lo > hi))
        {
            return Err(SliceError::InvalidInput(
                "selected objects have no model-part volume".to_string(),
            ));
        }
        let axis = align_type.axis();
        let is_min = align_type.is_min();
        let is_center = align_type.is_center();
        let coordinates: Vec<f64> = boxes
            .iter()
            .map(|&box_| box_coordinate(box_, align_type, axis))
            .collect();
        let union = if is_center {
            let lo = boxes
                .iter()
                .map(|(min, _)| min[axis])
                .fold(f64::MAX, f64::min);
            let hi = boxes
                .iter()
                .map(|(_, max)| max[axis])
                .fold(f64::MIN, f64::max);
            (lo + hi) * 0.5
        } else if is_min {
            coordinates.iter().copied().fold(f64::MAX, f64::min)
        } else {
            coordinates.iter().copied().fold(f64::MIN, f64::max)
        };
        let reference = if let Some(held) = plate {
            let (mut lo, mut hi) = self.plates.plate_box(self.plates.plates[held].origin);
            hi[2] = boxes.iter().map(|(_, max)| max[2]).fold(f64::MIN, f64::max);
            for axis in 0..3 {
                lo[axis] += 0.1;
                hi[axis] -= 0.1;
            }
            box_coordinate((lo, hi), align_type, axis)
        } else {
            union
        };
        for (&key, &coordinate) in instances.iter().zip(&coordinates) {
            let shift = match plate {
                Some(_) => reference - union,
                None => reference - coordinate,
            };
            if is_center || shift.abs() > MIN_DISPLACEMENT {
                let displacement = frame::axis_displacement(basis, axis, shift);
                self.translate_alignment(key, displacement)?;
            }
        }
        self.drop_after_alignment()?;
        Ok(())
    }

    /// `GLGizmoAlignment::distribute_objects_generic` (`:447-531`).
    pub fn distribute_instances(
        &mut self,
        instances: &[(usize, usize)],
        distribute_type: DistributeType,
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        let instances = selected(self, instances)?;
        if instances.len() < 3 || (distribute_type.is_z() && self.selected_auto_drop_on(&instances))
        {
            return Err(SliceError::InvalidInput(
                "distributing requires at least three selected instances".to_string(),
            ));
        }
        let basis = frame::basis(&self.project, instances[0], coordinates);
        let axis = distribute_type.axis();
        let mut entries: Vec<((usize, usize), f64)> = Vec::with_capacity(instances.len());
        for &key in &instances {
            let box_ = frame::instance_box_in_frame(&self.project, key, basis);
            entries.push((key, (box_.0[axis] + box_.1[axis]) * 0.5));
        }
        entries.sort_by(|a, b| a.1.total_cmp(&b.1));
        let min_coord = entries[0].1;
        let max_coord = entries[entries.len() - 1].1;
        let interval = (max_coord - min_coord) / (entries.len() - 1) as f64;
        for (i, &(key, coord)) in entries.iter().enumerate().skip(1).take(entries.len() - 2) {
            let offset = min_coord + i as f64 * interval - coord;
            if offset.abs() > MIN_DISPLACEMENT {
                let displacement = frame::axis_displacement(basis, axis, offset);
                self.translate_alignment(key, displacement)?;
            }
        }
        self.drop_after_alignment()?;
        Ok(())
    }
}
