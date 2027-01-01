//! Object menu More ▸ Replace all with 3D files (`Plater::priv::replace_all_with_stl`,
//! `Plater.cpp:11988-12103`).

use serde::Serialize;

use super::PlaterSession;
use crate::SliceError;
use crate::project::{LoadedModelFile, ReplaceVolumeOutcome, leaf_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplaceAllOutcome {
    Replaced,
    SkippedMissing,
    SkippedSameFile,
    SkippedFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceAllStatus {
    pub object: usize,
    pub volume: usize,
    pub name: String,
    pub outcome: ReplaceAllOutcome,
}

impl PlaterSession {
    /// Replaces every selected volume whose source file name matches one of the chosen files;
    /// empty source paths are skipped silently and missing files are reported.
    pub fn replace_all_with_model_files(
        &mut self,
        targets: &[(usize, usize)],
        files: &[(String, LoadedModelFile)],
        keep_painting: bool,
    ) -> Result<Vec<ReplaceAllStatus>, SliceError> {
        let mut selected = targets.to_vec();
        selected.sort_unstable();
        selected.dedup();
        let mut statuses = Vec::new();
        for (object, volume) in selected {
            let old = self
                .project
                .objects()
                .get(object)
                .and_then(|item| item.volumes().get(volume))
                .cloned()
                .ok_or_else(|| {
                    SliceError::InvalidInput(format!("no volume {volume} of object {object}"))
                })?;
            let source = old.source_file();
            if source.is_empty() {
                continue;
            }
            let name = old.name().to_owned();
            let source_name = leaf_name(source);
            let Some((filename, loaded)) = files.iter().find(|(file, _)| file == source_name)
            else {
                statuses.push(ReplaceAllStatus {
                    object,
                    volume,
                    name,
                    outcome: ReplaceAllOutcome::SkippedMissing,
                });
                continue;
            };
            let outcome = match self.replace_volume_with_model(
                (object, volume),
                loaded.clone(),
                filename,
                keep_painting,
            ) {
                Ok(ReplaceVolumeOutcome::Replaced) => ReplaceAllOutcome::Replaced,
                Ok(ReplaceVolumeOutcome::TooManyVolumes) | Err(_) => {
                    ReplaceAllOutcome::SkippedFailed
                }
            };
            statuses.push(ReplaceAllStatus {
                object,
                volume,
                name,
                outcome,
            });
        }
        Ok(statuses)
    }
}
