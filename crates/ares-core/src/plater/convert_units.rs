//! Object menu Transform ▸ Convert units (`Plater::convert_unit`, `Plater.cpp:19499-19529`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::ConversionType;
use crate::project::ModelTooLarge;
use crate::project::model_file::measure_too_large;

impl PlaterSession {
    /// The `Object too large` questions `load_model_objects` (`Plater.cpp:10380-10413`) asks
    /// after the conversion, computed on a copy without changing the session.
    pub fn convert_unit_questions(
        &self,
        objects: &[usize],
        volumes: &[usize],
        conversion: ConversionType,
    ) -> Result<Vec<ModelTooLarge>, SliceError> {
        let mut copy = self.project.clone();
        let new_indices = copy.convert_units(objects, volumes, conversion)?;
        if new_indices.is_empty() {
            return Ok(Vec::new());
        }
        let bed_size = bed_size(self);
        Ok(measure_too_large(&copy, bed_size)
            .into_iter()
            .filter(|question| new_indices.contains(&question.object))
            .collect())
    }

    /// Converts the selected objects (all their volumes) or the selected volume indexes, moves
    /// the converted objects to the end of the list and applies one answer per `Object too
    /// large` question. The loaded object is grounded like `load_model_objects`.
    pub fn convert_units(
        &mut self,
        objects: &[usize],
        volumes: &[usize],
        conversion: ConversionType,
        answers: &[bool],
    ) -> Result<bool, SliceError> {
        let mut selected = objects.to_vec();
        selected.sort_unstable();
        selected.dedup();
        let old_count = self.project.objects().len();
        let mapping: Vec<usize> = {
            let kept = (0..old_count)
                .filter(|index| selected.binary_search(index).is_err())
                .count();
            let mut kept_index = 0;
            let mut moved_index = kept;
            (0..old_count)
                .map(|index| {
                    if selected.binary_search(&index).is_ok() {
                        let value = moved_index;
                        moved_index += 1;
                        value
                    } else {
                        let value = kept_index;
                        kept_index += 1;
                        value
                    }
                })
                .collect()
        };
        let new_indices = self.project.convert_units(&selected, volumes, conversion)?;
        if new_indices.is_empty() {
            return Ok(false);
        }
        self.plates.reindex_objects(&mapping);
        let bed_size = bed_size(self);
        let questions: Vec<ModelTooLarge> = measure_too_large(&self.project, bed_size)
            .into_iter()
            .filter(|question| new_indices.contains(&question.object))
            .collect();
        if answers.len() != questions.len() {
            return Err(SliceError::InvalidInput(format!(
                "Object too large answers: expected {}, got {}",
                questions.len(),
                answers.len()
            )));
        }
        for (entry, &answer) in questions.into_iter().zip(answers) {
            self.apply_too_large_entry(entry.object, entry, answer);
        }
        for &object in &new_indices {
            self.project.ensure_object_on_bed(object);
            self.finish_object_edit(object);
        }
        Ok(true)
    }
}

fn bed_size(session: &PlaterSession) -> [f64; 2] {
    let (min, max) = super::clipboard_grid::build_volume(session);
    [max[0] - min[0], max[1] - min[1]]
}
