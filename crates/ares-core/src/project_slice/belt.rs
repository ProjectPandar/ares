//! BeltTransformPipeline and the bounded belt print admission.

pub(super) mod back_transform;
pub(super) mod kinematics;

use crate::{
    BeltRotationAxis, Point3d, PrintValidationKind, ProcessDraftShield, ProcessPrintSequence,
    ProcessSupportStyle, ProcessSupportType, Project, ProjectObject, ProjectVolume,
    ProjectVolumeType, RemapAxis, SliceError,
    geometry::CoordinateScale,
    options::PrinterRemainingOptions,
    project::{Transform3d, effective_config::types::BoundedResolvedProjectConfig},
};

pub(super) const EPSILON: f64 = 1e-4;

mod active_purge;
pub(super) mod brim;
pub(super) use active_purge::align_active_purge_plans;
mod contour_admission;
mod filament_admission;
use filament_admission::{admits_independent_heads, admits_multiple_filaments};
pub(super) mod floor_context;
mod painted_support;
mod sequential_admission;
mod support_admission;
mod volume_admission;
use support_admission::{
    admits_modifier_manual, admits_negative_manual, admits_support_style, tree_support_layouts,
};

fn unsupported(feature: &str) -> SliceError {
    SliceError::UnsupportedProjectFeature(format!("belt_printer: {feature}"))
}

fn model_parts(source: &ProjectObject) -> impl Iterator<Item = &ProjectVolume> {
    source.volumes().iter().filter(|volume| {
        volume.volume_type() == ProjectVolumeType::ModelPart
            && !volume.mesh().triangles().is_empty()
    })
}

