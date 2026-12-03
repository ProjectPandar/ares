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
mod filament_admission;
use filament_admission::admits_multiple_filaments;
pub(super) mod floor_context;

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
    if placements == 0 || settings.process.print.print_sequence != ProcessPrintSequence::ByLayer {
        return Err(unsupported("instances"));
    }
    let slots = resolved.logical_filament_count;
    for object in objects.clone() {
        let source = &project.objects()[object.source_object_index];
        let volumes = source.volumes();
        if model_parts(source).next().is_none()
            || volumes.iter().any(|volume| match volume.volume_type() {
                ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier => false,
                // Negative-volume admission is limited to the witnessed placement path.
                ProjectVolumeType::NegativeVolume => placements == 1,
                ProjectVolumeType::SupportEnforcer | ProjectVolumeType::SupportBlocker => true,
            })
            || (volumes.len() > 1 && slots != 1)
        {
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
    let active_purge = purge_enabled && slots > 1 && marked_count == 1;
    let lone_prism = active_purge && placements == 1;
    let paired_purge = active_purge && !lone_prism;
    if paired_purge && (placements != 2 || objects.clone().count() != 2) {
        return Err(unsupported("active_purge"));
    }
    if slots > 1 {
        for object in objects
            .clone()
            .filter(|object| !paired_purge || !object.object.belt_purge_tower_object.0)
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
            if !admits_multiple_filaments(project, resolved, source) {
                return Err(unsupported("materials"));
            }
        }
    }

    let support_brim = brim::admits_support_brim(resolved, placements, objects.clone());
    for object in objects.clone() {
        let options = &object.object;
        let source = &project.objects()[object.source_object_index];
        let admits_placements = match (options.support_type, options.support_style) {
            (
                ProcessSupportType::TreeAuto,
                ProcessSupportStyle::Default | ProcessSupportStyle::TreeStrong,
            ) => resolved.usage.supported_used_filaments.len() == 1,
            (ProcessSupportType::NormalAuto, _)
            | (
                ProcessSupportType::TreeAuto,
                ProcessSupportStyle::TreeHybrid
                | ProcessSupportStyle::Organic
                | ProcessSupportStyle::TreeSlim,
            ) => slots == 1,
            _ => false,
        };
        if placements > 1 && options.enable_support.0 && !admits_placements {
            return Err(unsupported("multi_placement_support"));
        }
        if options.raft_layers.0 != 0
            || (options.enable_support.0
                && (source.volumes().len() != 1
                    || !automatic_support(settings, options)
                    || (!source.volumes()[0]
                        .mesh()
                        .supported_facets
                        .mapping
                        .is_empty()
                        && !admits_painted_grid_blockers(resolved, options, source, placements))
                    || (!support_brim && brim::enabled(settings, options))))
        {
            return Err(unsupported("support"));
        }
    }
    let print = &settings.process.print;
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
        if placements != 1
            || slots != 1
            || objects.clone().any(|object| object.object.enable_support.0)
        {
            return Err(unsupported("spiral_mode"));
        }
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
    if objects
        .flat_map(|object| &object.all_regions)
        .any(|region| region.zaa_enabled.0)
    {
        return Err(unsupported("contoured_toolpaths"));
    }
    let axis = printer.belt_slice_rotation;
    let angle = printer.belt_slice_rotation_angle.0;
    let unsupported_rotation = match axis {
        BeltRotationAxis::None | BeltRotationAxis::Z => false,
        BeltRotationAxis::X | BeltRotationAxis::Y => {
            angle.abs() > EPSILON && angle.to_radians().sin().abs() <= EPSILON
        }
    };
    if !angle.is_finite() || unsupported_rotation {
        return Err(unsupported("belt_slice_rotation"));
    }

    let [x, y, z] = remap_axes(printer).map(|(index, _)| index);
    if x == y || x == z || y == z {
        return Err(unsupported("gcode_remap"));
    }
    Ok(())
}

fn automatic_support(settings: &crate::ProjectSettings, object: &crate::ObjectOptions) -> bool {
    let supported_style = match (object.support_type, object.support_style) {
        (
            ProcessSupportType::NormalAuto,
            ProcessSupportStyle::Grid | ProcessSupportStyle::Default | ProcessSupportStyle::Snug,
        ) => true,
        // Support/TreeSupport.cpp:1901–1955 dispatches both tree generators on belts.
        (
            ProcessSupportType::TreeAuto,
            ProcessSupportStyle::Organic
            | ProcessSupportStyle::Default
            | ProcessSupportStyle::TreeStrong
            | ProcessSupportStyle::TreeHybrid,
        ) => object.support_on_build_plate_only.0,
        // Support/TreeSupport.cpp:2980–3029,2408–2524 retains model groups and
        // derives their contact bands when build-plate-only is disabled.
        (ProcessSupportType::TreeAuto, ProcessSupportStyle::TreeSlim) => true,
        _ => false,
    };
    let printer = &settings.printer.remaining;
    let (sin, cos) = back_transform::deg2rad(printer.belt_slice_rotation_angle.0).sin_cos();
    supported_style && cos.abs() > EPSILON && (sin / cos).abs() >= EPSILON
}

fn admits_painted_grid_blockers(
    resolved: &BoundedResolvedProjectConfig,
    options: &crate::ObjectOptions,
    source: &ProjectObject,
    placements: usize,
) -> bool {
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    if placements != 1
        || resolved.logical_filament_count != 1
        || resolved.usage.supported_used_filaments != [0]
        || printer.belt_slice_rotation != BeltRotationAxis::X
        || printer.belt_slice_rotation_angle.0 != 45.0
        || options.support_type != ProcessSupportType::NormalAuto
        || options.support_style != ProcessSupportStyle::Grid
        || options.enforce_support_layers.0 != 0
        || brim::enabled(settings, options)
    {
        return false;
    }
    let states = source.volumes()[0].mesh().supported_facets.used_states();
    states[2] && !states[1] && !states[3..].contains(&true)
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
        let lift = (margin - min_z).max(0.);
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
        // PrintObjectSlice.cpp:995–1038. The instance shift includes the center;
        // its contribution and the explicit centering correction sum to this.
        let placed = source.instances()[group.instance_indices[0]]
            .transform()
            .transform_point(Point3d::new(0., 0., 0.));
        let placement =
            forward.transform_point(Point3d::new(placed.x + center.x, placed.y + center.y, 0.));
        let correction = placement.z - lift;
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
