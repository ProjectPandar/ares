//! Emission-phase context: layer geometry for the chained emission passes.

use super::state::LayerGeometry;

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct EmissionPhase<'a> {
    pub(in crate::project_slice::gcode_emit) geometry: LayerGeometry<'a>,
}
