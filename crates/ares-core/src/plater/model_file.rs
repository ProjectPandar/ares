//! Add Models (`Plater::add_file` / `Plater::priv::load_files` for named
//! model files): finish a parsed `LoadedModelFile` and append its objects to
//! the open plater at the current plate's empty cell.

use std::collections::BTreeSet;

use crate::project::model_file::{LoadedModelFile, ModelFileDecisions};
use crate::{Point3d, SliceError, Transform3d};

use super::{PlaterSession, clipboard_grid};

impl PlaterSession {
    /// `Plater::priv::load_files` + `load_model_objects` for one model file
    /// already parsed by `read_model_file`: finish with the window decisions,
    /// append fresh objects, place new instances on the current plate, ground
    /// or auto-drop them and select/register them.
    pub fn add_model_file(
        &mut self,
        loaded: LoadedModelFile,
        decisions: ModelFileDecisions,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        let preferred = self
            .project
            .settings()
            .printer
            .remaining
            .preferred_orientation
            .0;
        let finished = crate::project::model_file::finish_model_file(
            loaded,
            decisions,
            preferred,
            [0.0, 0.0],
        )?;
        self.append_finished_model_file(finished, auto_drop)
    }

    /// Add Models for several files (`Plater::add_file` multi-file path).
    pub fn add_model_files(
        &mut self,
        files: Vec<(LoadedModelFile, ModelFileDecisions)>,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        let preferred = self
            .project
            .settings()
            .printer
            .remaining
            .preferred_orientation
            .0;
        let keep_relative = !merge_files && !auto_drop;
        let finished = crate::project::model_file::finish_model_files(
            files,
            merge_files || keep_relative,
            preferred,
        )?;
        let added = self.append_finished_model_file(finished, auto_drop)?;
        if !keep_relative {
            return Ok(added);
        }
        let Some(&object) = added.first() else {
            return Ok(added);
        };
        if self.project.objects()[object].volumes().len() < 2 {
            return Ok(added);
        }
        let previous: BTreeSet<u32> = self
            .project
            .objects()
            .iter()
            .map(|item| item.id())
            .collect();
        self.split_to_objects(object, true)?;
        Ok(self
            .project
            .objects()
            .iter()
            .enumerate()
            .filter(|(_, item)| !previous.contains(&item.id()))
            .map(|(index, _)| index)
            .collect())
    }

    fn append_finished_model_file(
        &mut self,
        finished: crate::Project,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        self.clear_calibration();
        let plate_empty = self
            .plates
            .plates
            .get(self.current_plate)
            .is_none_or(|plate| plate.instances.is_empty());
        let mut next_label = self.next_identify_id();
        let new_instances = self.project.append_finished_model_objects(
            finished.into_objects(),
            auto_drop,
            &mut next_label,
        );
        let build_volume = clipboard_grid::build_volume(self);
        let center = clipboard_grid::center(&build_volume);
        let mut objects = BTreeSet::new();
        for (object, instance) in new_instances {
            let z = self.project.objects()[object].instances()[instance]
                .transform()
                .to_column_major()[14];
            let (x, y) = if plate_empty {
                (center[0], center[1])
            } else {
                let cell = clipboard_grid::nearest_empty_cell(
                    self,
                    &build_volume,
                    [center[0] as f32, center[1] as f32],
                    [10.0, 10.0],
                );
                (f64::from(cell[0]), f64::from(cell[1]))
            };
            let placement = Transform3d::IDENTITY.pretranslated(Point3d::new(x, y, z));
            self.project
                .set_instance_transform(object, instance, placement);
            self.project
                .set_instance_assemble(object, instance, placement);
            self.notify_instance_update((object, instance), instance == 0);
            objects.insert(object);
        }
        Ok(objects.into_iter().collect())
    }
}
