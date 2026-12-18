use crate::{
    CancelToken, ProcessEnsureVerticalShellThickness, SliceError,
    parallel::{par_chunks_mut_try, par_for_each_mut_try},
    project_slice::prepare_infill::{
        horizontal_shell_promotion::PreparedPostHorizontalShellPromotion,
        horizontal_shell_propagation::{
            gather, geometry,
            types::{
                NeighborOutcome, SOURCE_KINDS, SourceKind, WorkingFillRecord, WorkingObject,
                WorkingProject,
            },
            window,
        },
    },
};

pub(super) fn project(
    prepared: &PreparedPostHorizontalShellPromotion,
    working: &mut WorkingProject,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    par_for_each_mut_try(
        &mut working.objects,
        cancel,
        |object_index, working_object| {
            propagate_object(prepared, working_object, object_index, cancel)
        },
    )
}

fn propagate_object(
    prepared: &PreparedPostHorizontalShellPromotion,
    working: &mut WorkingObject,
    object_index: usize,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    cancel.check()?;
    let Some(working_records) = working.records.as_mut() else {
        return Ok(());
    };
    let traversal = &prepared.predecessor.objects[object_index];
    let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
    let (plan, _, _) = prelude.object.as_parts().0.as_parts().0.as_parts();
    let layer_count = plan.layers.len();
    if layer_count == 0 {
        return Ok(());
    }
    par_chunks_mut_try(
        working_records,
        layer_count,
        cancel,
        |region_start, region_records| {
            if region_records.iter().all(Option::is_none) {
                return Ok(());
            }
            for layer_offset in 0..region_records.len() {
                cancel.check()?;
                propagate_source(
                    prepared,
                    region_records,
                    [object_index, region_start, layer_offset],
                    cancel,
                )?;
            }
            Ok(())
        },
    )
}

fn propagate_source(
    prepared: &PreparedPostHorizontalShellPromotion,
    region_records: &mut [Option<WorkingFillRecord>],
    [object_index, region_start, layer_offset]: [usize; 3],
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let source_index = region_start + layer_offset;
    let object = &prepared.objects[object_index];
    let traversal = &prepared.predecessor.objects[object_index];
    let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
    let (_, inputs) = prelude.object.as_parts();
    let (Some(_), Some(source_input)) = (&object.records[source_index], &inputs[source_index])
    else {
        return Ok(());
    };
    let options = prelude.object.region_options(source_input);
    if options.ensure_vertical_shell_thickness == ProcessEnsureVerticalShellThickness::EnsureAll {
        return Ok(());
    }
    for kind in SOURCE_KINDS {
        propagate_kind(
            prepared,
            region_records,
            [object_index, region_start, layer_offset],
            kind,
            cancel,
        )?;
    }
    Ok(())
}

fn propagate_kind(
    prepared: &PreparedPostHorizontalShellPromotion,
    region_records: &mut [Option<WorkingFillRecord>],
    indices: [usize; 3],
    kind: SourceKind,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let [object_index, region_start, layer_offset] = indices;
    let source_index = region_start + layer_offset;
    let object = &prepared.objects[object_index];
    let source_record = object.records[source_index]
        .as_ref()
        .expect("a propagated source is populated");
    let traversal = &prepared.predecessor.objects[object_index];
    let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
    let input_object = &prelude.object;
    let (compensated, inputs) = input_object.as_parts();
    let (post_regions, _) = compensated.as_parts();
    let (plan, _, _) = post_regions.as_parts();
    let source_input = inputs[source_index]
        .as_ref()
        .expect("a propagated source input is populated");
    let options = input_object.region_options(source_input);
    let count = window::shell_count(kind, options);
    if !window::source_enabled(count) {
        return Ok(());
    }
    let source = region_records[layer_offset]
        .as_ref()
        .expect("a populated source has a working record");
    let mut solid = gather::source_paths(source_record, &source.fill_surfaces, kind);

    if solid.is_empty() {
        return Ok(());
    }

    for neighbor_layer in window::indices(kind, source_input.planned_layer_index, plan.layers.len())
    {
        cancel.check()?;
        if !window::includes(
            kind,
            [source_input.planned_layer_index, neighbor_layer],
            &plan.layers,
            count,
            options,
        ) {
            break;
        }
        let neighbor_index = region_start + neighbor_layer;
        let outcome = {
            let neighbor_fill = region_records[neighbor_layer]
                .as_ref()
                .map_or(&[][..], |record| record.fill_surfaces.as_slice());
            geometry::process_neighbor(
                geometry::NeighborContext {
                    scale: prepared.predecessor.scale,
                    source_input,
                    neighbor_input: inputs[neighbor_index].as_ref(),
                    options,
                    neighbor_fill,
                },
                &mut solid,
            )?
        };
        match outcome {
            NeighborOutcome::EmptyIntersection => {
                if geometry::should_stop_after_empty(options) {
                    break;
                }
            }
            NeighborOutcome::Rebuilt(fill_surfaces) => {
                let neighbor = region_records[neighbor_layer]
                    .as_mut()
                    .expect("an absent neighbor cannot produce an intersection");
                neighbor.fill_surfaces = fill_surfaces;
                neighbor.dirty = true;
            }
        }
    }
    Ok(())
}
