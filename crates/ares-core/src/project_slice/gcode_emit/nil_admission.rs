//! Nullable values whose undefined Native integer casts must refuse before
//! emission: `extruder_max_nozzle_count` nil (MultiNozzleUtils.cpp:25-41,
//! INT_MAX).

use crate::options::Nullable;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{OrcaInt, SliceError};

pub(super) fn check(traversal: &PreparedPostClassicTraversal) -> Result<(), SliceError> {
    let settings = &traversal.resolved.views.full;
    let active = settings.project.print.nozzle_diameter.0.len().max(1);
    if settings
        .printer
        .remaining
        .extruder_max_nozzle_count
        .0
        .iter()
        .take(active)
        .any(|count| {
            matches!(count, Nullable::Nil) || matches!(count, Nullable::Value(OrcaInt(i32::MAX)))
        })
    {
        return Err(SliceError::slicing(
            settings,
            traversal.project.first_plate_id(),
            "std::bad_alloc",
            super::tool_ordering::export_started(settings),
        ));
    }
    Ok(())
}
