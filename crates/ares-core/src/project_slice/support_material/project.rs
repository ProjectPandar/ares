//! PrintObjectSupportMaterial inputs after make_fills, before support toolpaths.

mod annotations;
mod bed;
mod frame;
mod grid;
pub(super) mod region;
mod tree_input;

use super::{
    contact_placement::ContactPlacement,
    exclusion_volumes::SupportExclusionContext,
    grid_generation::{GridSupportInput, generate_grid_support_geometry},
    install_layers::InstalledSupportLayer,
    interface_counts::InterfaceCounts,
    layer_input::LayerInput,
    toolpath_parameters::ToolpathParameters,
    toolpaths::{ToolpathInput, generate_grid_support_toolpaths},
};
use crate::{
    FloatOrPercent, ProcessSupportStyle, ProcessSupportType, ProjectVolumeType, SliceError,
    geometry::support_grid::SupportGridParams,
    project::effective_config::usage::has_brim,
    project_slice::{
        extruders::collect_project_object_extruders,
        fill_entities::PreparedPostFillEntities,
        perimeters::{flow::resolve_support_flows, types::RegionLayerIndex},
    },
};
use region::{Region, RegionSource};

pub(in crate::project_slice) fn generate(
    prepared: &PreparedPostFillEntities,
    context: &mut crate::SlicerContext,
) -> Result<Vec<Vec<InstalledSupportLayer>>, SliceError> {
    let horizontal = &prepared.predecessor.predecessor.predecessor.predecessor;
    let traversal = &horizontal.predecessor;
    let original_extruders = collect_project_object_extruders(
        traversal.project.objects(),
        &traversal.resolved.objects,
        traversal.resolved.logical_filament_count,
    );
    let settings = &traversal.resolved.views.full;
    let nozzles = traversal
        .resolved
        .nozzle_diameters(&traversal.resolved.applied_filament_map);
    let scale = traversal.scale;
    let max_object_layers = traversal
        .objects
        .iter()
        .map(|o| {
            let input = &o.predecessor.predecessor.predecessor.predecessor.object;
            input.as_parts().0.as_parts().0.plan.layers.len()
        })
        .fold(0, usize::max);
    let mut output = Vec::with_capacity(traversal.objects.len());
    for (index, source) in traversal.objects.iter().enumerate() {
        context.check_canceled()?;
        let input = &source
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (compensated, _) = input.as_parts();
        let (post_regions, slices) = compensated.as_parts();
        let plan = &post_regions.plan;
        let resolved_index = traversal
            .resolved
            .objects
            .iter()
            .position(|resolved| resolved.source_object_index == plan.source_object_index)
            .expect("planned support object retains its resolved configuration");
        let object = &traversal.resolved.objects[resolved_index].object;
        let tree = matches!(
            object.support_type,
            ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual
        );
        let organic = super::style::is_organic(object.support_type, object.support_style);
        let belt_shift = super::style::belt_shift(object.support_type, object.support_style);
        // PrintObject.cpp:998–1002 dispatches raft-only objects to their support generator.
        let raft_only = object.raft_layers.0 > 0 && !plan.layers.is_empty();
        if !object.enable_support.0 && object.enforce_support_layers.0 == 0 && !raft_only {
            output.push(Vec::new());
            continue;
        }
        if plan.layers.len() > 1 || object.raft_layers.0 > 0 {
            context.set_status(50, format_args!("Generating support"), 0);
            context.check_canceled()?;
        }
        let source_object = &traversal.project.objects()[plan.source_object_index];
        let resolved_object = &traversal.resolved.objects[resolved_index];
        let mut enforcers = annotations::slice_volumes(
            source_object,
            resolved_object,
            plan,
            ProjectVolumeType::SupportEnforcer,
            (scale, context.cancel_ref()),
        )?;
        let volume_blockers = annotations::slice_volumes(
            source_object,
            resolved_object,
            plan,
            ProjectVolumeType::SupportBlocker,
            (scale, context.cancel_ref()),
        )?;
        let mut blockers = volume_blockers.clone();
        let facets = super::facet_projection::Input {
            source: source_object,
            resolved: resolved_object,
            plan,
            scale,
        };
        let vertical_enforcers = super::facet_projection::append(&facets, 1, &mut enforcers)?;
        super::facet_projection::append(&facets, 2, &mut blockers)?;
        let bridge_flow_ratio = post_regions
            .regions
            .iter()
            .map(|region| region.options.bridge_flow.0)
            .sum::<f64>()
            / post_regions.regions.len() as f64;
        let data = plan
            .layers
            .iter()
            .enumerate()
            .map(|(layer_index, layer)| {
                post_regions
                    .regions
                    .iter()
                    .enumerate()
                    .map(|(region_index, region)| {
                        let slot = input.region_layer_record_index(RegionLayerIndex {
                            region_index,
                            layer_index,
                        });
                        Region::new(
                            RegionSource {
                                region_index,
                                options: &region.options,
                                object,
                                layer,
                                raw_slices: input.raw_slices(region_index, layer_index),
                                typed: horizontal.objects[index].records[slot].as_ref(),
                                fills: &prepared.objects[index][layer_index],
                            },
                            settings,
                            nozzles,
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let region_views = data
            .iter()
            .map(|regions| {
                regions
                    .iter()
                    .map(|region| region.view(scale))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let layers = region_views
            .iter()
            .enumerate()
            .map(|(layer_index, regions)| LayerInput {
                slices: &slices[layer_index],
                regions,
                height: plan.layers[layer_index].height,
            })
            .collect::<Vec<_>>();
        let top_surfaces = data
            .iter()
            .map(|regions| {
                regions
                    .iter()
                    .flat_map(|region| &region.tops)
                    .flat_map(|polygon| std::iter::once(polygon.contour()).chain(polygon.holes()))
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let bridging_heights = data
            .iter()
            .map(|regions| {
                regions.iter().any(Region::has_bridging).then(|| {
                    regions
                        .iter()
                        .map(|region| region.bridging_height)
                        .sum::<f64>()
                        / regions.len() as f64
                })
            })
            .collect::<Vec<_>>();
        let trim_regions = data
            .iter()
            .map(|regions| regions.iter().map(Region::trim).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let slicing = &plan.slicing_parameters;
        let flows = resolve_support_flows(
            settings,
            nozzles,
            object,
            slicing.first_print_layer_height,
            slicing.layer_height,
        )?;
        let mut parameters =
            ToolpathParameters::new(object, slicing, &flows, &original_extruders[resolved_index])?;
        if organic {
            parameters.with_sheath = true;
        }
        let counts =
            InterfaceCounts::new(object, slicing, &settings.filament.gcode.filament_soluble);
        let has_brim = has_brim(object, source_object.has_brim_points());
        let frame = frame::SupportFrame::new(plan, &settings.printer.remaining);
        let exclusion = SupportExclusionContext::new(traversal, index, frame.offset())?;
        if tree {
            let bottom_bridges = data
                .iter()
                .map(|regions| {
                    regions
                        .iter()
                        .map(Region::tree_bottom_bridges)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let bridges = region_views
                .iter()
                .enumerate()
                .map(|(layer, regions)| {
                    regions
                        .iter()
                        .enumerate()
                        .map(
                            |(region, view)| super::tree::remove_bridges::RegionBridges {
                                perimeters: view.bridges.perimeters,
                                bridge_width_scaled: view.bridges.bridge_width_scaled as i64,
                                bridge_spacing_scaled: view.bridges.bridge_spacing_scaled as i64,
                                bottom_surfaces: &bottom_bridges[layer][region],
                                unsupported_edges: view.bridges.unsupported_edges,
                            },
                        )
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let regions = post_regions
                .regions
                .iter()
                .map(|region| region.options.clone())
                .collect::<Vec<_>>();
            let first_nozzle = settings.project.print.nozzle_diameter.0[0].0;
            let extrusion_width = match object.line_width {
                FloatOrPercent::Float(width) => width,
                FloatOrPercent::Percent(percent) => first_nozzle * percent.0 / 100.0,
            };
            let tree_input = super::tree::TreeInput {
                object,
                flows: &flows,
                regions: &regions,
                nozzles,
                resolution: settings.process.print.resolution.0,
                slicing,
                parameters: &parameters,
                counts: &counts,
                slices,
                layers: &layers,
                tilt_slope: frame.tilt_slope,
                // PrintObject.cpp:5130–5144: only raw Default/Organic are shifted.
                planned: if organic { &frame.layers } else { &plan.layers },
                floor: if organic {
                    frame.floor
                } else {
                    frame.global_floor
                },
                bridges: &bridges,
                enforcers: &enforcers,
                vertical_enforcers: &vertical_enforcers,
                blockers: &blockers,
                volume_blockers: &volume_blockers,
                extrusion_width,
                bed: bed::polygon(
                    (settings, traversal.project.plate_origin()),
                    source_object,
                    &resolved_object.print_objects[plan.transform_index],
                    scale,
                )?,
                has_brim,
                exclusion,
                scale,
            };
            if !organic {
                output.push(tree_input::generate(
                    &tree_input,
                    &tree_input::ProjectInputs {
                        source: source_object,
                        sources: traversal.project.objects(),
                        resolved: resolved_object,
                        printing_objects: &traversal.resolved.objects,
                        plan,
                        data: &data,
                        tops: &top_surfaces,
                        trim_regions: &trim_regions,
                        settings,
                        max_object_layers,
                        vertical_enforcers: &vertical_enforcers,
                    },
                    context,
                )?);
                continue;
            }
            let mut geometry = super::tree::generate(&tree_input, context)?;
            let mut installed = generate_grid_support_toolpaths(
                &mut geometry,
                &ToolpathInput {
                    object,
                    slicing,
                    parameters: &parameters,
                    counts: &counts,
                    scale,
                    belt_floor: frame.floor.is_some(),
                },
                context.cancel_ref(),
            )?;
            frame.restore_if(&mut installed, belt_shift);
            output.push(installed);
            continue;
        }
        let (height_min, extrusion_width, bottom_interface_height) = grid::dimensions(
            (settings, nozzles),
            object,
            plan,
            (parameters.interface_flow, bridge_flow_ratio),
            scale,
        );
        let mut geometry = generate_grid_support_geometry(
            &GridSupportInput {
                toolpath_parameters: &parameters,
                placement: ContactPlacement {
                    parameters: slicing,
                    object,
                    independent_support_layer_height: settings
                        .process
                        .print
                        .independent_support_layer_height
                        .0,
                    support_layer_height_min: height_min,
                    layers: &frame.layers,
                },
                floor: frame.floor,
                tilt_slope: frame.tilt_slope,
                layers: &layers,
                enforcers: &enforcers,
                blockers: &blockers,
                top_surfaces: &top_surfaces,
                bridging_heights: &bridging_heights,
                trim_regions: &trim_regions,
                interface_counts: &counts,
                extrusion_width_scaled: extrusion_width / scale.factor(),
                bottom_interface_height,
                support_width_scaled: (f64::from(parameters.base_flow.width) / scale.factor())
                    as i64 as f32,
                gap_xy: object.support_object_xy_distance.0,
                gap_xy_first_layer: object.support_object_first_layer_gap.0,
                first_layer_flow_width_scaled: (f64::from(parameters.first_layer_flow.width)
                    / scale.factor()) as i64,
                has_brim,
                grid: SupportGridParams {
                    snug: super::style::resolve(object.support_type, object.support_style)
                        == ProcessSupportStyle::Snug,
                    angle: object.support_angle.0 * std::f64::consts::PI / 180.0,
                    ..SupportGridParams::new(
                        object.support_base_pattern_spacing.0
                            + f64::from(parameters.base_flow.spacing),
                        f64::from(parameters.base_flow.spacing),
                        1.0 / scale.factor(),
                    )
                },
                exclusion,
                scale,
            },
            context.cancel_ref(),
        )?;
        let mut installed = generate_grid_support_toolpaths(
            &mut geometry,
            &ToolpathInput {
                object,
                slicing,
                parameters: &parameters,
                counts: &counts,
                scale,
                belt_floor: frame.floor.is_some(),
            },
            context.cancel_ref(),
        )?;
        frame.restore(&mut installed);
        output.push(installed);
    }
    Ok(output)
}
