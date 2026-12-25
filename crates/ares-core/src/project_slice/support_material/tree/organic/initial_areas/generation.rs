//! Active `TreeSupport3D.cpp:1246-1456::generate_initial_areas`.

use std::collections::VecDeque;

use super::{InitialAreas, prepare_layer, raft_contact};
use crate::{
    CancelToken, ObjectOptions, SliceError,
    geometry::{ClipperError, Coord, CoordinateScale, ExPolygon, FillRule, Polygon, union_ex},
    project_slice::support_material::tree::{
        model_volumes::{LoopItem, TreeModelVolumes, Volumes, run_items},
        organic::{
            interface_placer::InterfacePlacer,
            rich_interface_placer::{
                LayerPlacer, PlacementAction, PlacementContext, RichInterfacePlacer,
            },
            roof_sampler::{self, OverhangSample},
            support_element::SupportElement,
        },
    },
};

pub(in super::super) struct ObjectInputs<'a> {
    pub(in super::super) slices: &'a [Vec<ExPolygon>],
    pub(in super::super) overhangs: &'a [Vec<Polygon>],
    pub(in super::super) options: &'a ObjectOptions,
    pub(in super::super) scale: CoordinateScale,
}

/// One overhang layer of the `tbb::parallel_for` in `generate_initial_areas`.
/// Buffers all roof and tip side effects locally and publishes `actions` only after `Ok`,
/// leaving inputs untouched on a cache miss.
struct InitialLayer<'a> {
    layer_index: usize,
    raw: &'a [Polygon],
    connect_length: Coord,
    context: &'a PlacementContext<'a>,
    scale: CoordinateScale,
    actions: Vec<PlacementAction>,
}

impl LoopItem for InitialLayer<'_> {
    fn run<V: Volumes>(&mut self, volumes: &mut V) -> Result<(), V::Error> {
        let initial = prepare_layer(
            self.raw,
            self.layer_index,
            volumes,
            self.context.config,
            self.scale,
        )?;
        let mut actions = Vec::new();
        let mut placer = LayerPlacer::new(self.context, volumes, &mut actions);
        sample_areas(
            initial,
            (self.layer_index, self.connect_length),
            &mut placer,
            self.scale,
        )?;
        self.actions = actions;
        Ok(())
    }
}

pub(in super::super) fn generate(
    input: ObjectInputs<'_>,
    volumes: &mut TreeModelVolumes<'_>,
    interface: &mut InterfacePlacer<'_>,
    move_bounds: &mut [VecDeque<SupportElement>],
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let config = interface.config;
    let mesh = &config.mesh;
    let delta = config.z_distance_top_layers + 1;
    let connect_length = (mesh.support_line_width as f64 * 100.0 / mesh.top_rate
        + (2.0 * config.min_radius as f64 - 1.0 * mesh.support_line_width as f64).max(0.0))
        as Coord;
    let roof_layers = mesh.roof_layers as usize;
    let radius = config.min_radius as f64;
    let force_tip_to_roof = roof_layers > 0
        && (interface.slicing.zero_gap_interface_top
            || radius * radius * std::f64::consts::PI > mesh.minimum_roof_area);
    let first_support_layer = (config.raft_layers.len() as i32 - delta as i32).max(1) as usize;
    let num_support_layers = (input.slices.len() as i32 + config.raft_layers.len() as i32
        - delta as i32)
        .max(0) as usize;
    let raft_contact = raft_contact::generate(&input, interface).map_err(geometry_error)?;
    let context = PlacementContext::new(interface, force_tip_to_roof, input.scale);
    let mut items = (first_support_layer..num_support_layers)
        .filter_map(|layer_index| {
            let raw = &input.overhangs[layer_index + delta];
            (!raw.is_empty()).then_some(InitialLayer {
                layer_index,
                raw,
                connect_length,
                context: &context,
                scale: input.scale,
                actions: Vec::new(),
            })
        })
        .collect::<Vec<_>>();
    run_items(volumes, &mut items, cancel, geometry_error)?;
    {
        let mut placer = RichInterfacePlacer::new(interface, &context, move_bounds);
        for item in items {
            placer.apply(item.actions);
        }
    }
    raft_contact::finalize(&input, raft_contact, interface, move_bounds).map_err(geometry_error)
}

fn sample_areas<V: Volumes>(
    initial: InitialAreas,
    (layer_index, connect_length): (usize, Coord),
    placer: &mut LayerPlacer<'_, V>,
    scale: CoordinateScale,
) -> Result<(), V::Error> {
    let roof_layers = placer.context.config.mesh.roof_layers as usize;
    for (large_horizontal_roof, areas) in [(true, initial.roofs), (false, initial.regular)] {
        for component in union_ex(&areas, FillRule::NonZero)? {
            let (contour, holes) = component.into_parts();
            let mut polygons = Vec::with_capacity(holes.len() + 1);
            polygons.push(contour);
            polygons.extend(holes);
            roof_sampler::sample(
                OverhangSample {
                    polygons,
                    large_horizontal_roof,
                    layer_index,
                    roof_layers,
                    connect_length,
                },
                placer,
                scale,
            )?;
        }
    }
    Ok(())
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("organic support geometry: {error:?}"))
}
