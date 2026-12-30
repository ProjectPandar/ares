use super::{AppliedPlate, ProjectSliceState};
use crate::project_slice::{
    planning::plan_project,
    raw_intersections::{prepare_projected_objects, slice_projected_objects},
};
use crate::{SliceError, geometry::CoordinateScale, options::write_config_block};

impl AppliedPlate {
    pub(in crate::project_slice) fn admit_slicedata(
        &self,
        access: super::super::slicedata::load::SliceDataAccess<'_>,
    ) -> Result<(), SliceError> {
        super::super::slicedata::load::admit_plate(&self.project, &self.resolved, access)
    }

    pub(in crate::project_slice) fn report(&self, report: &mut crate::SlicedPlate) {
        self.report_config.write(report);
    }

    pub(in crate::project_slice) fn prepare(
        self,
        cancel: &crate::CancelToken,
        reuse_shared: bool,
    ) -> Result<ProjectSliceState, SliceError> {
        cancel.check()?;
        let Self {
            project,
            resolved,
            validation_warnings,
            placement: _,
            report_config,
            blocking_error,
        } = self;
        if let Some(error) = blocking_error {
            return Err(error);
        }
        // OrcaSlicer writes the config block into every sliced G-code and uses it
        // as the machine/layer template placeholder source (`GCode.cpp` config
        // export), not only for Bambu Lab printers.
        let mut config_block = Vec::new();
        // `wipe_tower_x`/`_y` echo the sliced plate's entry: `get_at(print.get_plate_index())`
        // (`GCode.cpp:8342-8346` at v2.5.0-beta `345efec64`).
        write_config_block(
            &resolved.views,
            (
                &project.documents().project_settings_raw,
                project.documents().config_composer,
            ),
            project.current_plate_index(),
            (None, resolved.is_bbl),
            &mut config_block,
        )?;
        let config_block = (!config_block.is_empty()).then_some(config_block);
        let scale = CoordinateScale::Normal;
        let planned_objects = plan_project(&project, &resolved, scale, |_, _, _, _| {})?;
        let layout = super::super::shared::SharedLayout::new(&resolved.objects, reuse_shared);
        let planned_objects = planned_objects
            .into_iter()
            .enumerate()
            .filter_map(|(index, plan)| layout.keeps_full(index).then_some(plan))
            .collect();
        let projected_objects = prepare_projected_objects(project.objects(), planned_objects)?;
        let mut looped_objects = slice_projected_objects(
            (project.objects(), &resolved.objects),
            projected_objects,
            scale,
            (
                &resolved.views.full.filament.region,
                resolved.logical_filament_count,
                resolved.process_variant_indices.as_slice(),
            ),
            cancel,
        )?;
        super::super::belt::align_active_purge_plans(&mut looped_objects, &resolved);
        Ok(ProjectSliceState {
            project,
            resolved,
            config_block,
            scale,
            looped_objects,
            validation_warnings,
            loaded: None,
            report_config,
        })
    }
}

impl ProjectSliceState {
    pub(in crate::project_slice) fn report(&self, report: &mut crate::SlicedPlate) {
        self.report_config.write(report);
    }
}
