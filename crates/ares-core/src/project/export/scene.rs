use std::{borrow::Cow, collections::BTreeMap};

use crate::project::cut_information;
use crate::project::model_settings::{Metadata, PartSettings};
use crate::project::plate_custom_gcodes::{CustomGCodeInfo, save::TickGCodes};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{PlatePictures, Point3d, Project, SliceError};

use super::{
    MeshResources, ObjectEntry, geometry, invalid, project_settings, saved_assets::PlateImages,
    write_package_with, xml,
};

mod plates;

#[derive(Clone, Copy)]
struct SceneInstance {
    object: usize,
    ordinal: usize,
    identify: u32,
}

struct ScenePlate<'a> {
    id: u32,
    metadata: Cow<'a, [Metadata]>,
    instances: Vec<SceneInstance>,
}

pub(super) struct SceneLayout<'a> {
    plates: Vec<ScenePlate<'a>>,
    objects: &'a [crate::ProjectObject],
    /// `Model::plates_custom_gcodes` and the config strings their `gcode`
    /// attribute takes (`bbs_3mf.cpp:9079-9132`).
    custom_gcodes: &'a BTreeMap<i32, CustomGCodeInfo>,
    tick_gcodes: TickGCodes<'a>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectExportMode {
    Project,
    Generic,
}

/// What a session adds to the project it writes.
pub(crate) struct ProjectExtras<'a> {
    pub(crate) mode: ProjectExportMode,
    pub(crate) pictures: Option<&'a PlatePictures>,
    /// Auxiliary archive files carried from the opened project.
    pub(crate) auxiliary: &'a [(String, Vec<u8>)],
    /// `PresetBundle::get_current_project_embedded_presets`.
    pub(crate) presets: &'a [crate::project::ProjectPreset],
    /// `MinimalPublished`: metadata map written in place of the project's own,
    /// omitting project settings, embedded presets and slicer tags.
    pub(crate) minimal_published: Option<&'a std::collections::BTreeMap<String, String>>,
}

/// Writes an unsliced project from the model and project options already in memory.
pub fn export_project_3mf(project: &Project) -> Result<Vec<u8>, SliceError> {
    write(
        project,
        &project.documents().project_settings_raw,
        None,
        ProjectExtras {
            mode: ProjectExportMode::Project,
            pictures: None,
            auxiliary: &[],
            presets: &project.documents().project_presets,
            minimal_published: None,
        },
    )
}

