use std::collections::BTreeSet;

use super::{
    PackageMetadata, geometry, scene, scene::SceneLayout, write_package_with_members, xml,
};
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{Project, SliceError};

pub(in crate::project::export) type BackupOutput = (Vec<u8>, Vec<(String, Vec<u8>)>);

pub(in crate::project::export) struct BackupMembers<'a> {
    pub wanted: &'a BTreeSet<String>,
    pub written: Vec<(String, Vec<u8>)>,
}

pub(in crate::project::export) fn write_backup_package(
    objects: &[geometry::Object],
    settings: (Vec<u8>, &[(String, String)]),
    metadata: PackageMetadata<'_>,
    scene: (Option<&SceneLayout<'_>>, bool, bool),
    wanted: &BTreeSet<String>,
) -> Result<BackupOutput, SliceError> {
    let mut members = BackupMembers {
        wanted,
        written: Vec::new(),
    };
    let bytes = write_package_with_members(
        (objects, settings),
        None,
        metadata,
        scene,
        Some(&mut members),
    )?;
    Ok((bytes, members.written))
}

pub(super) fn collect_backup_members(
    objects: &[super::mesh_resources::ObjectEntry<'_>],
    metadata: &[(String, String)],
    members: &mut BackupMembers<'_>,
) {
    for object in objects {
        if !members.wanted.contains(&object.path) {
            continue;
        }
        members.written.push((
            object.path.clone(),
            xml::mesh_model(object, metadata).into_bytes(),
        ));
    }
}

pub(crate) struct BackupWrite<'a> {
    pub raw: &'a ProjectSettingsRaw,
    pub plates: Option<&'a [crate::PlaterPlate]>,
    pub auxiliary: &'a [(String, Vec<u8>)],
    pub presets: &'a [crate::project::ProjectPreset],
    pub backup_ids: &'a std::collections::BTreeMap<u32, u32>,
    pub wanted: &'a BTreeSet<String>,
}

pub(crate) fn write_backup(
    project: &Project,
    request: BackupWrite<'_>,
) -> Result<BackupOutput, SliceError> {
    let BackupWrite {
        raw,
        plates,
        auxiliary,
        presets,
        backup_ids,
        wanted,
    } = request;
    let objects = scene::project_objects(project, false, Some(backup_ids))?;
    let scene = SceneLayout::new(project, plates, raw);
    let settings = super::project_settings::write_secure(raw)?;
    write_backup_package(
        &objects,
        (settings, &[]),
        (
            &project.documents().model_metadata,
            Vec::new(),
            None,
            auxiliary,
            crate::project::layer_height_profiles::stored_members(project.objects())?,
            None,
            None,
            None,
            presets.to_vec(),
            scene.cut_information()?,
        ),
        (Some(&scene), false, true),
        wanted,
    )
}
