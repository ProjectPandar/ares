//! `TreeSupport3D.cpp::generate_support_areas` enabled single-object root.

use std::collections::VecDeque;

use super::super::{
    VerticalEnforcer,
    model_volumes::TreeModelVolumes,
    overhangs::{OverhangType, SmartOverhangs, finalize::FinalLayerInputs},
    remove_bridges::RegionBridges,
};
use super::{
    MeshGroupSettings, TreeSettings, drawing,
    initial_areas::{
        generation::{self, ObjectInputs},
        raft_contact,
    },
    interface_placer::{InterfacePlacer, RoofLayers},
    interfaces, make_circle,
    mesh_settings::MeshGroupInput,
    nodes, output, pathing,
};
use crate::{
    ObjectOptions, RegionOptions, SliceError,
    geometry::{
        ClipperError, Coord, CoordinateScale, ExPolygon, JoinType, Point, Polygon, offset_paths,
        union_polygons_paths,
    },
    print::nozzle_diameters::NozzleDiameters,
    project_slice::{
        belt::floor_context::BeltFloorContext,
        layers::PlannedLayer,
        parameters::SlicingParameters,
        perimeters::flow::SupportFlows,
        support_material::{
            adhesion::{AdhesionInput, generate_raft_base},
            exclusion_volumes::SupportExclusionContext,
            grid_generation::GeneratedSupportGeometry,
            install_layers::generate_support_layers,
            interface_counts::InterfaceCounts,
            layer_input::{LayerInput, to_polygons},
            toolpath_parameters::ToolpathParameters,
        },
    },
};

pub(in crate::project_slice::support_material) struct TreeInput<'a> {
    pub(in crate::project_slice::support_material) object: &'a ObjectOptions,
    pub(in crate::project_slice::support_material) flows: &'a SupportFlows,
    pub(in crate::project_slice::support_material) regions: &'a [RegionOptions],
    pub(in crate::project_slice::support_material) nozzles: NozzleDiameters<'a>,
    pub(in crate::project_slice::support_material) resolution: f64,
    pub(in crate::project_slice::support_material) slicing: &'a SlicingParameters,
    pub(in crate::project_slice::support_material) parameters: &'a ToolpathParameters,
    pub(in crate::project_slice::support_material) counts: &'a InterfaceCounts,
    pub(in crate::project_slice::support_material) slices: &'a [Vec<ExPolygon>],
    pub(in crate::project_slice::support_material) layers: &'a [LayerInput<'a>],
    pub(in crate::project_slice::support_material) planned: &'a [PlannedLayer],
    pub(in crate::project_slice::support_material) floor: Option<BeltFloorContext>,
    pub(in crate::project_slice::support_material) tilt_slope: [f64; 2],
    pub(in crate::project_slice::support_material) bridges: &'a [Vec<RegionBridges<'a>>],
    pub(in crate::project_slice::support_material) enforcers: &'a [Vec<Polygon>],
    pub(in crate::project_slice::support_material) vertical_enforcers: &'a [VerticalEnforcer],
    pub(in crate::project_slice::support_material) blockers: &'a [Vec<Polygon>],
    pub(in crate::project_slice::support_material) volume_blockers: &'a [Vec<Polygon>],
    pub(in crate::project_slice::support_material) extrusion_width: f64,
    pub(in crate::project_slice::support_material) bed: Polygon,
    pub(in crate::project_slice::support_material) has_brim: bool,
    pub(in crate::project_slice::support_material) exclusion: Option<SupportExclusionContext>,
    pub(in crate::project_slice::support_material) scale: CoordinateScale,
}

