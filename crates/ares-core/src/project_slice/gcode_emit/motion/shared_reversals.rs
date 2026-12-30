//! Support shared-entity reversal and print-object sharing.
//! Support chains the owned shared entity list in place; infill instead uses
//! call-local copies (`GCode.cpp:8974–9008`).

use super::state::{EmitState, LayerGeometry};

/// The existing support ledger retains orientation state per PrintObject
/// and layer. Its ownership rewrite is separate from the infill port.
/// Upstream layer entity set a shared-reversal ledger is keyed by: object
/// layers and support layers are disjoint entity sets
/// (`PrintObject::layers()` / `m_support_layers`, Print.cpp:2103-2106).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::project_slice::gcode_emit) enum SharedLayerId {
    Object(usize),
    Support(usize),
}

/// The chained-emission scope of one `(print object, layer)` pass:
/// the emitting object (`session`, which discriminates objects sharing
/// one representative), the sharing-group representative source object,
/// and the shared layer entity set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::project_slice::gcode_emit) struct ReversalScope {
    pub(in crate::project_slice::gcode_emit) session: usize,
    /// The representative print object `(source object, transform index)`.
    pub(in crate::project_slice::gcode_emit) representative: (usize, usize),
    pub(in crate::project_slice::gcode_emit) layer: SharedLayerId,
}

/// Emission-phase context: the layer geometry plus its shared-reversal
/// scope, threading the chained phases without widening signatures.
#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct EmissionPhase<'a> {
    pub(in crate::project_slice::gcode_emit) geometry: LayerGeometry<'a>,
    pub(in crate::project_slice::gcode_emit) reversal: ReversalScope,
}

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct SharedEntityReversals;

impl SharedEntityReversals {
    pub(in crate::project_slice::gcode_emit) fn chain_support<
        T: crate::project_slice::perimeters::classic::shortest_path::ChainEntity,
    >(
        &mut self,
        _scope: ReversalScope,
        entities: &mut Vec<T>,
        start: crate::geometry::Point,
        scale: crate::geometry::CoordinateScale,
    ) {
        // `GCode.cpp:9036-9040` chains the shared `support_fills` entities in
        // place; their reversals persist directly on those entities for the
        // next object/instance pass.
        let _ =
            crate::project_slice::perimeters::classic::shortest_path::chain_and_reorder_entities_flips(
                entities,
                Some(start),
                scale,
            );
    }
}

impl EmitState {
    /// Print.cpp:2193-2194,2240-2251: sharing is decided once in print-object
    /// order by `shares_print_toolpaths` and exact transform equality; later
    /// print objects consume the representative recorded on their resolved
    /// transform group. Returns the representative
    /// `(source object, transform index)`.
    pub(in crate::project_slice::gcode_emit) fn shared_toolpath_object(
        &mut self,
        traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
        object_index: usize,
    ) -> (usize, usize) {
        let identity = traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .identity();
        if let Some(&representative) = self.print_sharing.get(&identity) {
            return representative;
        }
        let resolved = traversal
            .resolved
            .objects
            .iter()
            .find(|object| object.source_object_index == identity.0)
            .expect("every sliced object has resolved config");
        let representative = resolved.print_objects[identity.1].representative;
        self.print_sharing.insert(identity, representative);
        representative
    }
}

impl EmitState {
    /// The chained-emission scope for one `(print object, layer)` pass:
    /// `session` is the emitting ares print object (discriminating objects
    /// of one sharing group), the representative comes from
    /// `shared_toolpath_object`, and `layer` names the shared entity set.
    pub(in crate::project_slice::gcode_emit) fn reversal_scope(
        &mut self,
        traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
        object_index: usize,
        layer: SharedLayerId,
    ) -> ReversalScope {
        ReversalScope {
            session: object_index,
            representative: self.shared_toolpath_object(traversal, object_index),
            layer,
        }
    }
}
