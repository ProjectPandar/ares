use super::super::Project;
use crate::SliceError;

impl Project {
    /// `OrcaSlicer.cpp:4938-4960`: `--repetitions` copies one selected plate and
    /// refuses all-plates or a plate above the project's plate count.
    pub fn admit_cli_repetitions(
        &self,
        repetitions: i32,
        plate: Option<u32>,
    ) -> Result<(), SliceError> {
        if repetitions <= 1 {
            return Ok(());
        }
        let Some(selection) = plate.filter(|&plate| plate > 0) else {
            return Err(SliceError::RepetitionsOfAllPlates);
        };
        let total = self.cli_plate_count();
        if selection as usize > total {
            return Err(SliceError::RepetitionsPlateOutOfRange {
                selection: selection as i32,
                total,
            });
        }
        Ok(())
    }
}
