//! Print.cpp:5124–5184 caches the generator's filament and nozzle columns
//! independently. Cooling and the processor request uncached columns.
use super::{PreparedPostClassicTraversal, tags::Tags};
use crate::{GCodeDiagnostic, NozzleVolumeType};

#[derive(Default)]
pub(super) struct HybridLookups {
    // Filament id and whether extrusion has requested its nozzle column.
    tools: Vec<(usize, bool)>,
    layers: Vec<usize>,
    cooled: usize,
}

impl HybridLookups {
    pub(super) fn new(
        traversal: &PreparedPostClassicTraversal,
        report: Option<&dyn Fn(GCodeDiagnostic<'_>)>,
    ) -> Self {
        let mut lookups = Self::default();
        let resolved = &traversal.resolved;
        let (Some(assignments), Some(report)) = (&resolved.process_nozzle_assignments, report)
        else {
            return lookups;
        };
        // GCode.cpp:10921–10934 primes the filament cache for the template arrays.
        let count = resolved.views.full.filament.gcode.filament_type.0.len();
        for (id, nozzle) in assignments.iter().enumerate() {
            if nozzle.is_none_or(|n| n.volume != NozzleVolumeType::Hybrid as i32) {
                continue;
            }
            lookups.tools.push((id, false));
            if id < count {
                report(GCodeDiagnostic::HybridNozzle);
            }
        }
        lookups
    }

    pub(super) fn begin_layer(&mut self) {
        if !self.tools.is_empty() {
            self.layers.push(0);
        }
    }

    pub(super) fn extrusion(&mut self, tool: usize) {
        if let Some((_, cached)) = self.tools.iter_mut().find(|(id, _)| *id == tool)
            && !*cached
        {
            *cached = true;
            *self.layers.last_mut().unwrap() += 1;
        }
    }

    // CoolingBuffer.cpp:768,895–919 applies all changes before releasing the
    // buffered span to the processor, including changes in support layers.
    pub(super) fn fan(&mut self, tool: usize) {
        if self.has_tool(tool)
            && let Some(count) = self.layers.get_mut(self.cooled)
        {
            *count += 1;
        }
    }

    pub(super) fn finish_cooling(&mut self, held_back: bool) {
        self.cooled = self.layers.len().saturating_sub(usize::from(held_back));
    }

    fn has_tool(&self, tool: usize) -> bool {
        self.tools.iter().any(|(id, _)| *id == tool)
    }
}

// Ares estimates the complete export in one pass. Deliver the generator's
// lookups at each layer boundary to preserve their order with T commands.
#[derive(Clone, Copy)]
pub(super) struct ExportDiagnostics<'a> {
    pub(super) report: &'a dyn Fn(GCodeDiagnostic<'_>),
    pub(super) hybrid: &'a HybridLookups,
    pub(super) tags: Tags,
    pub(super) layer: usize,
}

impl ExportDiagnostics<'_> {
    pub(super) fn line(&mut self, line: &str) {
        if self.layer < self.hybrid.layers.len() && line == self.tags.layer_change() {
            for _ in 0..self.hybrid.layers[self.layer] {
                (self.report)(GCodeDiagnostic::HybridNozzle);
            }
            self.layer += 1;
        }
    }

    // GCodeProcessor.cpp:7511,7757–7769 reads the newly mounted machine slot.
    pub(super) fn change(&self, tool: usize) {
        if self.hybrid.has_tool(tool) {
            (self.report)(GCodeDiagnostic::HybridNozzle);
        }
    }
}
