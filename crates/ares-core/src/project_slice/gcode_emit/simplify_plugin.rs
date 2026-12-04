use super::layers::RaftSchedule;
use crate::{
    ExtrusionRole, SliceError, SlicerContext,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
    project_slice::{
        fill_entities::FillExtrusionEntity,
        island_print_order::{
            IslandPrintEntity, OrderedExtrusionLayer, PreparedPostIslandPrintOrder,
        },
        layers::PlannedLayer,
        perimeters::classic::{
            entity_collections::ExtrusionEntity,
            gap_extrusion::GapFillEntity,
            materialize::{ExtrusionPath, ExtrusionRole as WallRole, Polyline3},
            traversal::PreparedPostClassicTraversal,
        },
        support_material::{InstalledSupportLayer, SupportExtrusionPath},
    },
};

/// One print object's extrusion paths after the wall, fill and support simplifiers.
pub struct SimplifiedExtrusions<'a> {
    /// Print object index shared by its placed instances.
    pub object: usize,
    /// Millimeters per integer coordinate unit in this object's frame.
    pub coordinate_scale: f64,
    nominal: &'a [PlannedLayer],
    ordered: &'a [OrderedExtrusionLayer],
    support: &'a [InstalledSupportLayer],
    raft: Option<&'a RaftSchedule>,
}

pub struct SimplifiedLayer<'a> {
    /// Nominal layer ID, or the plan index for separately materialized raft layers.
    pub id: usize,
    pub print_z: f64,
    paths: LayerPaths<'a>,
}

enum LayerPaths<'a> {
    Ordered(&'a OrderedExtrusionLayer),
    Support(&'a InstalledSupportLayer),
}

pub struct SimplifiedPath<'a> {
    pub role: ExtrusionRole,
    pub width: f32,
    pub height: f32,
    pub mm3_per_mm: f64,
    polyline: &'a Polyline3,
}

/// One stored fitting range. An absent arc describes a linear range.
pub struct SimplifiedFit {
    /// First and last point indices, inclusive.
    pub start: usize,
    pub end: usize,
    pub arc: Option<SimplifiedArc>,
}

pub struct SimplifiedArc {
    /// Center in object-local millimeters.
    pub center: (f64, f64),
    pub radius: f64,
    pub length: f64,
    pub clockwise: bool,
}

impl SimplifiedExtrusions<'_> {
    /// Object wall and fill layers in stored order, including empty layers.
    pub fn object_layers(&self) -> impl ExactSizeIterator<Item = SimplifiedLayer<'_>> + '_ {
        self.nominal
            .iter()
            .zip(self.ordered)
            .map(|(layer, paths)| SimplifiedLayer {
                id: layer.id,
                print_z: layer.print_z,
                paths: LayerPaths::Ordered(paths),
            })
    }

    /// Installed object support, including any raft installed with support.
    pub fn support_layers(&self) -> impl Iterator<Item = SimplifiedLayer<'_>> + '_ {
        self.support
            .iter()
            .filter(|layer| layer.id != usize::MAX)
            .map(|layer| SimplifiedLayer {
                id: layer.id,
                print_z: layer.print_z,
                paths: LayerPaths::Support(layer),
            })
    }

    /// Separately materialized raft layers, when not already installed with support.
    pub fn raft_layers(&self) -> impl Iterator<Item = SimplifiedLayer<'_>> + '_ {
        self.raft.into_iter().flat_map(|raft| {
            raft.plans[self.object]
                .iter()
                .zip(&raft.layers[self.object])
                .enumerate()
                .map(|(id, (plan, paths))| SimplifiedLayer {
                    id,
                    print_z: plan.z.print_z,
                    paths: LayerPaths::Ordered(paths),
                })
        })
    }
}

impl SimplifiedLayer<'_> {
    /// Visits path leaves in stored collection order, not eventual emission order.
    pub fn for_each_path(&self, mut visit: impl FnMut(SimplifiedPath<'_>)) {
        match self.paths {
            LayerPaths::Ordered(layer) => visit_ordered_layer(layer, &mut visit),
            LayerPaths::Support(layer) => {
                let mut visit_path = |path: &SupportExtrusionPath| {
                    visit(SimplifiedPath {
                        role: path.role,
                        width: path.width,
                        height: path.height,
                        mm3_per_mm: path.mm3_per_mm,
                        polyline: &path.polyline,
                    });
                };
                for entity in &layer.support_fills {
                    entity.for_each_path(&mut visit_path);
                }
            }
        }
    }
}

