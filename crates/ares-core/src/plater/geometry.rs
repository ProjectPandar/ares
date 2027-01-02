//! One add path into the open plater for 3MF geometry (`LoadModel` only),
//! STEP and several model files (`Plater.cpp:18977-19043, 9923-10510`).

use std::collections::BTreeSet;

use crate::project::LoadedModelFile;
use crate::project::model_file::{
    ModelFileDecisions, ModelFileFormat, ModelTooLarge, center_raw_volumes, measure_too_large,
    merge_multipart, prepare_raw, scale_object_mesh,
};
use crate::{Point3d, Project, ProjectInstance, ProjectObject, SliceError, Transform3d};

use super::{PlaterSession, clipboard_grid};

struct PreparedBatch {
    objects: Vec<ProjectObject>,
    new_flags: Vec<bool>,
    questions: Vec<ModelTooLarge>,
    auto_drop: bool,
    keep_relative: bool,
}

/// Objects prepared with the unit/multi-part answers and merge/auto-drop, plus
/// the `Object too large` questions for exactly these final objects.
pub struct PreparedGeometry {
    batches: Vec<PreparedBatch>,
    questions: Vec<ModelTooLarge>,
}

impl PreparedGeometry {
    /// Questions in `load_model_objects` order; each answer is one yes/no.
    pub fn questions(&self) -> &[ModelTooLarge] {
        &self.questions
    }
}

impl PlaterSession {
    /// Prepares one geometry file; its questions must be answered before add.
    pub fn prepare_geometry_file(
        &self,
        loaded: LoadedModelFile,
        decisions: ModelFileDecisions,
        auto_drop: bool,
    ) -> Result<PreparedGeometry, SliceError> {
        self.prepare_geometry_files(vec![(loaded, decisions)], false, auto_drop)
    }