pub(in crate::project_slice::support_material) fn generate(
    input: &TreeInput<'_>,
    context: &mut crate::SlicerContext,
) -> Result<GeneratedSupportGeometry, SliceError> {
    let mesh = MeshGroupSettings::new(MeshGroupInput {
        object: input.object,
        nominal_flows: input.flows,
        regions: input.regions,
        nozzle_diameters: input.nozzles,
        resolution: input.resolution,
        slicing: input.slicing,
        scale: input.scale,
    })?;
    let config = TreeSettings::new(
        mesh,
        input.slicing,
        input.slicing.zero_gap_interface_top,
        input.scale,
    );
    let exclusion_areas = exclusion_areas(input, &config)?;
    let tree_support_diagnostic = context.tree_support_diagnostic();
    let mut volumes = TreeModelVolumes::new(
        &config,
        input.slices,
        // TreeModelVolumes.cpp:111: m_anti_overhang uses slice_support_blockers() only.
        input.volume_blockers.to_vec(),
        input.bed.clone(),
        input.scale,
    )
    .and_then(|volumes| volumes.with_additional_excluded_areas(exclusion_areas))
    .map_err(error)?
    .with_tree_support_diagnostic(tree_support_diagnostic);
    if let Some(floor) = input.floor {
        volumes.belt_floor = input
            .planned
            .iter()
            .map(|layer| floor.half_plane(layer.print_z, input.scale, true))
            .collect();
    }
    let overhangs = detect(input, config.raft_layers.len(), context.cancel_ref())?;
    let maximum = overhangs
        .iter()
        .enumerate()
        .skip(config.raft_layers.len().max(1))
        .filter(|(_, polygons)| !polygons.is_empty())
        .map(|(index, _)| index)
        .next_back()
        .unwrap_or(0);
    let support_count = (maximum as i32 - config.z_distance_top_layers as i32).max(0) as usize;
    if support_count > 0 {
        volumes.precalculate(support_count, context.cancel_ref())?;
    }
    let layer_count = support_count.max(config.raft_layers.len());
    let mut roofs = RoofLayers::new(layer_count);
    if layer_count == 0 {
        return Ok(output::geometry(&mut roofs));
    }
    let mut interface = InterfacePlacer {
        slicing: input.slicing,
        parameters: input.parameters,
        config: &config,
        counts: input.counts,
        roofs: &mut roofs,
    };
    let objects = ObjectInputs {
        slices: input.slices,
        overhangs: &overhangs,
        options: input.object,
        scale: input.scale,
    };
    if support_count > 0 {
        let mut graph = (0..layer_count)
            .map(|_| VecDeque::new())
            .collect::<Vec<_>>();
        generation::generate(
            objects,
            &mut volumes,
            &mut interface,
            &mut graph,
            context.cancel_ref(),
        )?;
        // `TreeSupport3D.cpp:3622`.
        context.set_status(60, format_args!("Generating support"), 0);
        context.check_canceled()?;
        pathing::create_layer_pathing(
            &mut volumes,
            &config,
            &mut graph,
            input.scale,
            context.cancel_ref(),
        )?;
        context.check_canceled()?;
        nodes::create_nodes_from_area(&mut volumes, &config, &mut graph).map_err(error)?;
        context.check_canceled()?;
        let slices = drawing::draw_branch_slices(
            &mut volumes,
            &mut graph,
            &mut interface,
            input.scale,
            context.cancel_ref(),
        )?;
        drawing::allocate_layers(
            slices,
            graph.len(),
            interface.roofs,
            &drawing::OrganicLayerContext {
                config: &config,
                slicing: input.slicing,
                scale: input.scale,
            },
            context.cancel_ref(),
        )?;
        interfaces::generate(interface.roofs, input.counts, input.parameters, input.scale)
            .map_err(error)?;
    } else {
        raft_contact::generate(&objects, &mut interface).map_err(error)?;
    }
    // `TreeSupport3D.cpp:3700`.
    context.set_status(69, format_args!("Generating support"), 0);
    context.check_canceled()?;
    let mut geometry = output::geometry(&mut roofs);
    geometry.rafts = generate_raft_base(
        &AdhesionInput {
            object: input.object,
            parameters: input.slicing,
            first_object_slices: &input.slices[0],
            has_brim: input.has_brim,
            belt_floor: input.floor.is_some(),
            gap_xy_first_layer: input.object.support_object_first_layer_gap.0,
            first_layer_flow_width_scaled: input
                .scale
                .scaled_delta(f64::from(input.parameters.first_layer_flow.width))
                as i64,
            scale: input.scale,
        },
        &mut geometry.tops,
        &mut geometry.interfaces,
        &mut geometry.base_interfaces,
        &mut geometry.bases,
    )
    .map_err(error)?;
    if let Some(exclusion) = &input.exclusion {
        exclusion.trim_geometry(input.object, &mut geometry)?;
    }
    geometry.support_layers = generate_support_layers(&mut geometry);
    output::clip_to_build_surface(&mut geometry, &input.bed, input.floor, input.scale)
        .map_err(error)?;
    Ok(geometry)
}