pub(crate) fn write(
    project: &Project,
    raw: &ProjectSettingsRaw,
    plates: Option<&[crate::PlaterPlate]>,
    extras: ProjectExtras<'_>,
) -> Result<Vec<u8>, SliceError> {
    let generic = extras.mode == ProjectExportMode::Generic;
    let docs = &project.documents().model_settings;
    let objects = project
        .objects()
        .iter()
        .enumerate()
        .map(|(index, object)| {
            if !generic && object.name().contains(['/', '\0']) {
                return Err(invalid("object name cannot be used as a 3MF member name"));
            }
            let settings = docs
                .objects
                .iter()
                .find(|settings| settings.id == object.id());
            let mut metadata = Vec::new();
            if !object.module().is_empty() {
                metadata.push(field("module", object.module()));
            }
            metadata.extend(
                project
                    .object_metadata(index)
                    .into_iter()
                    .filter(|item| !matches!(item.key.as_str(), "enable_support" | "extruder")),
            );
            if let Some(enabled) = object.object_overrides().enable_support {
                metadata.push(field("enable_support", u8::from(enabled.0).to_string()));
            }
            if let Some(extruder) = object.region_overrides().extruder {
                metadata.push(field("extruder", extruder.0.to_string()));
            }
            let cut_shift = object
                .multi_groove
                .then(|| geometry::cut_mesh_center_shift(object))
                .flatten()
                .unwrap_or(0.0);
            let parts = object
                .volumes()
                .iter()
                .map(|volume| {
                    let settings = settings.and_then(|settings| {
                        settings.parts.iter().find(|part| part.id == volume.id())
                    });
                    let mut part = geometry::model_part(volume);
                    if generic {
                        let live = part.transform;
                        part.matrix = live.then(volume.source_transform());
                        part.apply_loaded_source(&volume.source_provenance);
                    }
                    if let Some(settings) = settings {
                        retain_part_settings(&mut part, volume, settings, !generic);
                    } else if !generic {
                        part.apply_loaded_source(&volume.source_provenance);
                        part.strip_source_directory();
                    } else {
                        part.strip_source_directory();
                    }
                    part.metadata
                        .extend(geometry::volume_config_metadata(volume)?);
                    if object.multi_groove {
                        part.mesh.use_f32_vertices = true;
                    }
                    if cut_shift != 0.0 {
                        shift_mesh_z(&mut part.mesh, cut_shift);
                    }
                    Ok(part)
                })
                .collect::<Result<Vec<_>, SliceError>>()?;
            Ok(geometry::Object {
                name: object.name().to_owned(),
                backup_id: None,
                backup_id_floor: 0,
                creation_order: 0,
                instances: object
                    .instances()
                    .iter()
                    .map(|instance| geometry::Instance {
                        transform: instance
                            .transform()
                            .pretranslated(Point3d::new(0.0, 0.0, cut_shift)),
                        printable: instance.printable(),
                        assemble: instance.assemble(),
                    })
                    .collect(),
                parts,
                metadata,
                auto_drop: object
                    .instances()
                    .iter()
                    .all(crate::ProjectInstance::auto_drop),
            })
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
    let scene = SceneLayout::new(project, plates, raw);
    let settings = if extras.minimal_published.is_some() {
        Vec::new()
    } else {
        project_settings::write_secure(raw)?
    };
    let loaded_metadata = extras
        .minimal_published
        .unwrap_or(&project.documents().model_metadata);
    let previews = extras
        .pictures
        .map(|pictures| PlateImages::from_pictures(pictures, None))
        .transpose()?;
    write_package_with(
        &objects,
        (settings, &[]),
        None,
        (
            loaded_metadata,
            Vec::new(),
            previews,
            extras.auxiliary,
            crate::project::layer_height_profiles::stored_members(project.objects())?,
            if generic {
                None
            } else {
                MeshResources::for_project(project, true)
            },
            None,
            None,
            extras.presets.to_vec(),
            scene.cut_information()?,
        ),
        (
            Some(&scene),
            false,
            !generic,
            extras.minimal_published.is_some(),
        ),
    )
}

fn shift_mesh_z(mesh: &mut geometry::Mesh, shift: f64) {
    for vertex in &mut mesh.vertices {
        vertex[2] -= shift as f32;
    }
}

fn retain_part_settings(
    part: &mut geometry::Part,
    volume: &crate::ProjectVolume,
    settings: &PartSettings,
    loaded_source: bool,
) {
    if loaded_source {
        part.apply_loaded_source(&settings.source_provenance);
    }
    part.strip_source_directory();
    part.mesh_stat = if volume.mesh_stat_reset() {
        Some(volume.mesh().repair_statistics().clone())
    } else {
        settings.mesh_stat.clone()
    };
}

/// A project config string as `DynamicPrintConfig::opt_string` reads it; a key
/// the project does not carry reads as empty.
pub(super) fn text<'a>(raw: &'a ProjectSettingsRaw, key: &str) -> &'a str {
    match raw.get(key) {
        Some(RawConfigValue::Text(value)) => value,
        _ => "",
    }
}

fn field(key: &str, value: impl Into<String>) -> Metadata {
    Metadata {
        key: key.into(),
        value: value.into(),
    }
}

