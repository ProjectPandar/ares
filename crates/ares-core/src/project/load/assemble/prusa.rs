//! `3mf.cpp:850–994,1926–1968,2125–2208`: aliases, copies and triangle-range volumes.

use super::super::{graph::ModelGraph, mesh_prepare};
use crate::options::RegionOptionOverrides;
use crate::project::{
    PackagePath, ProjectArchive, ProjectInstance, ProjectModel, ProjectObject, ProjectVolume,
    model_settings::MeshStatistics,
    model_xml::{Mesh, ModelUnit, Triangles, Vertex, Vertices},
    xml::{XmlRole, deserialize_xml},
};
use crate::{OrcaInt, Point3d, SliceError, Transform3d};
use std::collections::{BTreeMap, BTreeSet};

mod config;
use config::{PrusaConfig, PrusaObject, PrusaVolume, resolve_volume_type, value};

type Instances = BTreeMap<(PackagePath, u32), Vec<(Transform3d, bool)>>;

struct ObjectSource<'a> {
    path: &'a PackagePath,
    id: u32,
    mesh: &'a Mesh,
    unit: ModelUnit,
    default_name: &'a str,
    config: Option<&'a PrusaObject>,
    version: u32,
}

pub(in crate::project::load) fn prusa_domain(
    graph: &ModelGraph,
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
    filename: &str,
    version: u32,
) -> Result<(Vec<ProjectModel>, Vec<ProjectObject>), SliceError> {
    validate_component_identities(graph).map_err(|_| failed())?;
    // `Format/3mf.cpp:842`: case-insensitive `Metadata/Slic3r_PE_model.config` lookup.
    let config_path = paths.iter().find(|path| {
        path.as_str()
            .eq_ignore_ascii_case("Metadata/Slic3r_PE_model.config")
    });
    let config: PrusaConfig = if let Some(config_path) = config_path {
        deserialize_xml(&archive.read(config_path)?, XmlRole::ModelSettings)?
    } else {
        PrusaConfig {
            objects: Vec::new(),
        }
    };
    let mut instances = Instances::new();
    for item in &graph.root().document.build.items {
        let path = graph.component_target_authorized(graph.root(), item.path.as_deref())?;
        collect_instances(
            graph,
            (&path, item.object_id),
            (item.transform, item.printable),
            1,
            &mut instances,
        )?;
    }
    let basename = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap()
        .strip_suffix(".3mf")
        .unwrap_or(filename);
    let mut objects = Vec::new();
    let mut copies = Vec::new();
    let mut ordinal = 0;
    for model in &graph.models {
        for source in &model.document.resources.objects {
            let Some(mesh) = &source.mesh else {
                continue;
            };
            ordinal += 1;
            let Some(transforms) = instances.remove(&(model.path.clone(), source.id)) else {
                continue;
            };
            mesh.validate_indices().map_err(|_| failed())?;
            let default_name = object_name(&source.name, basename, ordinal, version);
            let geometry = ObjectSource {
                path: &model.path,
                id: source.id,
                mesh,
                unit: model.document.unit,
                default_name: &default_name,
                config: config.objects.iter().find(|object| object.id == source.id),
                version,
            };
            objects.push(make_object(&geometry, transforms[0], false)?);
            for transform in transforms.into_iter().skip(1).rev() {
                copies.push(make_object(&geometry, transform, true)?);
            }
        }
    }
    objects.extend(copies);
    let models = graph
        .models
        .iter()
        .map(|model| {
            ProjectModel::new(
                model.path.as_str().to_owned(),
                model
                    .document
                    .resources
                    .objects
                    .iter()
                    .map(|object| object.id)
                    .collect(),
            )
        })
        .collect();
    Ok((models, objects))
}

fn collect_instances(
    graph: &ModelGraph,
    (path, id): (&PackagePath, u32),
    (transform, printable): (Transform3d, bool),
    depth: usize,
    output: &mut Instances,
) -> Result<(), SliceError> {
    if depth > 10 {
        return Err(failed());
    }
    let (model, object) = graph.object(path, id)?;
    if object.mesh.is_some() {
        output
            .entry((path.clone(), id))
            .or_default()
            .push((transform, printable));
    } else if let Some(components) = &object.components {
        for component in &components.components {
            let target = graph.component_target_authorized(model, component.path.as_deref())?;
            collect_instances(
                graph,
                (&target, component.object_id),
                (transform.then(component.transform), printable),
                depth + 1,
                output,
            )?;
        }
    }
    Ok(())
}

fn object_name(xml_name: &str, basename: &str, ordinal: usize, version: u32) -> String {
    match (xml_name.is_empty(), version) {
        (false, _) => xml_name.to_owned(),
        (true, 0) => basename.to_owned(),
        (true, _) => format!("{basename}_{ordinal}"),
    }
}

