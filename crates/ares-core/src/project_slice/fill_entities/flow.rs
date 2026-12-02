//! The materialized flow for fill entities (role/bridge spacing rules).

use crate::ExtrusionRole;

// FillBase.cpp:148-157: propagate with_spacing failures at the source call site.
pub(in crate::project_slice) fn materialized_flow(
    params: crate::project_slice::group_fills::SurfaceFillParams,
    spacing: f32,
) -> Result<crate::project_slice::perimeters::types::Flow, crate::SliceError> {
    let mut flow = if params.extrusion_role == ExtrusionRole::InternalInfill && !params.bridge {
        params.flow
    } else {
        crate::project_slice::perimeters::flow::with_spacing(params.flow, spacing)?
    };
    // Bottom and internal-bridge flow are still pre-baked; top flow is resolved at export.
    flow.mm3_per_mm *= params.flow_ratio;
    Ok(flow)
}
