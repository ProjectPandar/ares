//! Incremental project backup (`Format/bbs_3mf.cpp:9218-9580,9775-9880`,
//! `Plater.cpp:15446-15462,16204-16316`): a split 3MF manifest plus the
//! changed `3D/Objects/*.model` members.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Cursor, Read, Write};

use crate::{ConfigOverrides, PaintChannel, PlaterSession, ProfileRequest, SliceError};

/// One split object member (`3D/Objects/<name>_<id>.model`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupMember {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// The result of one backup: a manifest without object members, changed
/// members, and members whose objects left the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupPatch {
    pub manifest: Vec<u8>,
    pub written: Vec<BackupMember>,
    pub removed: Vec<String>,
}

#[derive(Clone, Debug)]
pub(super) struct BackupObjectState {
    backup_id: u32,
    path: String,
    fingerprint: u64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct BackupState {
    objects: BTreeMap<u32, BackupObjectState>,
    next_id: u32,
}

struct Planned {
    ids: BTreeMap<u32, u32>,
    wanted: BTreeSet<String>,
    removed: Vec<String>,
}

impl BackupState {
    fn plan(&mut self, project: &crate::Project) -> Planned {
        let mut ids = BTreeMap::new();
        let mut wanted = BTreeSet::new();
        let mut removed = Vec::new();
        let mut next = self.objects.clone();
        for object in project.objects() {
            let id = object.id();
            let backup_id = if let Some(old) = self.objects.get(&id) {
                old.backup_id
            } else {
                self.next_id += 1;
                self.next_id
            };
            ids.insert(id, backup_id);
            let path = format!("3D/Objects/{}_{backup_id}.model", object.name());
            let fingerprint = object_fingerprint(object);
            let previous = self.objects.get(&id);
            if previous.is_none_or(|old| old.path != path || old.fingerprint != fingerprint) {
                wanted.insert(path.clone());
            }
            if let Some(old) = previous
                && old.path != path
            {
                removed.push(old.path.clone());
            }
            next.insert(
                id,
                BackupObjectState {
                    backup_id,
                    path,
                    fingerprint,
                },
            );
        }
        let live: BTreeSet<u32> = project.objects().iter().map(|object| object.id()).collect();
        for (id, old) in &self.objects {
            if !live.contains(id) {
                removed.push(old.path.clone());
            }
        }
        next.retain(|id, _| live.contains(id));
        self.objects = next;
        removed.sort();
        removed.dedup();
        Planned {
            ids,
            wanted,
            removed,
        }
    }
}

fn object_fingerprint(object: &crate::ProjectObject) -> u64 {
    let mut hash = DefaultHasher::new();
    object.id().hash(&mut hash);
    object.name().hash(&mut hash);
    for volume in object.volumes() {
        volume.id().hash(&mut hash);
        volume.name().hash(&mut hash);
        let kind = match volume.volume_type() {
            crate::ProjectVolumeType::ModelPart => 0u8,
            crate::ProjectVolumeType::NegativeVolume => 1,
            crate::ProjectVolumeType::ParameterModifier => 2,
            crate::ProjectVolumeType::SupportEnforcer => 3,
            crate::ProjectVolumeType::SupportBlocker => 4,
        };
        kind.hash(&mut hash);
        for value in volume.transform().to_column_major() {
            value.to_bits().hash(&mut hash);
        }
        let mesh = volume.mesh();
        for vertex in mesh.vertices() {
            vertex.x.to_bits().hash(&mut hash);
            vertex.y.to_bits().hash(&mut hash);
            vertex.z.to_bits().hash(&mut hash);
        }
        for triangle in mesh.triangles() {
            triangle.hash(&mut hash);
        }
        for channel in PaintChannel::ALL {
            let paint = mesh.paint_annotation(channel);
            paint.mapping.hash(&mut hash);
            paint.codes.hash(&mut hash);
        }
    }
    for instance in object.instances() {
        for value in instance.transform().to_column_major() {
            value.to_bits().hash(&mut hash);
        }
        instance.printable().hash(&mut hash);
        instance.auto_drop().hash(&mut hash);
    }
    hash.finish()
}

fn merge_archive(manifest: &[u8], members: &[BackupMember]) -> Result<Vec<u8>, SliceError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(manifest))
        .map_err(|error| SliceError::InvalidInput(format!("invalid backup manifest: {error}")))?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(|error| {
            SliceError::InvalidInput(format!("invalid backup manifest: {error}"))
        })?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|error| {
            SliceError::InvalidInput(format!("invalid backup manifest: {error}"))
        })?;
        writer
            .start_file(file.name().to_owned(), options)
            .map_err(|error| SliceError::InvalidInput(format!("backup archive write: {error}")))?;
        writer
            .write_all(&bytes)
            .map_err(|error| SliceError::InvalidInput(format!("backup archive write: {error}")))?;
    }
    for member in members {
        writer
            .start_file(member.name.clone(), options)
            .map_err(|error| SliceError::InvalidInput(format!("backup archive write: {error}")))?;
        writer
            .write_all(&member.bytes)
            .map_err(|error| SliceError::InvalidInput(format!("backup archive write: {error}")))?;
    }
    writer
        .finish()
        .map(|cursor| cursor.into_inner())
        .map_err(|error| SliceError::InvalidInput(format!("backup archive write: {error}")))
}

