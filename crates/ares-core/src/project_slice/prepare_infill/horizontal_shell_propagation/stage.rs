use crate::{
    CancelToken, ProcessEnsureVerticalShellThickness, SliceError,
    geometry::CoordinateScale,
    project_slice::prepare_infill::{
        horizontal_shell_promotion::PreparedPostHorizontalShellPromotion,
        horizontal_shell_propagation::types::{
            PreparedPostHorizontalShellPropagation, WorkingFillRecord, WorkingObject,
            WorkingProject,
        },
        surface_type_detection::types::PreparedSurfaceTypeRecord,
    },
};

pub(super) fn prepare(
    prepared: PreparedPostHorizontalShellPromotion,
    cancel: &CancelToken,
) -> Result<PreparedPostHorizontalShellPropagation, SliceError> {
    cancel.check()?;
    validate_alignment(&prepared);

    let mut working = build_working_graph(&prepared);
    super::propagate::project(&prepared, &mut working, cancel)?;
    cancel.check()?;
    Ok(commit_dirty(prepared, working))
}

fn build_working_graph(prepared: &PreparedPostHorizontalShellPromotion) -> WorkingProject {
    let objects = prepared
        .objects
        .iter()
        .zip(&prepared.predecessor.objects)
        .map(|(object, traversal)| {
            let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
            let (compensated, inputs) = prelude.object.as_parts();
            let (plan, _, _) = compensated.as_parts().0.as_parts();
            let layer_count = plan.layers.len();
            let is_active_slot = |index: usize| {
                let (Some(_), Some(input)) = (&object.records[index], &inputs[index]) else {
                    return false;
                };
                let options = prelude.object.region_options(input);
                options.ensure_vertical_shell_thickness
                    != ProcessEnsureVerticalShellThickness::EnsureAll
                    && super::types::SOURCE_KINDS.into_iter().any(|kind| {
                        super::window::source_enabled(super::window::shell_count(kind, options))
                    })
            };
            let active = (0..object.records.len()).any(&is_active_slot);
            let records = active.then(|| {
                clone_active_object_records(&object.records, layer_count, &is_active_slot)
            });
            WorkingObject { records }
        })
        .collect();
    WorkingProject { objects }
}

fn clone_active_object_records(
    records: &[Option<PreparedSurfaceTypeRecord>],
    layer_count: usize,
    is_active_slot: &dyn Fn(usize) -> bool,
) -> Vec<Option<WorkingFillRecord>> {
    if layer_count == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(records.len());
    for (region_idx, chunk) in records.chunks(layer_count).enumerate() {
        let base = region_idx * layer_count;
        if (base..base + chunk.len()).any(is_active_slot) {
            out.extend(
                chunk
                    .iter()
                    .map(|record| clone_working_record(record.as_ref())),
            );
        } else {
            out.resize_with(out.len() + chunk.len(), || None);
        }
    }
    out
}

fn clone_working_record(record: Option<&PreparedSurfaceTypeRecord>) -> Option<WorkingFillRecord> {
    record.map(|record| WorkingFillRecord {
        fill_surfaces: record.fill_surfaces.clone(),
        dirty: false,
    })
}

fn commit_dirty(
    prepared: PreparedPostHorizontalShellPromotion,
    working: WorkingProject,
) -> PreparedPostHorizontalShellPropagation {
    let PreparedPostHorizontalShellPromotion {
        predecessor,
        mut objects,
    } = prepared;
    for (object, working_object) in objects.iter_mut().zip(working.objects) {
        let Some(working_records) = working_object.records else {
            continue;
        };
        for (original, working) in object.records.iter_mut().zip(working_records) {
            match (original, working) {
                (Some(original), Some(working)) if working.dirty => {
                    original.fill_surfaces = working.fill_surfaces;
                }
                (Some(_), Some(_)) | (Some(_), None) | (None, None) => {}
                _ => unreachable!("validated O26 slots remain aligned"),
            }
        }
    }
    PreparedPostHorizontalShellPropagation {
        predecessor,
        objects,
    }
}

fn validate_alignment(prepared: &PreparedPostHorizontalShellPromotion) {
    assert_eq!(
        prepared.predecessor.scale,
        CoordinateScale::from_printable_area(
            &prepared
                .predecessor
                .resolved
                .views
                .full
                .printer
                .remaining
                .printable_area,
        )
    );
    let object_count = prepared.objects.len();
    assert_eq!(prepared.predecessor.objects.len(), object_count);

    for (object, traversal) in prepared.objects.iter().zip(&prepared.predecessor.objects) {
        let count = object.records.len();
        let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
        let input_object = &prelude.object;
        let (compensated, inputs) = input_object.as_parts();
        let (post_regions, lslices) = compensated.as_parts();
        let (plan, _, regions) = post_regions.as_parts();
        assert_eq!(inputs.len(), count);
        assert_eq!(plan.layers.len() * regions.len(), count);
        assert_eq!(lslices.len(), plan.layers.len());
        assert_eq!(
            (plan.source_object_index, plan.transform_index),
            input_object.identity()
        );

        for (index, (record, input)) in object.records.iter().zip(inputs).enumerate() {
            match (record, input) {
                (Some(_), Some(input)) => {
                    assert_eq!(input_object.region_layer_record_index(input.current), index);
                    assert_eq!(input.planned_layer_index, input.current.layer_index);
                    assert_eq!(input.layer_id, plan.layers[input.current.layer_index].id);
                    assert_eq!(
                        input.region_id,
                        regions[input.current.region_index].as_parts().0
                    );
                    assert_eq!(input.compatible_region_ids, [input.region_id]);
                    assert_eq!(
                        (input.source_object_index, input.transform_index),
                        input_object.identity()
                    );
                }
                (None, None) => {}
                _ => panic!("O26 slots remain aligned across the complete predecessor"),
            }
        }
    }
}
