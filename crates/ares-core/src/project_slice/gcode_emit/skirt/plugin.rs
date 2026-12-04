use super::{
    super::brim::{BrimPlan, GroupBrim},
    SkirtPlan,
};
use crate::{
    ProcessSkirtType, SliceError, SlicerContext,
    geometry::Point,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

/// Completed ordinary skirt and brim plans for one plate. Belt bands are not exposed.
pub struct ObservedSkirtBrim<'a> {
    /// Millimeters per integer XY unit, in the stored plate frame.
    pub coordinate_scale: f64,
    pub skirt_type: ProcessSkirtType,
    /// The writer's plate-frame first-layer hull. Belt hulls are not exposed.
    pub first_layer_hull: Option<&'a [Point]>,
    skirt: Option<&'a SkirtPlan>,
    brim: &'a [Option<BrimPlan>],
}

pub struct SkirtBrimGroup<'a> {
    /// Ordered (print object index, copy index) pairs.
    pub instances: &'a [(usize, usize)],
    /// Plate-frame closed loops, outermost first.
    pub skirt_loops: &'a [Vec<Point>],
    brims: &'a [GroupBrim],
    plans: &'a [Option<BrimPlan>],
}

/// An uncombined instance brim or one planned brim shared by contacting instances.
pub enum ObservedBrim<'a> {
    Instance {
        /// (Print object index, copy index).
        instance: (usize, usize),
        paths: &'a [Vec<Point>],
    },
    Combined {
        /// Ordered (print object index, copy index) pairs.
        instances: &'a [(usize, usize)],
        paths: &'a [Vec<Point>],
    },
}

impl ObservedSkirtBrim<'_> {
    /// Adhesion groups in plan order, omitting groups without any skirt or brim.
    pub fn groups(&self) -> impl Iterator<Item = SkirtBrimGroup<'_>> + '_ {
        self.skirt.into_iter().flat_map(|plan| {
            plan.member_groups
                .iter()
                .filter(|group| !group.loops.is_empty() || !group.brims.is_empty())
                .map(|group| SkirtBrimGroup {
                    instances: &group.members,
                    skirt_loops: &plan.loops[group.loops.clone()],
                    brims: &group.brims,
                    plans: self.brim,
                })
        })
    }

    /// Instance brims not owned by a skirt group, in stored owner and copy order.
    pub fn ungrouped_brims(&self) -> impl Iterator<Item = ObservedBrim<'_>> + '_ {
        self.brim
            .iter()
            .enumerate()
            .flat_map(|(owner, plan)| {
                plan.iter()
                    .flat_map(|plan| &plan.instances)
                    .map(move |entry| ((owner, entry.copy), &entry.paths))
            })
            .filter(|(instance, _)| {
                self.skirt
                    .and_then(|skirt| skirt.instance_group(*instance))
                    .is_none()
            })
            .map(|(instance, paths)| ObservedBrim::Instance { instance, paths })
    }
}

impl SkirtBrimGroup<'_> {
    /// Brim paths in plan order. Paths of a combined brim appear only once.
    pub fn brims(&self) -> impl ExactSizeIterator<Item = ObservedBrim<'_>> + '_ {
        self.brims.iter().map(|brim| match brim {
            GroupBrim::Instance { owner, copy } => ObservedBrim::Instance {
                instance: (*owner, *copy),
                paths: &brim
                    .plan(self.plans)
                    .instances
                    .iter()
                    .find(|entry| entry.copy == *copy)
                    .expect("group brim has its instance plan")
                    .paths,
            },
            GroupBrim::Combined { instances, plan } => ObservedBrim::Combined {
                instances,
                paths: &plan.paths,
            },
        })
    }
}

pub(in crate::project_slice::gcode_emit) fn observe(
    traversal: &PreparedPostClassicTraversal,
    skirt: Option<&SkirtPlan>,
    brim: &[Option<BrimPlan>],
    build_hull: impl FnOnce() -> Vec<Point>,
    context: &mut SlicerContext<'_>,
) -> Result<Option<Vec<Point>>, SliceError> {
    let step = SlicingPipelineStep::SkirtBrim;
    if !context.uses_plugin_step(step) {
        return Ok(None);
    }
    context.check_canceled()?;
    // FirstLayerIslands includes the lowest belt apron (Print.cpp:3877–3889).
    let settings = &traversal.resolved.views.full;
    let hull = (!settings.printer.remaining.belt_printer.0).then(build_hull);
    context.run_plugin_step(step, |hook, options| {
        let input = HookInput::SkirtBrim(ObservedSkirtBrim {
            coordinate_scale: traversal.scale.factor(),
            skirt_type: settings.process.print.skirt_type,
            first_layer_hull: hull.as_deref(),
            skirt,
            brim,
        });
        match hook.run(input, options)? {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplaceSlices(_)
            | HookEdit::ReplacePreparedFill(_)
            | HookEdit::ReplacePerimeters(_)
            | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                "skirt and brim observation does not accept edits",
            )),
        }
    })?;
    Ok(hull)
}