impl SimplifiedPath<'_> {
    /// Object-local integer XY and signed Z offset from the nominal print plane.
    pub fn points(&self) -> impl ExactSizeIterator<Item = [i64; 3]> + '_ {
        self.polyline
            .points
            .iter()
            .map(|point| [point.x, point.y, point.z])
    }

    /// Retained fitting ranges, empty for paths without a fit record.
    pub fn fitting(&self) -> impl ExactSizeIterator<Item = SimplifiedFit> + '_ {
        self.polyline.fitting.iter().map(|fit| SimplifiedFit {
            start: fit.start,
            end: fit.end,
            arc: fit.arc.map(|arc| SimplifiedArc {
                center: arc.center,
                radius: arc.radius,
                length: arc.length,
                clockwise: arc.clockwise,
            }),
        })
    }
}

fn visit_ordered_layer(layer: &OrderedExtrusionLayer, visit: &mut impl FnMut(SimplifiedPath<'_>)) {
    for entity in layer.islands.iter().flat_map(|island| &island.entities) {
        match entity {
            IslandPrintEntity::Perimeter(collection) => {
                let paths = collection.entities.iter().flat_map(|entity| match entity {
                    ExtrusionEntity::Loop(loop_) => &loop_.extrusion_loop.paths,
                    ExtrusionEntity::MultiPath(multi) => &multi.paths,
                    ExtrusionEntity::Path(path) => std::slice::from_ref(path),
                });
                paths.map(materialized_path).for_each(&mut *visit);
            }
            IslandPrintEntity::Fill(entity) => visit_fill(entity, visit),
            IslandPrintEntity::FillCollection(collection) => {
                collection
                    .entities
                    .iter()
                    .for_each(|entity| visit_fill(entity, visit));
            }
            IslandPrintEntity::Thin(gap) => visit_gap(gap, visit),
        }
    }
}

fn visit_fill(entity: &FillExtrusionEntity, visit: &mut impl FnMut(SimplifiedPath<'_>)) {
    match entity {
        FillExtrusionEntity::Path(path) | FillExtrusionEntity::Oriented(path) => {
            visit(SimplifiedPath {
                role: path.role,
                width: path.width,
                height: path.height,
                mm3_per_mm: path.mm3_per_mm,
                polyline: &path.polyline,
            });
        }
        FillExtrusionEntity::VariableWidth(gap) => visit_gap(gap, visit),
    }
}

fn visit_gap(gap: &GapFillEntity, visit: &mut impl FnMut(SimplifiedPath<'_>)) {
    let paths = match gap {
        GapFillEntity::Path(path) => std::slice::from_ref(path),
        GapFillEntity::Loop(paths) => paths,
    };
    paths.iter().map(materialized_path).for_each(visit);
}

fn materialized_path(path: &ExtrusionPath) -> SimplifiedPath<'_> {
    let role = match path.role {
        WallRole::ExternalPerimeter => ExtrusionRole::ExternalPerimeter,
        WallRole::Perimeter => ExtrusionRole::Perimeter,
        WallRole::OverhangPerimeter => ExtrusionRole::OverhangPerimeter,
        WallRole::GapFill => ExtrusionRole::GapFill,
        WallRole::InternalInfill => ExtrusionRole::InternalInfill,
        WallRole::SolidInfill => ExtrusionRole::SolidInfill,
        WallRole::TopSolidInfill => ExtrusionRole::TopSolidInfill,
        WallRole::BottomSurface => ExtrusionRole::BottomSurface,
    };
    SimplifiedPath {
        role,
        width: path.width,
        height: path.height,
        mm3_per_mm: path.mm3_per_mm,
        polyline: &path.polyline,
    }
}

pub(super) fn observe(
    traversal: &PreparedPostClassicTraversal,
    prepared: &PreparedPostIslandPrintOrder,
    raft: Option<&RaftSchedule>,
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let step = SlicingPipelineStep::SimplifyPath;
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    let coordinate_scale = traversal.scale.factor();
    for (object, ordered) in prepared.objects.iter().enumerate() {
        context.run_plugin_step(step, |hook, options| {
            let input = HookInput::SimplifyPath(SimplifiedExtrusions {
                object,
                coordinate_scale,
                nominal: traversal.objects[object].physical_layers(),
                ordered,
                support: &prepared.support_layers[object],
                raft,
            });
            match hook.run(input, options)? {
                HookEdit::Unchanged => Ok(()),
                HookEdit::ReplaceSlices(_)
                | HookEdit::ReplacePreparedFill(_)
                | HookEdit::ReplacePerimeters(_)
                | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                    "path simplification observation does not accept edits",
                )),
            }
        })?;
    }
    Ok(())
}