pub(super) fn admit(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    if !printer.belt_printer.0 {
        return Ok(());
    }
    let objects = resolved
        .objects
        .iter()
        .filter(|object| !object.print_objects.is_empty());
    let placements = objects
        .clone()
        .map(|object| object.print_objects.len())
        .sum::<usize>();
    if placements == 0 {
        // Leave the no-printable-placements result to the applied plate check.
        return Ok(());
    }
    let slots = resolved.logical_filament_count;
    for object in objects.clone() {
        let source = &project.objects()[object.source_object_index];
        if !volume_admission::admits_volumes(source, placements, resolved, object) {
            return Err(unsupported("volumes"));
        }
    }
    if resolved
        .usage
        .supported_used_filaments
        .iter()
        .any(|&slot| slot >= slots)
    {
        return Err(unsupported("materials"));
    }
    let validation_error = |message: &str| SliceError::Validate {
        kind: PrintValidationKind::Generic,
        message: message.to_owned(),
        plate_index: project.first_plate_id(),
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
    };
    // PrintApply.cpp:1956–1959 separates belt copies for the Print.cpp:2304–2309 count.
    let marked_count = objects
        .clone()
        .filter(|object| object.object.belt_purge_tower_object.0)
        .map(|object| object.print_objects.len())
        .sum::<usize>();
    let purge_enabled = printer.enable_belt_purge_tower.0;
    if purge_enabled && marked_count > 1 {
        return Err(validation_error(
            "The project contains multiple managed belt purge towers. Reload the plate or toggle the belt purge tower off and on to regenerate it.",
        ));
    }
    let print = &settings.process.print;
    if print.print_sequence == ProcessPrintSequence::ByObject
        && !sequential_admission::admits(project, resolved, marked_count)
    {
        return Err(unsupported("instances"));
    }
    let active_purge = purge_enabled && slots > 1 && marked_count == 1;
    let lone_prism = active_purge && placements == 1;
    let purge_with_models = active_purge && !lone_prism;
    if slots > 1 {
        let independent_heads = settings.project.print.nozzle_diameter.0.len() == 2
            && !active_purge
            && admits_independent_heads(project, resolved)?;
        for object in objects
            .clone()
            .filter(|object| !purge_with_models || !object.object.belt_purge_tower_object.0)
        {
            let source = &project.objects()[object.source_object_index];
            // BeltPurge.cpp:109–123,170–183 leaves a lone prism intact without a tool change.
            if lone_prism
                && (resolved.usage.supported_used_filaments.len() != 1
                    || !project.curr_plate_custom_gcodes().gcodes.is_empty()
                    || object.object.enable_support.0
                    || !source.layer_height_profile().is_empty()
                    || !source.layer_config_ranges().is_empty())
            {
                return Err(unsupported("active_purge"));
            }
            if !independent_heads && !admits_multiple_filaments(project, resolved, source) {
                return Err(unsupported("materials"));
            }
        }
    }
    if objects.clone().any(|o| o.object.raft_layers.0 > 0) {
        let message = "Raft is not compatible with belt printer mode.";
        return Err(validation_error(message));
    }

    let support_brim = brim::admits_support_brim(resolved, objects.clone());
    for object in objects.clone() {
        let options = &object.object;
        let source = &project.objects()[object.source_object_index];
        // The volume checks above already validate the support mode of annotated objects.
        let annotated = source.volumes().iter().any(|volume| {
            matches!(
                volume.volume_type(),
                ProjectVolumeType::SupportEnforcer | ProjectVolumeType::SupportBlocker
            )
        });
        let admits_placements = match (options.support_type, options.support_style) {
            (
                ProcessSupportType::TreeAuto,
                ProcessSupportStyle::Default | ProcessSupportStyle::TreeStrong,
            ) => true,
            (
                ProcessSupportType::NormalManual,
                ProcessSupportStyle::Default
                | ProcessSupportStyle::Grid
                | ProcessSupportStyle::Snug,
            ) => true,
            (ProcessSupportType::NormalAuto, _) => true,
            (
                ProcessSupportType::TreeAuto,
                ProcessSupportStyle::TreeHybrid
                | ProcessSupportStyle::Organic
                | ProcessSupportStyle::TreeSlim,
            ) => slots == 1,
            _ => false,
        };
        if placements > 1 && options.enable_support.0 && !annotated && !admits_placements {
            return Err(unsupported("multi_placement_support"));
        }
        let (hybrid_landing_layout, organic_layout) =
            tree_support_layouts(resolved, object, source, placements);
        // PrintObject.cpp:5095-5127 + PrintApply.cpp:1956-1959: per-PrintObject
        // normal generation, no volume-count or style condition upstream.
        let ordinary_multipart = options.support_type == ProcessSupportType::NormalAuto
            && source.volumes().len() > 1
            && source
                .volumes()
                .iter()
                .all(|volume| volume.volume_type() == ProjectVolumeType::ModelPart);
        let admits_manual_volume = admits_negative_manual(placements, options, source)
            || admits_modifier_manual(placements, options, source);
        if options.enable_support.0
            && !annotated
            && (source.volumes().len() != 1 && !ordinary_multipart && !admits_manual_volume
                || (options.support_type != ProcessSupportType::NormalManual
                    && !admits_support_style(options, None, hybrid_landing_layout, organic_layout))
                || !painted_support::admits(
                    resolved,
                    object,
                    source,
                    painted_support::Layout {
                        placements,
                        support_brim,
                        organic_layout,
                    },
                )
                || (!support_brim && brim::enabled(settings, options)))
        {
            return Err(unsupported("support"));
        }
    }
    if print.draft_shield != ProcessDraftShield::Disabled {
        return Err(validation_error(
            "Draft shield is not compatible with belt printer mode.",
        ));
    }
    if print.spiral_mode.0 {
        // Print::validate queries PrintObject::has_belt_brim before the vase checks.
        if objects
            .clone()
            .any(|object| brim::enabled(settings, &object.object))
        {
            return Err(validation_error(
                "Brim is not compatible with spiral vase mode on a belt printer. Disable one of them.",
            ));
        }
        if slots != 1 || objects.clone().any(|object| object.object.enable_support.0) {
            return Err(unsupported("spiral_mode"));
        }
        crate::print::validate::validate_spiral_copies(resolved, project.first_plate_id())?;
    }
    let two_slot_outer_brim = placements == 2
        && slots == 2
        && resolved.usage.supported_used_filaments.len() == 2
        && !purge_enabled;
    if placements > 1
        && !support_brim
        && !brim::admits_placements(settings, slots, two_slot_outer_brim, objects.clone())
    {
        return Err(unsupported("multi_placement_brim"));
    }
    contour_admission::admit(project, objects, placements)?;
    let angle = printer.belt_slice_rotation_angle.0;
    // Finite half turns slice upstream (`BeltTransform.cpp:99-105`); the
    // machine-frame tilt is inactive there (`MachineFrameTransform.cpp:35-39`).
    if !angle.is_finite() {
        return Err(unsupported("belt_slice_rotation"));
    }

    let [x, y, z] = remap_axes(printer).map(|(index, _)| index);
    if x == y || x == z || y == z {
        return Err(unsupported("gcode_remap"));
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct BeltRotation {
    axis: BeltRotationAxis,
    sin: f64,
    cos: f64,
}

impl BeltRotation {
    pub(super) fn from_printer(printer: &PrinterRemainingOptions) -> Option<Self> {
        let axis = printer.belt_slice_rotation;
        let angle = printer.belt_slice_rotation_angle.0;
        // BeltTransform.hpp:56–60 includes in-plane rotation.
        (printer.belt_printer.0 && axis != BeltRotationAxis::None && angle.abs() > EPSILON).then(
            || {
                let (sin, cos) = back_transform::deg2rad(angle).sin_cos();
                Self { axis, sin, cos }
            },
        )
    }

    pub(super) fn forward(self) -> Transform3d {
        back_transform::rotation_transform(self.axis, self.sin, self.cos)
    }
}

pub(super) fn remap_axes(printer: &PrinterRemainingOptions) -> [(usize, RemapAxis); 3] {
    [
        printer.gcode_remap_x,
        printer.gcode_remap_y,
        printer.gcode_remap_z,
    ]
    .map(|axis| {
        let index = match axis {
            RemapAxis::PosX | RemapAxis::NegX | RemapAxis::RevX => 0,
            RemapAxis::PosY | RemapAxis::NegY | RemapAxis::RevY => 1,
            RemapAxis::PosZ | RemapAxis::NegZ | RemapAxis::RevZ => 2,
        };
        (index, axis)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BeltSlice {
    pub(super) height: f64,
    pub(super) centered_transform: Transform3d,
    pub(super) print_z_offset: f64,
    pub(super) floor: Option<BeltFloor>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BeltFloor {
    axis: usize,
    shear: f64,
    shift: f64,
}

impl BeltFloor {
    pub(super) fn height(self, xy: [f64; 2], z: f64, width: f64) -> f64 {
        z - (self.shear * xy[self.axis] + self.shift) - 0.5 * width * self.shear.abs()
    }
}

impl BeltSlice {
    pub(super) fn new(
        rotation: BeltRotation,
        source: &ProjectObject,
        group: &crate::project::effective_config::types::ResolvedPrintObjectConfig,
        scale: CoordinateScale,
    ) -> Result<Self, SliceError> {
        let center = super::centering::center(source, group, scale)?;
        let center = Point3d::new(scale.unscale(center.x()), scale.unscale(center.y()), 0.);
        let centered = group
            .transform
            .pretranslated(Point3d::new(-center.x, -center.y, 0.));
        let forward = rotation.forward();
        let rotated = forward.then(centered);
        let mut lower = [f64::INFINITY; 3];
        let mut upper = [f64::NEG_INFINITY; 3];
        let floor = match rotation.axis {
            BeltRotationAxis::X => Some((1, rotation.sin / rotation.cos)),
            BeltRotationAxis::Y => Some((0, -rotation.sin / rotation.cos)),
            BeltRotationAxis::None | BeltRotationAxis::Z => None,
        }
        .filter(|(_, shear)| rotation.cos.abs() > EPSILON && shear.abs() >= EPSILON)
        .map(|(axis, shear)| BeltFloor {
            axis,
            shear,
            shift: 0.,
        });
        let floor_z = |p: Point3d| floor.map_or(0., |floor| floor.shear * [p.x, p.y][floor.axis]);
        let margin = floor.map_or(0., |floor| 10. * floor.shear.abs());
        let mut min_z = f64::INFINITY;
        for volume in model_parts(source) {
            let local = centered.then(volume.transform());
            let rotated_volume = rotated.then(volume.transform());
            for &vertex in volume.mesh().vertices() {
                let point = local.transform_point(vertex);
                let xyz = [point.x, point.y, point.z];
                lower = std::array::from_fn(|i| lower[i].min(xyz[i]));
                upper = std::array::from_fn(|i| upper[i].max(xyz[i]));
                let rotated_point = rotated_volume.transform_point(vertex);
                min_z = min_z.min(rotated_point.z).min(floor_z(rotated_point));
            }
        }
        let belt_min_z = min_z - margin;
        let lift = (-belt_min_z).max(0.);
        // BeltTransform.cpp:151–168 estimates the below-footprint floor from
        // the eight bbox corners, while BeltSliceStrategy.cpp scans the mesh.
        let (mut bottom, mut top) = (f64::INFINITY, f64::NEG_INFINITY);
        let bounds = [lower, upper];
        for corner in 0..8 {
            let [x, y, z] = std::array::from_fn(|i| bounds[(corner >> i) & 1][i]);
            let point = forward.transform_point(Point3d::new(x, y, z));
            bottom = bottom.min(point.z).min(floor_z(point));
            top = top.max(point.z);
        }
        // PrintObjectSlice.cpp:995–1025 accumulates the three terms separately.
        let mut correction = belt_min_z.min(0.);
        correction += forward.transform_point(center).z;

        let placed = source.instances()[group.instance_indices[0]]
            .transform()
            .transform_point(Point3d::new(0., 0., 0.));
        // The scaled bed shift is the instance shift with its integer center removed.
        let shift = |mm| {
            scale
                .checked_scale(mm)
                .map(|coord| scale.unscale(coord))
                .ok_or_else(super::raw_intersections::coordinate_error)
        };
        let d = Point3d::new(shift(placed.x)?, shift(placed.y)?, 0.);
        let rotated_d = forward.transform_point(d);
        let delta = Point3d::new(rotated_d.x - d.x, rotated_d.y - d.y, rotated_d.z - d.z);
        correction += delta.z;
        let print_z_offset = if correction.abs() > EPSILON {
            correction
        } else {
            0.
        };
        // PrintObjectSlice.cpp:910–921,1035–1041: lift the plane, then
        // shift it by the same correction as Layer::print_z.
        Ok(Self {
            height: top - (bottom - margin),
            centered_transform: rotated.pretranslated(Point3d::new(0., 0., lift)),
            print_z_offset,
            floor: floor.map(|floor| BeltFloor {
                shift: lift + print_z_offset,
                ..floor
            }),
        })
    }
}
