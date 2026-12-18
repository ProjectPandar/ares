use crate::{
    CancelToken, SliceError, project_slice::prepare_infill::bridge_over_infill::transaction,
};

mod process;

pub(in crate::project_slice) struct PreparedPostInfillCombination {
    pub(in crate::project_slice) predecessor: transaction::PreparedPostBridgeOverInfill,
}

pub(in crate::project_slice) fn prepare(
    mut predecessor: transaction::PreparedPostBridgeOverInfill,
    cancel: &CancelToken,
) -> Result<PreparedPostInfillCombination, SliceError> {
    cancel.check()?;
    let horizontal = &mut predecessor.predecessor.predecessor;
    let traversal = &horizontal.predecessor;
    let nozzles = &traversal.resolved.views.full.project.print.nozzle_diameter;
    let scale = traversal.scale;
    let traversal_objects = &traversal.objects;
    crate::parallel::par_for_each_mut_try(
        &mut horizontal.objects,
        cancel,
        |object_index, object| {
            process::apply(
                object,
                &traversal_objects[object_index],
                nozzles,
                scale,
                cancel,
            )
        },
    )?;
    cancel.check()?;
    Ok(PreparedPostInfillCombination { predecessor })
}
