//! Incremental project backup (`Format/bbs_3mf.cpp:9218-9580,9775-9880`,
//! `Plater.cpp:15446-15462,16204-16316`): a split 3MF manifest plus the
//! changed `3D/Objects/*.model` members.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};

use crate::{ConfigOverrides, PlaterSession, ProfileRequest, SliceError};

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
pub(super) struct BackupVolumeState {
    id: u32,
    mesh: crate::ProjectMesh,
}

impl BackupVolumeState {
    fn matches(&self, other: &Self) -> bool {
        self.id == other.id && self.mesh.same_backup_content(&other.mesh)
    }
}

#[derive(Clone, Debug)]
pub(super) struct BackupObjectState {
    backup_id: u32,
    path: String,
    volumes: Vec<BackupVolumeState>,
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
            let volumes: Vec<BackupVolumeState> = object
                .volumes()
                .iter()
                .map(|volume| BackupVolumeState {
                    id: volume.id(),
                    mesh: volume.mesh().clone(),
                })
                .collect();
            let previous = self.objects.get(&id);
            let same_content = previous.is_some_and(|old| {
                old.volumes.len() == volumes.len()
                    && old
                        .volumes
                        .iter()
                        .zip(&volumes)
                        .all(|(left, right)| left.matches(right))
            });
            if previous.is_none() || previous.is_some_and(|old| old.path != path) || !same_content {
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
                    volumes,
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

/// Merges a backup manifest and its members into one in-memory 3MF archive
/// using stored entries (no deflate cost); the caller opens it as a project.
pub fn backup_archive(manifest: &[u8], members: &[BackupMember]) -> Result<Vec<u8>, SliceError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(manifest))
        .map_err(|error| SliceError::InvalidInput(format!("invalid backup manifest: {error}")))?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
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

    /// Drops the remembered backup members so the next backup writes every
    /// member (used after the page could not store a member).
    pub fn forget_backup(&mut self) {
        self.backup = BackupState::default();
    }
}
