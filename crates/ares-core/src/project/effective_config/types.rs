use crate::{
    ObjectOptions, OrcaInts, ProjectSettings, RegionOptions,
    options::project_config_views::ProjectConfigViews, project::transform::Transform3d,
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BoundedResolvedProjectConfig {
    pub(crate) views: ProjectConfigViews,
    pub(crate) filament_variant_checkpoint: ProjectSettings,
    pub(crate) applied_filament_map: OrcaInts,
    pub(crate) is_bbl: bool,
    pub(crate) process_nozzle_assignments: Option<Vec<Option<crate::options::ProcessNozzle>>>,
    /// Published grouping result maps (`Print::get_layered_nozzle_group_result`).
    pub(crate) published_maps: Option<ManualNozzleMaps>,
    pub(crate) slice_used_filaments: Vec<usize>,
    pub(crate) slice_first_layer_filaments: Vec<usize>,
    pub(crate) process_variant_indices: Vec<usize>,
    pub(crate) logical_filament_count: usize,
    pub(crate) shrinkage_z: f64,
    pub(crate) same_shrinkage_compensations: bool,
    pub(crate) usage: BoundedProjectUsage,
    pub(crate) print_object_count: usize,
    pub(crate) new_extruder_count: usize,
    pub(crate) objects: Vec<ResolvedProjectObject>,
    pub(crate) saved_diagnostics: Vec<crate::SavedProjectDiagnostic>,
}

/// GCode.cpp:10900–10919 reads the grouping result, not the saved project maps.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ManualNozzleMaps {
    pub(crate) extruders: OrcaInts,
    pub(crate) volumes: OrcaInts,
    pub(crate) nozzles: OrcaInts,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProjectUsageCoverage {
    TypedConfigSourcesOnly,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BoundedProjectUsage {
    pub(crate) supported_used_filaments: Vec<usize>,
    pub(crate) coverage: ProjectUsageCoverage,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResolvedPrintObjectConfig {
    pub(crate) transform: Transform3d,
    pub(crate) instance_indices: Vec<usize>,
    /// Earlier print-object representative `(source object, transform group)`.
    pub(crate) representative: (usize, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResolvedModelPartCandidate {
    pub(crate) volume_index: usize,
    pub(crate) region: RegionOptions,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResolvedLayerCandidate {
    pub(crate) min_z: f64,
    pub(crate) max_z: f64,
    pub(crate) source_range_index: Option<usize>,
    pub(crate) model_parts: Vec<ResolvedModelPartCandidate>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResolvedProjectObject {
    pub(crate) source_object_index: usize,
    pub(crate) object: ObjectOptions,
    pub(crate) print_objects: Vec<ResolvedPrintObjectConfig>,
    pub(crate) layer_candidates: Vec<ResolvedLayerCandidate>,
    pub(crate) gradient_volume_slots: Vec<i32>,
    pub(crate) all_regions: Vec<RegionOptions>,
    pub(crate) own_regions: Vec<RegionOptions>,
}

impl ResolvedProjectObject {
    pub(crate) fn schedule_source<'a>(
        &self,
        transform_index: usize,
        sources: &'a [crate::ProjectObject],
    ) -> &'a crate::ProjectObject {
        &sources[self.print_objects[transform_index].representative.0]
    }
}
