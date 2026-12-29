//! Window `Plater::export_stl` File and selection exports (OrcaSlicer v2.5.5,
//! `src/slic3r/GUI/Plater.cpp:20151-20412`) at
//! `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.

mod mesh;
mod names;
mod selection;

use std::collections::BTreeSet;

use crate::{Project, SliceError};

use mesh::{InstanceSelection, Mesh};
use names::{save_file_name, suggested_stl_name};
use selection::{Selection, classify};

/// A scene selection target: object id and optional volume id; `instance` is
/// the zero-based index in the object's instance list.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowStlTarget {
    pub object: u32,
    #[serde(default)]
    pub volume: Option<u32>,
    #[serde(default)]
    pub instance: Option<usize>,
}

/// One file the export writes. `name` is the native `get_save_file` name for
/// multi-file branches; one-file branches carry the native
/// `get_export_file_path` suggested STL filename (`Plater.cpp:10507-10553`).
#[derive(Clone, Debug, PartialEq)]
pub struct WindowStlFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Window HLE result: emitted files in native write order and the plater
/// notifications raised by the mesh builder.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowStlExport {
    pub files: Vec<WindowStlFile>,
    pub notices: Vec<String>,
}

impl WindowStlExport {
    fn empty() -> Self {
        Self {
            files: Vec::new(),
            notices: Vec::new(),
        }
    }
}

pub(crate) fn export_all(
    project: &Project,
    project_filename: &str,
    selection: &[WindowStlTarget],
    multi_stls: bool,
) -> Result<WindowStlExport, SliceError> {
    if project.objects().is_empty() {
        return Ok(WindowStlExport::empty());
    }
    let mut notices = Vec::new();
    if !multi_stls {
        let mut merged = Mesh::new();
        for object in project.objects() {
            merged.merge(mesh::mesh_to_export(
                object,
                InstanceSelection::All,
                &mut notices,
            )?);
        }
        return Ok(WindowStlExport {
            files: vec![WindowStlFile {
                name: suggested_stl_name(project, project_filename, selection),
                bytes: merged.to_binary_stl()?,
            }],
            notices,
        });
    }
    let mut files = Vec::new();
    let mut used = BTreeSet::new();
    for object in project.objects() {
        let mut out = mesh::mesh_to_export(object, InstanceSelection::All, &mut notices)?;
        out.translate(mesh::negative_instances(object.origin_translation()));
        let Some(name) = save_file_name(object.name(), &mut used) else {
            continue;
        };
        files.push(WindowStlFile {
            name,
            bytes: out.to_binary_stl()?,
        });
    }
    Ok(WindowStlExport { files, notices })
}

pub(crate) fn export_selection(
    project: &Project,
    project_filename: &str,
    targets: &[WindowStlTarget],
    multi_stls: bool,
) -> Result<WindowStlExport, SliceError> {
    if project.objects().is_empty() {
        return Ok(WindowStlExport::empty());
    }
    let mut notices = Vec::new();
    match classify(project, targets) {
        Selection::Refused => Ok(WindowStlExport::empty()),
        Selection::SingleFullObject { object } => {
            if multi_stls {
                return Ok(WindowStlExport::empty());
            }
            let source = &project.objects()[object];
            let instance_count = source.instances().len();
            let instance = if instance_count > 1 {
                InstanceSelection::All
            } else {
                InstanceSelection::One(0)
            };
            let mut out = mesh::mesh_to_export(source, instance, &mut notices)?;
            if instance_count == 1 {
                out.translate(mesh::negative_instances(source.origin_translation()));
            }
            Ok(WindowStlExport {
                files: vec![WindowStlFile {
                    name: suggested_stl_name(project, project_filename, targets),
                    bytes: out.to_binary_stl()?,
                }],
                notices,
            })
        }
        Selection::MultipleFullObject(pairs) if !multi_stls => {
            let mut merged = Mesh::new();
            for (object, instance) in pairs {
                merged.merge(mesh::mesh_to_export(
                    &project.objects()[object],
                    InstanceSelection::One(instance),
                    &mut notices,
                )?);
            }
            Ok(WindowStlExport {
                files: vec![WindowStlFile {
                    name: suggested_stl_name(project, project_filename, targets),
                    bytes: merged.to_binary_stl()?,
                }],
                notices,
            })
        }
        Selection::MultipleFullObject(pairs) => {
            let mut files = Vec::new();
            let mut used = BTreeSet::new();
            for (object, instance) in pairs {
                let source = &project.objects()[object];
                let mut out =
                    mesh::mesh_to_export(source, InstanceSelection::One(instance), &mut notices)?;
                out.translate(mesh::negative_instances(source.origin_translation()));
                let Some(name) = save_file_name(source.name(), &mut used) else {
                    continue;
                };
                files.push(WindowStlFile {
                    name,
                    bytes: out.to_binary_stl()?,
                });
            }
            Ok(WindowStlExport { files, notices })
        }
    }
}