    /// Step (a): `load_files` preparation after the unit/multi-part answers and
    /// the multi-file merge/auto-drop choice, producing final objects and the
    /// size questions they raise on the current bed.
    pub fn prepare_geometry_files(
        &self,
        files: Vec<(LoadedModelFile, ModelFileDecisions)>,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<PreparedGeometry, SliceError> {
        if files.is_empty() {
            return Ok(PreparedGeometry {
                batches: Vec::new(),
                questions: Vec::new(),
            });
        }
        // `load_files` sets `one_by_one` when a 3MF is present (`Plater.cpp:9008-9015`):
        // each file is its own load, and merge/auto-drop have no meaning there.
        if files.len() > 1
            && files
                .iter()
                .any(|(file, _)| file.info().format == ModelFileFormat::ThreeMf)
        {
            let mut batches = Vec::new();
            let mut questions = Vec::new();
            for (loaded, decisions) in files {
                let batch = self.prepare_batch(vec![(loaded, decisions)], false, true)?;
                questions.extend(batch.questions.iter().cloned());
                batches.push(batch);
            }
            return Ok(PreparedGeometry { batches, questions });
        }
        let batch = self.prepare_batch(files, merge_files, auto_drop)?;
        let questions = batch.questions.clone();
        Ok(PreparedGeometry {
            batches: vec![batch],
            questions,
        })
    }

    fn prepare_batch(
        &self,
        files: Vec<(LoadedModelFile, ModelFileDecisions)>,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<PreparedBatch, SliceError> {
        let build_volume = clipboard_grid::build_volume(self);
        let center = clipboard_grid::center(&build_volume);
        let bed_size = [
            build_volume.1[0] - build_volume.0[0],
            build_volume.1[1] - build_volume.0[1],
        ];
        let preferred = self
            .project
            .settings()
            .printer
            .remaining
            .preferred_orientation
            .0;
        let keep_relative = files.len() > 1 && !merge_files && !auto_drop;
        let merge = files.len() > 1 && (merge_files || keep_relative);
        let prepared: Vec<Vec<ProjectObject>> = files
            .into_iter()
            .map(|(loaded, decisions)| {
                prepare_geometry_file(loaded, decisions, preferred, [center[0], center[1]])
            })
            .collect();
        let mut objects = assemble_files(prepared, merge);
        let new_flags = add_missing_instances(&mut objects);
        let project = Project::from_stl_objects("combined", objects);
        let questions = measure_too_large(&project, bed_size);
        Ok(PreparedBatch {
            objects: project.into_objects(),
            new_flags,
            questions,
            auto_drop,
            keep_relative,
        })
    }

    /// Step (b): append the prepared objects with one answer per
    /// `PreparedGeometry::questions()` entry. A wrong count is a caller error.
    pub fn add_geometry_files(
        &mut self,
        prepared: PreparedGeometry,
        answers: Vec<bool>,
    ) -> Result<Vec<usize>, SliceError> {
        let expected = prepared.questions.len();
        if answers.len() != expected {
            return Err(SliceError::InvalidInput(format!(
                "Object too large answers: expected {expected}, got {}",
                answers.len()
            )));
        }
        let mut answer_index = 0;
        let mut added = Vec::new();
        for batch in prepared.batches {
            let count = batch.questions.len();
            let batch_answers = answers[answer_index..answer_index + count].to_vec();
            answer_index += count;
            added.extend(self.add_geometry_batch(batch, batch_answers)?);
        }
        Ok(added)
    }

    pub(crate) fn add_geometry_without_questions(
        &mut self,
        prepared: PreparedGeometry,
    ) -> Result<Vec<usize>, SliceError> {
        self.clear_calibration();
        if !prepared.questions().is_empty() {
            return Err(SliceError::InvalidInput(
                "Object too large questions require answers".to_owned(),
            ));
        }
        self.add_geometry_files(prepared, Vec::new())
    }

    fn add_geometry_batch(
        &mut self,
        batch: PreparedBatch,
        answers: Vec<bool>,
    ) -> Result<Vec<usize>, SliceError> {
        let PreparedBatch {
            objects,
            new_flags,
            questions,
            auto_drop,
            keep_relative,
        } = batch;
        self.clear_calibration();
        let build_volume = clipboard_grid::build_volume(self);
        let center = clipboard_grid::center(&build_volume);
        let plate_empty = self
            .plates
            .plates
            .get(self.current_plate)
            .is_none_or(|plate| plate.instances.is_empty());
        let start = self.project.objects().len();
        let mut next_label = self.next_identify_id();
        let added_instances =
            self.project
                .append_finished_model_objects(objects, auto_drop, &mut next_label);
        let object_count = new_flags.len();
        let added_objects: Vec<usize> = (start..start + object_count).collect();
        for (entry, answer) in questions.into_iter().zip(answers) {
            self.apply_too_large_entry(start + entry.object, entry, answer);
        }
        self.settle_added_objects(&added_objects, auto_drop);
        self.initialize_assemble();

        let new_instances: Vec<(usize, usize)> = new_flags
            .iter()
            .enumerate()
            .filter(|&(_, &new)| new)
            .map(|(index, _)| (start + index, 0))
            .collect();
        self.place_new_instances(&new_instances, plate_empty, &build_volume, center);
        for (object, instance) in added_instances {
            self.notify_instance_update((object, instance), instance == 0);
        }
        if keep_relative {
            return self.split_kept_relative(added_objects);
        }
        Ok(added_objects)
    }

    pub(super) fn apply_too_large_entry(
        &mut self,
        object: usize,
        entry: ModelTooLarge,
        answer: bool,
    ) {
        if entry.scale_mesh {
            scale_object_mesh(&mut self.project, object, (1.0 / entry.ratio) as f32);
            return;
        }
        if !answer {
            return;
        }
        let transform = self.project.objects()[object].instances()[entry.instance].transform();
        let scaled = super::transformation::scale_volume(transform, 1.0 / entry.ratio);
        self.project
            .set_instance_transform(object, entry.instance, scaled);
    }

    fn settle_added_objects(&mut self, added_objects: &[usize], auto_drop: bool) {
        for &object in added_objects {
            if auto_drop {
                self.lower_added_object(object);
            } else {
                self.lift_added_object(object);
            }
        }
    }

    fn lower_added_object(&mut self, object: usize) {
        let all_auto = self.project.objects()[object]
            .instances()
            .iter()
            .all(|instance| instance.auto_drop());
        if all_auto {
            self.project.ensure_objects_on_bed(&[object]);
        }
    }

    fn lift_added_object(&mut self, object: usize) {
        self.project.set_object_auto_drop(object, false);
        let min_z = (0..self.project.objects()[object].instances().len())
            .map(|instance| self.project.instance_bounding_box(object, instance).0[2])
            .fold(f64::INFINITY, f64::min);
        if min_z >= 0.0 {
            return;
        }
        let shift = -min_z;
        for instance in 0..self.project.objects()[object].instances().len() {
            let transform = self.project.objects()[object].instances()[instance].transform();
            self.project.set_instance_transform(
                object,
                instance,
                transform.pretranslated(Point3d::new(0.0, 0.0, shift)),
            );
        }
    }

    fn initialize_assemble(&mut self) {
        let assemble: Vec<(usize, usize, Transform3d)> = self
            .project
            .objects()
            .iter()
            .enumerate()
            .flat_map(|(object, item)| {
                item.instances()
                    .iter()
                    .enumerate()
                    .filter_map(move |(instance, placed)| {
                        placed.assemble().is_none().then_some((
                            object,
                            instance,
                            placed.transform(),
                        ))
                    })
            })
            .collect();
        for (object, instance, transform) in assemble {
            self.project
                .set_instance_assemble(object, instance, transform);
        }
    }

    fn place_new_instances(
        &mut self,
        new_instances: &[(usize, usize)],
        plate_empty: bool,
        build_volume: &crate::project::plate_bounds::BoundingBox,
        center: [f64; 3],
    ) {
        for &(object, instance) in new_instances {
            let transform = self.project.objects()[object].instances()[instance].transform();
            let z = transform.to_column_major()[14];
            let (x, y) = if plate_empty {
                (center[0], center[1])
            } else {
                let cell = clipboard_grid::nearest_empty_cell(
                    self,
                    build_volume,
                    [center[0] as f32, center[1] as f32],
                    [10.0, 10.0],
                );
                (f64::from(cell[0]), f64::from(cell[1]))
            };
            let placement = transform
                .without_translation()
                .pretranslated(Point3d::new(x, y, z));
            self.project
                .set_instance_transform(object, instance, placement);
        }
    }

    fn split_kept_relative(&mut self, added_objects: Vec<usize>) -> Result<Vec<usize>, SliceError> {
        let Some(&object) = added_objects.first() else {
            return Ok(added_objects);
        };
        if self.project.objects()[object].volumes().len() <= 1 {
            return Ok(added_objects);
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
}

fn prepare_geometry_file(
    loaded: LoadedModelFile,
    decisions: ModelFileDecisions,
    preferred: f64,
    center: [f64; 2],
) -> Vec<ProjectObject> {
    let info = loaded.info().clone();
    let format = info.format;
    let mut project = prepare_raw(loaded.project, &info, decisions, preferred);
    if format == ModelFileFormat::ThreeMf {
        project.ensure_import_objects_on_bed();
        project.center_instances_around_point(center);
    } else {
        if !info.must_not_center {
            for object in &mut project.objects {
                center_raw_volumes(&mut object.volumes);
            }
        }
        project.ensure_import_objects_on_bed();
    }
    project.into_objects()
}

fn assemble_files(prepared: Vec<Vec<ProjectObject>>, merge: bool) -> Vec<ProjectObject> {
    let mut objects = Vec::new();
    for batch in prepared {
        objects.extend(batch);
    }
    if !merge {
        return objects;
    }
    let mut combined = Project::from_stl_objects("combined", objects);
    merge_multipart(&mut combined);
    combined.into_objects()
}

fn add_missing_instances(objects: &mut [ProjectObject]) -> Vec<bool> {
    objects
        .iter_mut()
        .map(|object| {
            let no_instances = object.instances.is_empty();
            if no_instances {
                center_raw_volumes(&mut object.volumes);
                let instance = ProjectInstance::new([0, 0, 0], true, true, Transform3d::IDENTITY);
                object.instances.push(instance.clone());
                object.import_instances.push(instance);
            }
            no_instances
        })
        .collect()
}
