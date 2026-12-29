//! One add path into the open plater for 3MF geometry (`LoadModel` only),
//! STEP and several model files (`Plater.cpp:18977-19043, 9923-10510`).

use std::collections::BTreeSet;

use crate::project::LoadedModelFile;
use crate::project::model_file::{
    GeometryDecisions, ModelFileFormat, ModelTooLarge, center_raw_volumes, measure_too_large,
    merge_multipart, prepare_raw, scale_object_mesh,
};
use crate::{Point3d, Project, ProjectInstance, ProjectObject, SliceError, Transform3d};

use super::{PlaterSession, clipboard_grid};

struct PreparedFile {
    objects: Vec<ProjectObject>,
    too_large: Vec<ModelTooLarge>,
    answers: Vec<bool>,
}

type TooLargeMapping = (usize, Vec<ModelTooLarge>, Vec<bool>);

impl PlaterSession {
    /// Adds one already-read geometry file to the open plater and returns the
    /// new object indices.
    pub fn add_geometry_file(
        &mut self,
        loaded: LoadedModelFile,
        decisions: GeometryDecisions,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        self.add_geometry_files(vec![(loaded, decisions)], false, auto_drop)
    }

    /// Adds geometry files to the open plater: `LoadModel`-only 3MF geometry,
    /// STEP and named model files. Current settings, presets, plates and the
    /// current plate stay; new objects get fresh ids and are placed on the
    /// current plate. `merge_files`/`auto_drop` follow the multi-file question.
    pub fn add_geometry_files(
        &mut self,
        files: Vec<(LoadedModelFile, GeometryDecisions)>,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        // `load_files` sets `one_by_one` when any bundle format is present
        // (`Plater.cpp:9008-9015`): a 3MF batch adds each file separately.
        if files.len() > 1
            && files
                .iter()
                .any(|(file, _)| file.info().format == ModelFileFormat::ThreeMf)
        {
            let mut added = Vec::new();
            for (loaded, decisions) in files {
                added.extend(self.add_geometry_files(
                    vec![(loaded, decisions)],
                    false,
                    auto_drop,
                )?);
            }
            return Ok(added);
        }
        self.add_geometry_batch(files, merge_files, auto_drop)
    }

    fn add_geometry_batch(
        &mut self,
        files: Vec<(LoadedModelFile, GeometryDecisions)>,
        merge_files: bool,
        auto_drop: bool,
    ) -> Result<Vec<usize>, SliceError> {
        let build_volume = clipboard_grid::build_volume(self);
        let center = clipboard_grid::center(&build_volume);
        let bed_size = [
            build_volume.1[0] - build_volume.0[0],
            build_volume.1[1] - build_volume.0[1],
        ];
        let plate_empty = self
            .plates
            .plates
            .get(self.current_plate)
            .is_none_or(|plate| plate.instances.is_empty());
        let preferred = self
            .project
            .settings()
            .printer
            .remaining
            .preferred_orientation
            .0;
        let keep_relative = files.len() > 1 && !merge_files && !auto_drop;
        let merge = files.len() > 1 && (merge_files || keep_relative);
        let prepared: Vec<PreparedFile> = files
            .into_iter()
            .map(|(loaded, decisions)| {
                prepare_geometry_file(loaded, decisions, preferred, [center[0], center[1]])
            })
            .collect();
        let (mut all_objects, mappings) = assemble_files(prepared, merge, bed_size);
        let new_flags = add_missing_instances(&mut all_objects, center);

        let start = self.project.objects().len();
        let mut next_label = self.next_identify_id();
        let added_instances =
            self.project
                .append_finished_model_objects(all_objects, auto_drop, &mut next_label);
        let object_count = new_flags.len();
        let added_objects: Vec<usize> = (start..start + object_count).collect();
        self.apply_too_large(start, mappings);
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

    fn apply_too_large(&mut self, start: usize, mappings: Vec<TooLargeMapping>) {
        for (file_start, too_large, answers) in mappings {
            for (index, entry) in too_large.into_iter().enumerate() {
                let answer = answers.get(index).copied().unwrap_or(false);
                self.apply_too_large_entry(start + file_start + entry.object, entry, answer);
            }
        }
    }

    fn apply_too_large_entry(&mut self, object: usize, entry: ModelTooLarge, answer: bool) {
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
    decisions: GeometryDecisions,
    preferred: f64,
    center: [f64; 2],
) -> PreparedFile {
    let info = loaded.info().clone();
    let format = info.format;
    let mut project = prepare_raw(loaded.project, &info, decisions.model, preferred);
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
    PreparedFile {
        objects: project.into_objects(),
        too_large: info.too_large,
        answers: decisions.scale_too_large,
    }
}

fn assemble_files(
    prepared: Vec<PreparedFile>,
    merge: bool,
    bed_size: [f64; 2],
) -> (Vec<ProjectObject>, Vec<TooLargeMapping>) {
    let mut all_objects = Vec::new();
    let mut mappings = Vec::new();
    if !merge {
        for file in prepared {
            let start = all_objects.len();
            mappings.push((start, file.too_large, file.answers));
            all_objects.extend(file.objects);
        }
        return (all_objects, mappings);
    }
    let mut all_answers = Vec::new();
    for file in prepared {
        all_objects.extend(file.objects);
        all_answers.extend(file.answers);
    }
    let mut combined = Project::from_stl_objects("combined", all_objects);
    merge_multipart(&mut combined);
    let too_large = measure_too_large(&combined, bed_size);
    let answers = if all_answers.len() == too_large.len() {
        all_answers
    } else {
        vec![false; too_large.len()]
    };
    mappings.push((0, too_large, answers));
    (combined.into_objects(), mappings)
}

fn add_missing_instances(objects: &mut [ProjectObject], center: [f64; 3]) -> Vec<bool> {
    objects
        .iter_mut()
        .map(|object| {
            let no_instances = object.instances.is_empty();
            if no_instances {
                center_raw_volumes(&mut object.volumes);
                let instance = ProjectInstance::new(
                    [0, 0, 0],
                    true,
                    true,
                    Transform3d::IDENTITY.pretranslated(Point3d::new(center[0], center[1], 0.0)),
                );
                object.instances.push(instance.clone());
                object.import_instances.push(instance);
            }
            no_instances
        })
        .collect()
}
