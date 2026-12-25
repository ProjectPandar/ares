use super::SlicerContext;

impl<'a> SlicerContext<'a> {
    /// Clones the slice configuration for a validation probe before execution hooks attach.
    #[must_use]
    pub fn clone_for_probe(&self) -> Self {
        Self {
            seed: self.seed,
            rng: self.rng.clone(),
            cancel: self.cancel.clone(),
            plugin_session: None,
            export_capture: None,
            capture_slicedata: self.capture_slicedata,
            slicedata_load: self.slicedata_load.clone(),
            status: None,
            include_warning_statuses: self.include_warning_statuses,
            pending_export_warnings: self.pending_export_warnings.clone(),
            validation_warnings: self.validation_warnings.clone(),
            validation_warning: None,
            gcode_diagnostic: self.gcode_diagnostic,
            tree_support_diagnostic: self.tree_support_diagnostic,
            // The slice that follows the probe reports the orientations.
            orientation_diagnostic: None,
            gcode_filename: self.gcode_filename,
            thumbnail_images: self.thumbnail_images.clone(),
            render_thumbnails: self.render_thumbnails,
            max_triangle_count: self.max_triangle_count,
            no_check: self.no_check,
            cli_warning_strict: self.cli_warning_strict,
            path_conflict_mode: self.path_conflict_mode,
            cli_manual_filament_check: self.cli_manual_filament_check,
            cli_arrange_rotations: self.cli_arrange_rotations,
            cli_allow_multicolor_oneplate: self.cli_allow_multicolor_oneplate,
            cli_align_to_y_axis: self.cli_align_to_y_axis,
            cli_arrange: self.cli_arrange,
            cli_load_placement: self.cli_load_placement,
            cli_bed_reduction: self.cli_bed_reduction,
            cli_saved_transforms: self.cli_saved_transforms,
            cli_skip_objects: self.cli_skip_objects,
            cli_repetitions: self.cli_repetitions,
            cli_ensure_on_bed: self.cli_ensure_on_bed,
            cli_orient: self.cli_orient,
            enable_timelapse: self.enable_timelapse,
            custom_gcodes: self.custom_gcodes.clone(),
            downward: None,
            hub_ams: self.hub_ams,
            normative_check: self.normative_check,
            skip_modified_gcodes: self.skip_modified_gcodes,
            allow_mix_temp: self.allow_mix_temp,
            model_metadata: self.model_metadata,
        }
    }
}