/// `TreeSupport3D.cpp:3488-3516`: per-layer exclusion areas for tree planning.
fn exclusion_areas(
    input: &TreeInput<'_>,
    config: &TreeSettings,
) -> Result<Vec<Vec<Polygon>>, SliceError> {
    let Some(exclusion) = &input.exclusion else {
        return Ok(Vec::new());
    };
    let mut ranges = Vec::with_capacity(config.raft_layers.len() + input.planned.len());
    let mut previous_z = 0.0;
    for &print_z in &config.raft_layers {
        ranges.push((previous_z, print_z));
        previous_z = print_z;
    }
    for layer in input.planned {
        ranges.push((layer.print_z - layer.height, layer.print_z));
    }
    let mut areas = exclusion.excluded_for_ranges(input.object, &ranges, false)?;
    let uses_interface =
        !config.raft_layers.is_empty() || input.counts.top > 0 || input.counts.bottom > 0;
    if uses_interface {
        let interface = exclusion.excluded_for_ranges(input.object, &ranges, true)?;
        for (base, iface) in areas.iter_mut().zip(interface) {
            base.extend(iface);
            if !base.is_empty() {
                *base = union_polygons_paths(base).map_err(error)?;
            }
        }
    }
    Ok(areas)
}

fn detect(
    input: &TreeInput<'_>,
    raft_count: usize,
    cancel: &crate::CancelToken,
) -> Result<Vec<Vec<Polygon>>, SliceError> {
    let mut overhangs = vec![Vec::new(); raft_count + input.slices.len()];
    if !input.object.enable_support.0 {
        return Ok(overhangs);
    }
    let mut smart = SmartOverhangs::new(
        input.object,
        input.layers,
        (input.extrusion_width, input.scale),
        cancel,
        error,
    )?;
    smart.detect_first_pass(
        |layer| {
            input
                .floor
                .map(|floor| (floor, input.planned[layer].print_z))
        },
        input.tilt_slope,
        cancel,
        error,
    )?;
    smart.propagate_sharp_tails().map_err(error)?;
    smart.collect_cluster_overhangs().map_err(error)?;
    for layer in 0..input.layers.len() {
        cancel.check()?;
        smart
            .finalize_layer(
                layer,
                FinalLayerInputs {
                    lower_slices: layer
                        .checked_sub(1)
                        .map(|index| input.slices[index].as_slice()),
                    regions: &input.bridges[layer],
                    blockers: input.blockers.get(layer).map(Vec::as_slice),
                    enforcers: input.enforcers.get(layer).map(Vec::as_slice),
                },
            )
            .map_err(error)?;
        for (polygon, kind) in smart.layers[layer]
            .overhangs
            .iter()
            .zip(&smart.layers[layer].overhang_types)
        {
            let mut polygons = to_polygons(std::slice::from_ref(polygon));
            if *kind == OverhangType::SharpTail {
                polygons = offset_paths(
                    &polygons,
                    input.scale.scaled_delta(0.2) as f32,
                    JoinType::Miter,
                    3.0,
                )
                .map_err(error)?;
            }
            overhangs[layer + raft_count].extend(polygons);
        }
    }
    // TreeSupport3D.cpp:3542–3556: the centroid supplies the center; the normal is unused.
    if !input.vertical_enforcers.is_empty() {
        let base_circle = make_circle(input.scale.scaled_delta(0.5));
        for point in input.vertical_enforcers {
            let [x, y, z] = point.position;
            let layer_nr = input
                .planned
                .partition_point(|layer| (layer.slice_z as f32) < z);
            if layer_nr > 0 && layer_nr < input.planned.len() {
                let (x, y) = (x as Coord, y as Coord);
                overhangs[layer_nr + raft_count].push(Polygon::new(
                    base_circle
                        .points()
                        .iter()
                        .map(|p| Point::new(p.x() + x, p.y() + y))
                        .collect(),
                ));
            }
        }
    }
    Ok(overhangs)
}

fn error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("organic support geometry: {error:?}"))
}
