//! `ArrangeJob.cpp:165-207`: grow a compacted prime tower's arrange polygon.

use crate::SliceError;
use crate::arrangement::{
    ArrangeParams, ArrangePolygon, SCALING_FACTOR, compacted_tower_arrange_clearance,
    update_selected_items_inflation,
};
use crate::geometry::{ExPolygon, JoinType, offset_paths};
use crate::plater::PlaterSession;

impl PlaterSession {
    /// `arranged_object_gap` (`ArrangeJob.cpp:165-175`): the smallest inflation the
    /// selected objects will get, in mm.
    pub(in crate::plater) fn arranged_object_gap(
        &self,
        params: &ArrangeParams,
        selected: &[ArrangePolygon],
    ) -> Result<f64, SliceError> {
        if selected.is_empty() {
            return Ok(0.0);
        }
        let config = crate::plater::arrange_job::params::arrange_config(self.project.settings())?;
        let mut params_copy = params.clone();
        let mut selected_copy = selected.to_vec();
        update_selected_items_inflation(&mut selected_copy, &config, &mut params_copy);
        let min = selected_copy
            .iter()
            .map(|ap| ap.inflation)
            .min()
            .unwrap_or(0);
        Ok(min as f64 * SCALING_FACTOR)
    }

    /// `grow_compacted_wipe_tower` (`ArrangeJob.cpp:181-207`): grow a compacted tower's
    /// polygon by the clearance the selected objects need.
    pub(in crate::plater) fn grow_tower_polygon(
        &self,
        mut ap: ArrangePolygon,
        params: &mut ArrangeParams,
        selected: &[ArrangePolygon],
    ) -> Result<ArrangePolygon, SliceError> {
        if !params.compacted_tower || ap.poly.contour().points().is_empty() {
            return Ok(ap);
        }
        let settings = self.project.settings();
        let padding =
            crate::print::validate::compacted_tower::arrange_footprint_padding(settings, 0.0);
        let delta = (padding / SCALING_FACTOR) as f32;
        // `ArrangeJob.cpp:195` calls offset(contour, delta) with Clipper's default
        // miter join and limit 3; only the growth offset below is round.
        let footprint = offset_paths(
            std::slice::from_ref(ap.poly.contour()),
            delta,
            JoinType::Miter,
            3.0,
        )
        .map_err(|error| SliceError::InvalidInput(format!("tower footprint offset: {error:?}")))?;
        let Some(footprint) = footprint.first() else {
            return Ok(ap);
        };
        let Some(zone) =
            crate::print::validate::compacted_tower::arrange_zone(settings, footprint.clone())?
        else {
            return Ok(ap);
        };
        let clearance = compacted_tower_arrange_clearance(selected, params, zone.body_radius);
        let gap = self.arranged_object_gap(params, selected)?;
        let growth = ((clearance - gap).max(0.0) / SCALING_FACTOR) as i64;
        let grown = offset_paths(
            std::slice::from_ref(&zone.hull),
            growth as f32,
            JoinType::Round,
            0.1 / SCALING_FACTOR,
        )
        .map_err(|error| SliceError::InvalidInput(format!("tower growth offset: {error:?}")))?;
        let Some(contour) = grown.first() else {
            return Ok(ap);
        };
        ap.poly = ExPolygon::new(contour.clone(), Vec::new());
        params.compacted_tower_growth = growth;
        Ok(ap)
    }
}