fn make_object(
    geometry: &ObjectSource<'_>,
    (transform, printable): (Transform3d, bool),
    copied: bool,
) -> Result<ProjectObject, SliceError> {
    let ObjectSource {
        path,
        id,
        default_name,
        config,
        version,
        ..
    } = *geometry;
    // Model.cpp:644–655: Model::add_object(copy) installs extruder 1.
    let metadata_applies = !copied || version != 0;
    let name = if metadata_applies {
        config
            .and_then(|config| value(&config.metadata, "object", "name"))
            .unwrap_or(default_name)
    } else {
        default_name
    };
    let extruder = if copied {
        Some(OrcaInt(1))
    } else {
        config
            .and_then(|config| value(&config.metadata, "object", "extruder"))
            .map(|value| value.parse::<i32>().map(OrcaInt))
            .transpose()
            .map_err(|_| failed())?
    };
    let ranges = config
        .filter(|_| metadata_applies)
        .map(|config| config.volumes.as_slice())
        .unwrap_or(&[]);
    let mut volumes = Vec::new();
    let mut renamed_volumes_count = 0usize;
    if ranges.is_empty() {
        volumes.push(make_volume(
            geometry,
            name,
            None,
            transform,
            &mut renamed_volumes_count,
        )?);
    } else {
        for range in ranges {
            volumes.push(make_volume(
                geometry,
                name,
                Some(range),
                transform,
                &mut renamed_volumes_count,
            )?);
        }
    }
    let instance = ProjectInstance::unassigned(
        [id, 0, 0],
        printable,
        true,
        if version == 0 {
            Transform3d::IDENTITY
        } else {
            transform
        },
        None,
    );
    Ok(ProjectObject::new(
        path.as_str().to_owned(),
        id,
        (
            name.to_owned(),
            String::new(),
            Default::default(),
            RegionOptionOverrides {
                extruder,
                ..Default::default()
            },
        ),
        volumes,
        vec![instance],
    ))
}

fn make_volume(
    geometry: &ObjectSource<'_>,
    object_name: &str,
    range: Option<&PrusaVolume>,
    transform: Transform3d,
    renamed_volumes_count: &mut usize,
) -> Result<ProjectVolume, SliceError> {
    let ObjectSource {
        path,
        id,
        mesh: source,
        unit,
        version,
        ..
    } = *geometry;
    let (triangles, base, last) = if let Some(range) = range {
        (
            source
                .triangles
                .triangles
                .get(range.first..=range.last)
                .ok_or_else(failed)?,
            range.first,
            range.last,
        )
    } else {
        (
            source.triangles.triangles.as_slice(),
            0,
            source.triangles.triangles.len().saturating_sub(1),
        )
    };
    if triangles.is_empty() {
        return Err(failed());
    }
    let indices = triangles
        .iter()
        .flat_map(|triangle| triangle.iter().copied());
    let (min, max) = indices.fold((u32::MAX, 0), |(min, max), index| {
        (min.min(index), max.max(index))
    });
    let vertices = source.vertices.vertices[min as usize..=max as usize]
        .iter()
        .map(|vertex| {
            let factor = unit.millimeter_factor();
            let point = Point3d::new(
                f64::from(vertex.x * factor),
                f64::from(vertex.y * factor),
                f64::from(vertex.z * factor),
            );
            let xyz = if version == 0 {
                transform.transform_point_f32(point)
            } else {
                [point.x as f32, point.y as f32, point.z as f32]
            };
            Vertex {
                x: xyz[0],
                y: xyz[1],
                z: xyz[2],
            }
        })
        .collect();
    let triangles = triangles
        .iter()
        .map(|triangle| [triangle[0] - min, triangle[1] - min, triangle[2] - min])
        .collect();
    let codes = |entries: &[(u32, crate::project::facets_annotation::TriangleCodes)]| {
        entries
            .iter()
            .filter(|(index, _)| *index as usize >= base && *index as usize <= last)
            .map(|(index, codes)| (*index - base as u32, codes.clone()))
            .collect::<Vec<_>>()
    };
    let properties = source
        .face_properties
        .iter()
        .filter(|(index, _)| *index as usize >= base && *index as usize <= last)
        .map(|(index, property)| (*index - base as u32, property.clone()))
        .collect::<Vec<_>>();
    let mesh = Mesh {
        vertices: Vertices { vertices },
        triangles: Triangles { triangles },
        paint_supports: codes(&source.paint_supports),
        paint_color: codes(&source.paint_color),
        paint_fuzzy_skin: codes(&source.paint_fuzzy_skin),
        paint_seam: codes(&source.paint_seam),
        face_properties: properties,
        unread_paint: source.unread_paint,
    };
    let prepared = mesh_prepare::prepare(
        &mesh,
        ModelUnit::Millimeter,
        Transform3d::IDENTITY,
        MeshStatistics::default(),
    );
    let metadata = range.map_or(&[][..], |range| range.metadata.as_slice());
    // `Format/3mf.cpp:2284-2289`: deduplicate unnamed volumes as `name`, `name_2`, ...
    let name = value(metadata, "volume", "name")
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            *renamed_volumes_count += 1;
            ProjectVolume::default_name(object_name, *renamed_volumes_count)
        });
    let extruder = value(metadata, "volume", "extruder")
        .map(|value| value.parse::<i32>().map(OrcaInt))
        .transpose()
        .map_err(|_| failed())?;
    let (volume_type, precise_seam) = resolve_volume_type(metadata);
    let source_transform = value(metadata, "volume", "matrix")
        .map(Transform3d::parse_row_major)
        .transpose()?
        .unwrap_or(Transform3d::IDENTITY);
    let mut volume = ProjectVolume::new(
        path.as_str().to_owned(),
        id,
        prepared.mesh,
        prepared.transform,
        (
            name,
            volume_type,
            RegionOptionOverrides {
                extruder,
                ..Default::default()
            },
            source_transform,
        ),
    );
    volume.set_precise_seam(precise_seam);
    Ok(volume)
}

fn validate_component_identities(graph: &ModelGraph) -> Result<(), SliceError> {
    for model in &graph.models {
        for object in &model.document.resources.objects {
            let Some(components) = &object.components else {
                continue;
            };
            for component in &components.components {
                let target = graph.component_target_authorized(model, component.path.as_deref())?;
                graph.object(&target, component.object_id)?;
            }
        }
    }
    Ok(())
}

fn failed() -> SliceError {
    SliceError::InvalidInput("Loading of a model file failed.".to_owned())
}