impl PlaterSession {
    /// Writes the incremental backup for the project composed from `request`,
    /// the same presets Save Project composed with profiles sends.
    pub fn backup<'a>(
        &mut self,
        request: impl ProfileRequest<'a>,
    ) -> Result<BackupPatch, SliceError> {
        let mut state = self.backup.clone();
        let patch = self.with_profile_project(request, |project| {
            let raw =
                self.window_project_settings(project.documents().project_settings_raw.clone())?;
            self.write_backup_patch(project, raw, &mut state)
        })?;
        self.backup = state;
        Ok(patch)
    }

    /// Writes the incremental backup with the same overrides Save Project sends.
    pub fn backup_with_overrides(
        &mut self,
        overrides: &ConfigOverrides,
    ) -> Result<BackupPatch, SliceError> {
        let mut state = self.backup.clone();
        let patch = self.with_session_project(overrides, |project| {
            let raw =
                self.window_project_settings(project.documents().project_settings_raw.clone())?;
            self.write_backup_patch(project, raw, &mut state)
        })?;
        self.backup = state;
        Ok(patch)
    }

    fn write_backup_patch(
        &self,
        config_project: &crate::Project,
        raw: crate::project::raw_settings::ProjectSettingsRaw,
        state: &mut BackupState,
    ) -> Result<BackupPatch, SliceError> {
        let planned = state.plan(self.project());
        let (manifest, written) = crate::project::export::write_backup(
            self.project(),
            crate::project::export::BackupWrite {
                raw: &raw,
                plates: Some(&self.plates()),
                auxiliary: self.auxiliary(),
                presets: &config_project.documents().project_presets,
                backup_ids: &planned.ids,
                wanted: &planned.wanted,
            },
        )?;
        Ok(BackupPatch {
            manifest,
            written: written
                .into_iter()
                .map(|(name, bytes)| BackupMember { name, bytes })
                .collect(),
            removed: planned.removed,
        })
    }

    /// Restores a backup produced by [`Self::backup`] or
    /// [`Self::backup_with_overrides`] into this session, replacing the
    /// project with the loaded backup (the restore `LoadStrategy::Restore`
    /// path); the restored project is left as the loaded project and the
    /// backup tracking starts fresh.
    pub fn restore_backup(
        &mut self,
        manifest: &[u8],
        members: &[BackupMember],
        _origin_name: &str,
    ) -> Result<(), SliceError> {
        let bytes = merge_archive(manifest, members)?;
        let loaded = PlaterSession::load(bytes)?;
        *self = loaded;
        Ok(())
    }
}
