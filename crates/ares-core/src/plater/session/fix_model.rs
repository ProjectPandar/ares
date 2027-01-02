//! Selection-scoped Fix Model / Fix All / Fix All Plates (`GUI_ObjectList.cpp:6439-6589`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::{FixSelection, ProjectFix};

/// One model target that failed while repairing (`GUI_ObjectList.cpp:6527-6589`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixModelFailure {
    pub model: String,
    pub reason: String,
}

/// `ObjectList::fix_through_cgal` outcome and notifications.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixModelReport {
    pub repaired: Vec<String>,
    pub failed: Vec<FixModelFailure>,
    pub unchanged: usize,
    pub painting_removed: bool,
    pub modified_objects: Vec<usize>,
}

impl FixModelReport {
    /// Exact message blocks built at `GUI_ObjectList.cpp:6555-6589`.
    pub fn message(&self) -> String {
        let mut blocks = Vec::new();
        if !self.repaired.is_empty() {
            let heading = if self.repaired.len() == 1 {
                "The following model object has been repaired:"
            } else {
                "The following model objects have been repaired:"
            };
            let mut block = heading.to_owned();
            for model in &self.repaired {
                block.push_str("\n   - ");
                block.push_str(model);
            }
            blocks.push(block);
        }
        if !self.failed.is_empty() {
            let heading = if self.failed.len() == 1 {
                "Failed to repair the following model object:"
            } else {
                "Failed to repair the following model objects:"
            };
            let mut block = heading.to_owned();
            for failure in &self.failed {
                block.push_str("\n   - ");
                block.push_str(&failure.model);
                block.push_str(": ");
                block.push_str(&failure.reason);
            }
            blocks.push(block);
        }
        if self.unchanged > 0 {
            blocks.push(format!(
                "{} model {} needed no repair.",
                self.unchanged,
                if self.unchanged == 1 {
                    "object"
                } else {
                    "objects"
                }
            ));
        }
        if blocks.is_empty() {
            "Repairing was canceled".to_owned()
        } else {
            blocks.join("\n\n")
        }
    }

    /// `Plater::notify_painting_removed` (`Plater.cpp:22354-22360`).
    pub fn painting_notice(&self) -> Option<&'static str> {
        self.painting_removed
            .then_some("Custom supports and color painting were removed before repairing.")
    }
}

impl PlaterSession {
    /// Object/instance selection `Fix Model`: every volume of each selected object, sorted and deduplicated.
    pub fn fix_model_objects(
        &mut self,
        objects: &[usize],
        keep_painting: bool,
    ) -> Result<FixModelReport, SliceError> {
        let mut selected = objects.to_vec();
        selected.sort_unstable();
        selected.dedup();
        if selected.is_empty() {
            return Ok(FixModelReport::default());
        }
        for &object in &selected {
            if object >= self.project.objects().len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no object {object}"
                )));
            }
        }
        let fixed = self
            .project
            .fix_model_selection(FixSelection::Objects(&selected), keep_painting)?;
        self.finish_fix_model(fixed)
    }

    /// Part/volume selection `Fix Model`: only the selected volumes of one object.
    pub fn fix_model_volumes(
        &mut self,
        object: usize,
        volumes: &[usize],
        keep_painting: bool,
    ) -> Result<FixModelReport, SliceError> {
        let Some(source) = self.project.objects().get(object) else {
            return Err(SliceError::InvalidInput(format!(
                "there is no object {object}"
            )));
        };
        let mut selected = Vec::with_capacity(volumes.len());
        for &volume in volumes {
            if volume >= source.volumes().len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no volume {volume} of object {object}"
                )));
            }
            if !selected.contains(&volume) {
                selected.push(volume);
            }
        }
        if selected.is_empty() {
            return Ok(FixModelReport::default());
        }
        let fixed = self.project.fix_model_selection(
            FixSelection::Volumes {
                object,
                volumes: &selected,
            },
            keep_painting,
        )?;
        self.finish_fix_model(fixed)
    }

    /// `Fix All` on the current plate or `Fix All Plates` over the whole model.
    pub fn fix_all_models(
        &mut self,
        all_plates: bool,
        keep_painting: bool,
    ) -> Result<FixModelReport, SliceError> {
        let objects: Vec<usize> = if all_plates {
            (0..self.project.objects().len()).collect()
        } else {
            let mut lists: Vec<usize> = self
                .plates()
                .get(self.current_plate)
                .map(|plate| plate.instances.iter().map(|&(object, _)| object).collect())
                .unwrap_or_default();
            lists.sort_unstable();
            lists.dedup();
            lists
        };
        self.fix_model_objects(&objects, keep_painting)
    }

    fn finish_fix_model(&mut self, fixed: ProjectFix) -> Result<FixModelReport, crate::SliceError> {
        let mut report = FixModelReport {
            painting_removed: fixed.painting_removed,
            ..FixModelReport::default()
        };
        for target in fixed.targets {
            if let Some(reason) = target.error {
                report.failed.push(FixModelFailure {
                    model: target.name,
                    reason,
                });
            } else if target.modified {
                report.repaired.push(target.name);
            } else {
                report.unchanged += 1;
            }
        }
        for object in fixed.modified_objects {
            if !report.modified_objects.contains(&object) {
                report.modified_objects.push(object);
            }
        }
        for &object in &report.modified_objects {
            let id = self.project.objects()[object].id();
            if !self.split_objects.contains(&id) {
                self.split_objects.push(id);
            }
            if !self.project.objects()[object].instances().is_empty() {
                self.notify_instance_update((object, 0), false)?;
            }
        }
        Ok(report)
    }
}
