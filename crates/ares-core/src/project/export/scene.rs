use std::collections::BTreeMap;

use crate::project::model_settings::{Metadata, PartSettings};
use crate::project::plate_config::own_imex_mode;
use crate::project::plate_custom_gcodes::{CustomGCodeInfo, save::TickGCodes};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{Project, ProjectVolumeType, SliceError};

use super::{ObjectEntry, geometry, invalid, project_settings, write_package, xml};

#[derive(Clone, Copy)]
struct SceneInstance {
    object: usize,
    ordinal: usize,
    identify: u32,
}

struct ScenePlate<'a> {
    id: u32,
    metadata: &'a [Metadata],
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

/// Writes an unsliced project from the model and project options already in memory.
pub fn export_project_3mf(project: &Project) -> Result<Vec<u8>, SliceError> {
    write(project, &project.documents().project_settings_raw, None)
}

pub(crate) fn write(
    project: &Project,
    raw: &ProjectSettingsRaw,
    plates: Option<&[crate::PlaterPlate]>,
) -> Result<Vec<u8>, SliceError> {
    let docs = &project.documents().model_settings;
    let objects = project
        .objects()
        .iter()
        .map(|object| {
            if object.name().contains(['/', '\\', '\0']) {
                return Err(invalid("object name cannot be used as a 3MF member name"));
            }
            if !object.layer_config_ranges().is_empty() {
                return Err(unsupported("layer ranges"));
            }
            if !object.brim_points.is_empty() {
                return Err(unsupported("brim ear points"));
            }
            let settings = docs
                .objects
                .iter()
                .find(|settings| settings.id == object.id());
            let mut metadata = Vec::new();
            if !object.module().is_empty() {
                metadata.push(field("module", object.module()));
            }
            if let Some(settings) = settings {
                metadata.extend(
                    settings
                        .options
                        .iter()
                        .filter(|item| !matches!(item.key.as_str(), "enable_support" | "extruder"))
                        .cloned(),
                );
            }
            if let Some(enabled) = object.object_overrides().enable_support {
                metadata.push(field("enable_support", u8::from(enabled.0).to_string()));
            }
            if let Some(extruder) = object.region_overrides().extruder {
                metadata.push(field("extruder", extruder.0.to_string()));
            }
            let parts = object
                .volumes()
                .iter()
                .map(|volume| {
                    let unsupported_type = match volume.volume_type() {
                        ProjectVolumeType::ModelPart => None,
                        ProjectVolumeType::NegativeVolume => Some("negative volumes"),
                        ProjectVolumeType::ParameterModifier => Some("parameter modifiers"),
                        ProjectVolumeType::SupportEnforcer => Some("support enforcers"),
                        ProjectVolumeType::SupportBlocker => Some("support blockers"),
                    };
                    if let Some(reason) = unsupported_type {
                        return Err(unsupported(reason));
                    }
                    let mesh = volume.mesh();
                    if [
                        &mesh.supported_facets,
                        &mesh.mmu_segmentation_facets,
                        &mesh.fuzzy_skin_facets,
                        &mesh.seam_facets,
                    ]
                    .into_iter()
                    .any(|facets| !facets.mapping.is_empty())
                    {
                        return Err(unsupported("painted facets"));
                    }
                    let settings = settings.and_then(|settings| {
                        settings.parts.iter().find(|part| part.id == volume.id())
                    });
                    let mut part = geometry::model_part(volume, settings);
                    part.source_file = part
                        .source_file
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap()
                        .to_owned();
                    if let Some(settings) = settings {
                        retain_part_settings(&mut part, settings)?;
                    }
                    if let Some(extruder) = volume.region_overrides().extruder {
                        part.metadata
                            .push(field("extruder", extruder.0.to_string()));
                    }
                    Ok(part)
                })
                .collect::<Result<Vec<_>, SliceError>>()?;
            Ok(geometry::Object {
                name: object.name().to_owned(),
                backup_id: None,
                instances: object
                    .instances()
                    .iter()
                    .map(|instance| geometry::Instance {
                        transform: instance.transform(),
                        printable: instance.printable(),
                        assemble: instance.assemble(),
                    })
                    .collect(),
                parts,
                metadata,
                auto_drop: object
                    .instances()
                    .first()
                    .is_none_or(crate::ProjectInstance::auto_drop),
            })
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
    let scene = SceneLayout::new(project, plates, raw);
    let settings = project_settings::write_secure(raw)?;
    write_package(&objects, settings, None, (None, None), Some(&scene))
}

fn retain_part_settings(
    part: &mut geometry::Part,
    settings: &PartSettings,
) -> Result<(), SliceError> {
    if settings.has_parametric_shape {
        return Err(unsupported("text or embossed shapes"));
    }
    part.metadata.extend(
        settings
            .options
            .iter()
            .filter(|item| item.key != "extruder")
            .cloned(),
    );
    part.metadata.extend(
        settings
            .retained_metadata
            .iter()
            .filter(|item| matches!(item.key.as_str(), "source_in_inches" | "source_in_meters"))
            .cloned(),
    );
    part.mesh_stat = settings.mesh_stat.clone();
    Ok(())
}

pub(super) fn unsupported(reason: &str) -> SliceError {
    invalid(format!("Cannot save a project containing {reason}."))
}

/// A project config string as `DynamicPrintConfig::opt_string` reads it; a key
/// the project does not carry reads as empty.
fn text<'a>(raw: &'a ProjectSettingsRaw, key: &str) -> &'a str {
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
        let instances: BTreeMap<_, _> = project
            .objects()
            .iter()
            .enumerate()
            .flat_map(|(object, entry)| {
                entry
                    .instances()
                    .iter()
                    .enumerate()
                    .map(move |(ordinal, instance)| {
                        let identify = instance
                            .saved_identify_id()
                            .filter(|&id| id != 0)
                            .unwrap_or_else(|| instance.labeled_id());
                        (
                            (entry.id(), instance.instance_id()),
                            SceneInstance {
                                object,
                                ordinal,
                                identify,
                            },
                        )
                    })
            })
            .collect();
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
                    metadata: metadata(plate.source),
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
                metadata: &[],
                instances: instances.values().copied().collect(),
            }]
        } else {
            project
                .plates()
                .iter()
                .enumerate()
                .map(|(index, plate)| ScenePlate {
                    id: plate.id(),
                    metadata: docs
                        .plates
                        .get(index)
                        .map_or(&[], |settings| &settings.metadata),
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

    pub(super) fn layer_height_profiles(&self) -> Option<(String, Vec<u8>)> {
        crate::project::layer_height_profiles::write(self.objects)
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

    pub(super) fn write_plates(&self, out: &mut String, objects: &[ObjectEntry<'_>]) {
        // A plate's G-code paths and thumbnails belong to a sliced or rendered result, not to this model.
        const PLATE_FIELDS: &[&str] = &[
            "bed_type",
            "print_sequence",
            "first_layer_print_sequence",
            "other_layers_print_sequence",
            "other_layers_print_sequence_nums",
            "spiral_mode",
            "imex_parallel_mode",
            "imex_head_filament_map",
            "filament_map_mode",
            "filament_maps",
            "filament_volume_maps",
        ];
        for plate in &self.plates {
            let value = |key| {
                plate
                    .metadata
                    .iter()
                    .find(|item| item.key == key)
                    .map(|item| item.value.as_str())
            };
            out.push_str("  <plate>\n");
            xml::metadata(out, "    ", "plater_id", &plate.id.to_string());
            xml::metadata(
                out,
                "    ",
                "plater_name",
                value("plater_name").unwrap_or(""),
            );
            xml::metadata(out, "    ", "locked", value("locked").unwrap_or("false"));
            let fields = PLATE_FIELDS.iter().filter_map(|&key| {
                let field = match key {
                    "imex_parallel_mode" => own_imex_mode(plate.metadata),
                    "filament_map_mode" => value(key).or(Some("Auto For Flush")),
                    _ => value(key),
                };
                field.map(|value| (key, value))
            });
            for (key, value) in fields {
                xml::metadata(out, "    ", key, value);
            }
            for instance in &plate.instances {
                out.push_str("    <model_instance>\n");
                xml::metadata(
                    out,
                    "      ",
                    "object_id",
                    &objects[instance.object].id.to_string(),
                );
                xml::metadata(out, "      ", "instance_id", &instance.ordinal.to_string());
                xml::metadata(out, "      ", "identify_id", &instance.identify.to_string());
                out.push_str("    </model_instance>\n");
            }
            out.push_str("  </plate>\n");
        }
    }
}
