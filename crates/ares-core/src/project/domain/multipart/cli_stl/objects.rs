use super::super::{ProjectInstance, ProjectObject, ProjectVolume, stl_object};
use super::{CliModel, Prepared};
use crate::{OrcaInt, SliceError, project::domain::ImportedStl};

impl CliModel {
    /// `OrcaSlicer.cpp:1969-1978`: positional models are grounded at load,
    /// before CLI transforms run. OBJ/DRC already use `on_bed_transform`;
    /// AMF/plain objects carry raw load transforms.
    pub fn ensure_on_bed(&mut self) {
        match self {
            Self::Amf(objects, _, _) => {
                for object in objects {
                    crate::project::domain::placement::ground_object(object);
                }
            }
            Self::Plain(project, _) => {
                for object in &mut project.objects {
                    crate::project::domain::placement::ground_object(object);
                }
            }
            Self::Prepared(prepared) => {
                for object in &mut prepared.objects {
                    crate::project::domain::placement::ground_object(object);
                }
            }
            _ => {}
        }
    }

    pub fn convert_cli_units(&mut self) {
        match self {
            Self::Stl(_) => {}
            Self::Obj(volume, _) | Self::Drc(volume, _) => {
                let mut object =
                    mesh_object((**volume).clone(), volume.on_bed_transform(), true, true);
                crate::project::domain::cli_transform::convert_cli_objects_units(
                    std::slice::from_mut(&mut object),
                );
                **volume = object.volumes.pop().expect("single volume object");
            }
            Self::Amf(objects, _, _) => {
                crate::project::domain::cli_transform::convert_cli_objects_units(objects);
            }
            Self::Plain(project, _) => {
                crate::project::domain::cli_transform::convert_cli_objects_units(
                    &mut project.objects,
                );
            }
            Self::Prepared(prepared) => {
                crate::project::domain::cli_transform::convert_cli_objects_units(
                    &mut prepared.objects,
                );
            }
            Self::Saved(project) => project.convert_cli_saved_units(),
        }
    }

    /// `ModelObject::print_info` of each object, in this model's object order.
    pub fn object_infos(&self, filename: &str) -> Result<Vec<String>, SliceError> {
        let objects = match self {
            Self::Saved(project) | Self::Plain(project, _) => project.objects(),
            Self::Amf(objects, _, _) | Self::Prepared(Prepared { objects, .. }) => objects,
            Self::Stl(stl) => {
                return Ok(vec![
                    stl.print_info_text()?;
                    usize::from(stl.cli_clone_count)
                ]);
            }
            Self::Obj(volume, _) | Self::Drc(volume, _) => {
                let object = mesh_object(
                    volume.as_ref().clone(),
                    volume.on_bed_transform(),
                    true,
                    true,
                );
                return Ok(vec![object.print_info_for_source(filename)?]);
            }
        };
        objects
            .iter()
            .map(|object| object.print_info_for_source(filename))
            .collect()
    }

    /// `OrcaSlicer.cpp:1925-1980`: clones follow the file's own objects, then every object
    /// takes the filament slot given for this file.
    pub fn with_cli_objects(self, slot: Option<i32>, count: u16) -> Self {
        let model = if count > 1 { self.cloned(count) } else { self };
        model.with_cli_filament_slot(slot)
    }

    fn cloned(self, count: u16) -> Self {
        let plates = self.plain_plates();
        let import_extra_ids = self.import_extra_ids();
        let mut objects = Vec::new();
        self.append(&mut objects);
        let read = objects.len();
        let clones: Vec<_> = objects
            .iter()
            .flat_map(|object| named_clones(object, count))
            .collect();
        for object in &mut objects {
            object.name.push_str("_1");
        }
        objects.extend(clones);
        Self::Prepared(Prepared {
            clones: (objects.len() - read) as u32,
            import_extra_ids,
            objects,
            slot: None,
            plates,
        })
    }

    pub(in super::super) fn cli_clones(&self) -> u32 {
        match self {
            Self::Stl(stl) => u32::from(stl.cli_clone_count - 1),
            Self::Prepared(prepared) => prepared.clones,
            _ => 0,
        }
    }

    pub(in super::super) fn append(self, objects: &mut Vec<ProjectObject>) {
        match self {
            Self::Stl(model) => append_stl(*model, objects),
            Self::Amf(mut model, _, slot) => {
                set_cli_filament_slot(&mut model, slot);
                for object in &mut model {
                    object.ensure_on_bed();
                }
                objects.extend(model);
            }
            Self::Plain(project, slot) => {
                let mut model = project.objects;
                set_cli_filament_slot(&mut model, slot);
                objects.extend(model);
            }
            Self::Prepared(prepared) => {
                let mut model = prepared.objects;
                set_cli_filament_slot(&mut model, prepared.slot);
                objects.extend(model);
            }
            Self::Saved(_) => unreachable!("saved project must be first"),
            Self::Obj(volume, slot) | Self::Drc(volume, slot) => {
                let transform = volume.on_bed_transform();
                let mut object = mesh_object(*volume, transform, true, true);
                object.region_overrides.extruder = slot;
                objects.push(object);
            }
        }
    }
}

fn append_stl(mut model: ImportedStl, objects: &mut Vec<ProjectObject>) {
    let transform = model.ground_transform();
    let count = usize::from(model.cli_clone_count);
    let primary_printable = model.instance_printable;
    let primary_auto_drop = model.instance_auto_drop;
    let extras: Vec<_> = model
        .extra_instance_transforms()
        .iter()
        .enumerate()
        .map(|(index, &transform)| {
            (
                transform,
                model.extra_instance_printable[index],
                model.extra_instance_auto_drop[index],
            )
        })
        .collect();
    let filament_slot = model.cli_filament_slot;
    if let Some(offset) = model.cli_source_offset() {
        model.volume.source_provenance.offset = offset.map(|value| Some(f64::from(value)));
    }
    for (copy, volume) in std::iter::repeat_n(model.volume, count).enumerate() {
        let mut object = mesh_object(volume, transform, primary_printable, primary_auto_drop);
        for &(extra, printable, auto_drop) in &extras {
            object
                .instances
                .push(ProjectInstance::new([1, 0, 0], printable, auto_drop, extra));
        }
        object.region_overrides.extruder = filament_slot;
        if count > 1 {
            object.name = format!("{}_{}", object.name, copy + 1);
        }
        objects.push(object);
    }
}

fn set_cli_filament_slot(objects: &mut [ProjectObject], slot: Option<OrcaInt>) {
    let Some(slot) = slot else {
        return;
    };
    for object in objects {
        object.region_overrides.extruder = Some(slot);
    }
}

fn mesh_object(
    volume: ProjectVolume,
    transform: crate::Transform3d,
    printable: bool,
    auto_drop: bool,
) -> ProjectObject {
    let name = volume.name.clone();
    let mut object = stl_object(&name, 0, volume);
    object.instances.push(ProjectInstance::new(
        [1, 0, 0],
        printable,
        auto_drop,
        transform,
    ));
    object
}

fn named_clones(object: &ProjectObject, count: u16) -> impl Iterator<Item = ProjectObject> {
    (2..=count).map(move |copy| {
        let mut clone = object.clone();
        clone.name = format!("{}_{copy}", object.name);
        clone
    })
}
