//! `Plater::priv::replace_volume_with_stl` (`Plater.cpp:11829-11925`).

use super::PlaterSession;
use crate::project::LoadedModelFile;
use crate::{ReplaceVolumeOutcome, SliceError};

impl PlaterSession {
    /// Replaces one volume with the single volume of `loaded`, keeping the old
    /// volume's config, type, material and transform; returns TooManyVolumes
    /// before changing anything when the new file has more than one volume.
    pub fn replace_volume_with_model(
        &mut self,
        object: usize,
        volume: usize,
        loaded: LoadedModelFile,
        filename: &str,
        keep_painting: bool,
    ) -> Result<ReplaceVolumeOutcome, SliceError> {
        let outcome = self.project.replace_volume_with_model(
            object,
            volume,
            &loaded.project,
            filename,
            keep_painting,
        )?;
        if outcome == ReplaceVolumeOutcome::Replaced {
            self.paint_edits
                .retain(|(object_id, _, _), _| *object_id != object as u32);
            self.finish_object_edit(object);
        }
        Ok(outcome)
    }
}
