//! Per-layer skirt emission — runs once per chunk before any object
//! content (`GCode.cpp:4388+`), on the layers the skirt covers. Raft
//! chunks emit the skirt around the raft polygons (the skirt layer index
//! is the raft layer index — with a raft, the covered layers start at
//! the raft flange).

use super::super::{motion, skirt};
use super::entry::EntryGeometry;
use super::entry_builder::EntryBuilder;
use super::raft_schedule::RaftSchedule;
use super::schedule::LayerToPrint;
use crate::geometry::ExPolygon;
use crate::project_slice::{
    perimeters::classic::traversal::types::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};

/// Inputs to the per-chunk skirt loop (`GCode.cpp:4388+`).
pub(super) struct SkirtEmission<'a, 'b> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) entries: &'a [LayerToPrint],
    pub(super) support: &'a [Vec<InstalledSupportLayer>],
    pub(super) skirt: &'a Option<skirt::SkirtPlan>,
    pub(super) raft: &'a Option<RaftSchedule>,
    pub(super) print_z: f64,
    pub(super) start_angle_deg: f64,
    pub(super) schedule: &'a mut super::skirt_schedule::SkirtSchedule,
    pub(super) entry_builder: &'a mut EntryBuilder<'b>,
    pub(super) timelapse_context: super::super::timelapse::Context<'a>,
    pub(super) chunk_slices: &'a std::rc::Rc<[ExPolygon]>,
    pub(super) chunk_perimeter_spacing: f64,
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    SkirtEmission {
        traversal,
        entries,
        support,
        skirt,
        raft,
        print_z,
        start_angle_deg,
        schedule,
        entry_builder,
        timelapse_context,
        chunk_slices,
        chunk_perimeter_spacing,
    }: SkirtEmission<'_, '_>,
) -> Result<(), crate::SliceError> {
    if skirt
        .as_ref()
        .is_some_and(|plan| plan.per_object() && plan.group_count() > 0)
    {
        return Ok(());
    }
    if let (Some(entry), Some(plan)) = (entries.first(), skirt) {
        let object = entry.object_index;
        let synthetic_only = entry.object_layer.is_none()
            && entry.raft_layer.is_none()
            && entry.support_layer.is_some_and(|index| {
                support[object]
                    .get(index)
                    .is_some_and(|layer| layer.is_wipe_tower())
            });
        if synthetic_only {
            return Ok(());
        }
        let Some((skirt_plan_index, skirt_height)) = schedule.next(print_z, plan.layer_count)
        else {
            return Ok(());
        };
        let skirt_layer = entry.object_layer.unwrap_or(0);
        let geometry = if let Some(raft_index) = entry.raft_layer {
            let raft_polygons = raft
                .as_ref()
                .and_then(|raft| raft.plans.get(object))
                .and_then(|plans| plans.get(raft_index))
                .map(|plan| {
                    plan.polygons
                        .iter()
                        .map(|polygon| crate::geometry::ExPolygon::new(polygon.clone(), Vec::new()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let raft_polygons: std::rc::Rc<[ExPolygon]> = raft_polygons.into();
            EntryGeometry {
                previous_curled: &[],
                top_surfaces: Vec::new(),
                lower_boundary: None,
                nearest_penalties: None,
                layer_slices: std::rc::Rc::clone(&raft_polygons),
                internal_surfaces: Vec::new(),
                chunk_slices: raft_polygons,
                chunk_perimeter_spacing: 0.0,
            }
        } else if entry.object_layer.is_some() {
            entry_builder.geometry(object, skirt_layer, chunk_perimeter_spacing)
        } else {
            let layer = &support[object][entry
                .support_layer
                .expect("support-only pair has a support layer")];
            EntryGeometry {
                previous_curled: &[],
                top_surfaces: Vec::new(),
                lower_boundary: None,
                nearest_penalties: None,
                layer_slices: layer.slices.clone().into(),
                internal_surfaces: Vec::new(),
                chunk_slices: std::rc::Rc::clone(chunk_slices),
                chunk_perimeter_spacing,
            }
        };
        let motion_geometry = if entry.object_layer.is_some() {
            geometry.view(timelapse_context, object, skirt_layer, false)
        } else {
            geometry.view_raft(timelapse_context)
        };
        // `GCode.cpp:4413/:4448`: the whole skirt emission plans travels
        // against the external boundary; the window closes after the
        // loops, then `:4449-4450` arms the one-shot disable (straight
        // travel to the first object point) at emission END on the first
        // layer (upstream `loops.first == 0` loop-0 extruder condition;
        // multi-extruder loop ranges deferred).
        state.use_external_mp = true;
        let first_layer = super::group::on_first_layer(traversal, entries, support, raft);
        plan.emit(
            output,
            skirt::SkirtLayer {
                index: skirt_plan_index,
                first_layer,
                height_mm: skirt_height,
                start_angle_deg,
            },
            motion_geometry,
            state,
        )?;
        state.use_external_mp = false;
        if first_layer {
            state.avoid_crossing_disabled_once = true;
        }
    }
    Ok(())
}