impl<'a> SceneLayout<'a> {
    fn new(
        project: &'a Project,
        plater_plates: Option<&[crate::PlaterPlate]>,
        raw: &'a ProjectSettingsRaw,
    ) -> Self {
        let docs = &project.documents().model_settings;
        let mut instances = BTreeMap::new();
        for (object, entry) in project.objects().iter().enumerate() {
            for (ordinal, instance) in entry.instances().iter().enumerate() {
                instances.insert(
                    (entry.id(), instance.instance_id()),
                    SceneInstance {
                        object,
                        ordinal,
                        identify: instance.identify_id(),
                    },
                );
            }
        }
        let metadata = |source: Option<usize>| {
            source
                .and_then(|index| docs.plates.get(index))
                .map_or(&[][..], |settings| &settings.metadata)
        };
        let plates = if let Some(plates) = plater_plates {
            plates
                .iter()
                .enumerate()
                .map(|(index, plate)| ScenePlate {
                    id: index as u32 + 1,
                    metadata: edited_metadata(metadata(plate.source), plate),
                    instances: plate
                        .instances
                        .iter()
                        .filter_map(|&(object, ordinal)| {
                            let object = &project.objects()[object];
                            let item = object.instances().get(ordinal)?;
                            instances.get(&(object.id(), item.instance_id())).copied()
                        })
                        .collect(),
                })
                .collect()
        } else if project.plates().is_empty() {
            vec![ScenePlate {
                id: 1,
                metadata: Cow::Borrowed(&[]),
                instances: instances.values().copied().collect(),
            }]
        } else {
            project
                .plates()
                .iter()
                .enumerate()
                .map(|(index, plate)| ScenePlate {
                    id: plate.id(),
                    metadata: Cow::Borrowed(
                        docs.plates
                            .get(index)
                            .map_or(&[], |settings| &settings.metadata),
                    ),
                    instances: plate
                        .instances()
                        .iter()
                        .filter_map(|&[object, instance, _]| {
                            instances.get(&(object, instance)).copied()
                        })
                        .collect(),
                })
                .collect()
        };
        Self {
            plates,
            objects: project.objects(),
            custom_gcodes: &project.plates_custom_gcodes,
            tick_gcodes: TickGCodes {
                pause: text(raw, "machine_pause_gcode"),
                template: text(raw, "template_custom_gcode"),
            },
        }
    }

    pub(super) fn cut_information(&self) -> Result<Option<(String, Vec<u8>)>, SliceError> {
        cut_information::write(self.objects)
    }

    /// `_add_custom_gcode_per_print_z_file_to_archive` over the project the
    /// GUI saves, whose `config` is the composed config written beside it.
    pub(super) fn custom_gcodes(&self) -> Option<(String, Vec<u8>)> {
        crate::project::plate_custom_gcodes::save::write(self.custom_gcodes, &self.tick_gcodes)
    }

    pub(super) fn filament_sequence(&self) -> Vec<u8> {
        let entries: BTreeMap<_, _> = self.plates.iter().enumerate().map(|(index, _)| (
            format!("plate_{}", index + 1),
            serde_json::json!({ "nozzle_sequence": [], "optimal_assignment": [], "sequence": [] }),
        )).collect();
        serde_json::to_vec(&entries).expect("serializing an empty filament sequence")
    }
}

/// A plater plate's keys: its dialogs' filament grouping and filament sequences over the source
/// plate's (`bbs_3mf.cpp:8465-8491`, `:8521-8544`).
fn edited_metadata<'a>(source: &'a [Metadata], plate: &crate::PlaterPlate) -> Cow<'a, [Metadata]> {
    let mut owned = source.to_vec();
    if let Some(item) = owned.iter_mut().rfind(|item| item.key == "plater_name") {
        item.value.clone_from(&plate.name);
    } else if !plate.name.is_empty() {
        owned.push(field("plater_name", plate.name.clone()));
    }
    if let Some(grouping) = &plate.grouping {
        grouping.apply(&mut owned);
    }
    if let Some(sequences) = &plate.sequences {
        sequences.apply(&mut owned);
    }
    crate::project::plate_config::write_plate_spiral_mode(&mut owned, plate.spiral_mode);
    crate::project::plate_config::write_plate_locked(&mut owned, plate.locked);
    Cow::Owned(owned)
}
