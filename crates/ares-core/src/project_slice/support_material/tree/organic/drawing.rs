//! `TreeSupport3D.cpp::organic_draw_branches` mesh/contact aggregation prefix.

mod aggregation;
mod clipping;
mod contacts;
mod finalize;
mod mesh_slices;
mod traversal;

use std::collections::VecDeque;

use super::super::model_volumes::{
    Fallible, SliceLoopItem, TreeModelVolumes, Volumes, run_slice_items,
};
use super::{
    TreeSettings,
    branch_mesh::{BranchExtrusion, IndexedTriangleSet},
    interface_placer::InterfacePlacer,
    smoothing::organic_smooth_branches_avoid_collisions,
    support_element::SupportElement,
};
use crate::{
    SliceError,
    geometry::{ClipperError, CoordinateScale, Polygon},
};

pub(super) use aggregation::Slice;
pub(super) use finalize::allocate_layers;
use traversal::{Branch, Node};

/// Layer-Z inputs to `TreeSupport3D.cpp::organic_draw_branches`.
pub(super) struct OrganicLayerContext<'a> {
    pub(super) config: &'a TreeSettings,
    pub(super) slicing: &'a crate::project_slice::parameters::SlicingParameters,
    pub(super) scale: CoordinateScale,
}

struct Drawing<'a, V> {
    graph: &'a [VecDeque<SupportElement>],
    volumes: &'a mut V,
    extrusion: BranchExtrusion<'a>,
}

struct BranchSlices {
    begin: usize,
    polygons: Vec<Vec<Polygon>>,
    contacts: Vec<Vec<Polygon>>,
}

struct RecoveredRoof {
    polygons: Vec<Polygon>,
    layer: usize,
    depth: usize,
}

/// One tree of the `tbb::parallel_for` in `organic_draw_branches`.
/// Writes `output` only after every branch succeeds, leaving `branches` untouched on a cache miss.
struct TreeDraw<'a> {
    branches: Vec<Branch>,
    graph: &'a [VecDeque<SupportElement>],
    extrusion: BranchExtrusion<'a>,
    top_interface_count: usize,
    cancel: &'a crate::CancelToken,
    output: Option<(aggregation::TreeSlices, Vec<RecoveredRoof>)>,
}

impl SliceLoopItem for TreeDraw<'_> {
    fn run<V: Volumes>(&mut self, volumes: &mut V) -> Result<(), Fallible<V::Error>> {
        let mut drawing = Drawing {
            graph: self.graph,
            volumes,
            extrusion: self.extrusion,
        };
        let mut mesh = IndexedTriangleSet::default();
        let mut slice_z = Vec::new();
        let mut tree = aggregation::TreeSlices::default();
        let mut roofs = Vec::new();
        for branch in &self.branches {
            self.cancel.check()?;
            let Some(mut slices) =
                drawing.slice_branch(branch, &mut mesh, &mut slice_z, self.cancel)?
            else {
                continue;
            };
            drawing.recover_roofs(self.top_interface_count, &mut roofs, branch, &mut slices);
            while slices.polygons.last().is_some_and(Vec::is_empty) {
                slices.polygons.pop();
            }
            tree.insert(slices);
        }
        self.output = Some((tree, roofs));
        Ok(())
    }
}

pub(super) fn draw_branch_slices(
    volumes: &mut TreeModelVolumes<'_>,
    graph: &mut [VecDeque<SupportElement>],
    interface: &mut InterfacePlacer<'_>,
    scale: CoordinateScale,
    cancel: &crate::CancelToken,
) -> Result<Vec<Slice>, SliceError> {
    cancel.check()?;
    let config = interface.config;
    organic_smooth_branches_avoid_collisions(volumes, config, interface.slicing, graph, scale);
    volumes.clear_all_but_object_collision();
    let trees = traversal::collect(graph);
    let extrusion = BranchExtrusion {
        config,
        slicing: interface.slicing,
        scale,
    };
    let top_interface_count = interface.counts.top;
    let mut items = trees
        .into_iter()
        .map(|branches| TreeDraw {
            branches,
            graph,
            extrusion,
            top_interface_count,
            cancel,
            output: None,
        })
        .collect::<Vec<_>>();
    run_slice_items(volumes, &mut items, cancel, geometry_error)?;
    let mut sliced_trees = Vec::with_capacity(items.len());
    for item in items {
        let (tree, roofs) = item
            .output
            .expect("completed tree draw produced slices and roofs");
        for roof in roofs {
            interface.add_roof(roof.polygons, roof.layer, roof.depth);
        }
        sliced_trees.push(tree);
    }
    if sliced_trees.len() > 1 {
        crate::parallel::par_for_each_mut_try(&mut sliced_trees, cancel, |_, tree| {
            tree.union_branches_serial(cancel)
        })?;
    } else if let [tree] = sliced_trees.as_mut_slice() {
        tree.union_branches(cancel)?;
    }
    Ok(aggregation::combine_trees(sliced_trees))
}

impl<V> Drawing<'_, V> {
    fn config(&self) -> &TreeSettings {
        self.extrusion.config
    }

    fn element(&self, node: Node) -> &SupportElement {
        &self.graph[node.layer][node.index]
    }

    fn recover_roofs(
        &self,
        top_interface_count: usize,
        roofs: &mut Vec<RecoveredRoof>,
        branch: &Branch,
        slices: &mut BranchSlices,
    ) {
        if top_interface_count == 0 {
            return;
        }
        for &node in branch.path.iter().rev() {
            let state = &self.element(node).state;
            if state.missing_roof_layers == 0 {
                break;
            }
            let layer = state.layer_index;
            if layer < slices.begin || layer - slices.begin >= slices.polygons.len() {
                continue;
            }
            let polygons = &mut slices.polygons[layer - slices.begin];
            if polygons.is_empty() || state.roof_recovery_depth as usize > top_interface_count {
                continue;
            }
            roofs.push(RecoveredRoof {
                polygons: std::mem::take(polygons),
                layer,
                depth: state.roof_recovery_depth as usize,
            });
        }
    }
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("tree support geometry failed: {error:?}"))
}
