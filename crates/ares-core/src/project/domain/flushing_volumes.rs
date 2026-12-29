use super::Project;
use super::slot_options::{set_values, text};
use crate::SliceError;
use crate::options::flush_matrix::{MAX_FLUSH_VOLUME, default_matrix, min_flush_volume};
use crate::plater::{FlushData, FlushEdit, FlushNozzle, FlushingVolumes};

/// One nozzle's `n x n` segment of a flush matrix over all `n` slots (`get_flush_volumes_matrix`,
/// `libslic3r/PrintConfig.hpp:2690-2699`), or none past the stored nozzles.
fn segment(matrix: &[f64], nozzle: usize, slots: usize) -> Option<&[f64]> {
    matrix.get(nozzle * slots * slots..(nozzle + 1) * slots * slots)
}

/// `extract_physical_sub_matrix` (`WipeTowerDialog.cpp:304-316`): the `physical` cells of a segment
/// over `slots`, or zeros without one.
fn sub_matrix(segment: Option<&[f64]>, physical: &[usize], slots: usize) -> Vec<f64> {
    let p = physical.len();
    (0..p * p)
        .map(|cell| {
            segment.map_or(0.0, |segment| {
                segment[physical[cell / p] * slots + physical[cell % p]]
            })
        })
        .collect()
}

impl Project {
    pub(crate) fn prepare_cli_flush_matrix(
        &mut self,
        context: &crate::options::flush_matrix::PreparationContext,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(), SliceError> {
        let source = self.settings.clone();
        crate::options::flush_matrix::prepare(
            &mut self.settings,
            &mut self.documents.project_settings_raw,
            context,
            overrides,
        )?;
        crate::project::write_flush(
            &mut self.documents.project_settings_raw,
            &self.settings,
            &source,
        );
        Ok(())
    }

    pub(crate) fn normalize_cli_nozzle_volume_types(
        &mut self,
        overrides: &crate::ConfigOverrides,
        nozzle_count: usize,
        loaded_default: &[crate::NozzleVolumeType],
    ) -> Result<(), SliceError> {
        let types = crate::options::nozzle_types::normalize_cli_volume_types(
            &mut self.documents.project_settings_raw,
            overrides,
            nozzle_count,
            loaded_default,
        )?;
        self.settings.project.gcode.nozzle_volume_type = crate::NozzleVolumeTypes(types);
        Ok(())
    }

    /// `physical_filament_config_indices` (`libslic3r/PresetBundle.cpp:4488-4495`).
    fn physical_slots(&self) -> Vec<usize> {
        self.filament_slots()
            .iter()
            .enumerate()
            .filter(|(_, slot)| !slot.is_mixed)
            .map(|(index, _)| index)
            .collect()
    }

    /// `BuildTableObjStr` (`slic3r/GUI/WipeTowerDialog.cpp:335-401`) and
    /// `is_flush_config_modified` (`:239-271`).
    pub(crate) fn flushing_volumes(&self) -> FlushingVolumes {
        let settings = &self.settings;
        let raw = &self.documents.project_settings_raw;
        let print = &settings.project.print;
        let colours = &settings.filament.gcode.filament_colour.0;
        let physical = self.physical_slots();
        let slots = colours.len();
        let matrix = &print.flush_volumes_matrix.0;
        let stored: Vec<f64> = print
            .flush_multiplier
            .0
            .iter()
            .map(|value| value.0)
            .collect();
        let nozzles = (0..print.nozzle_diameter.0.len())
            .map(|nozzle| FlushNozzle {
                matrix: sub_matrix(segment(matrix, nozzle, slots), &physical, slots),
                defaults: default_matrix(settings, raw, nozzle, &physical),
                // `flush_multiplier` is resized to the nozzles with 1.
                multiplier: stored.get(nozzle).copied().unwrap_or(1.0),
                min_volume: min_flush_volume(settings, raw, nozzle),
                max_volume: MAX_FLUSH_VOLUME,
            })
            .collect();
        let modified = stored.iter().enumerate().any(|(nozzle, &multiplier)| {
            if multiplier != 1.0 {
                return true;
            }
            let defaults = default_matrix(settings, raw, nozzle, &physical);
            let p = physical.len();
            defaults.iter().enumerate().any(|(cell, &default)| {
                let index =
                    nozzle * slots * slots + physical[cell / p] * slots + physical[cell % p];
                matrix
                    .get(index)
                    .is_some_and(|&value| value != default * multiplier)
            })
        });
        FlushingVolumes {
            colours: physical.iter().map(|&slot| colours[slot].clone()).collect(),
            nozzles,
            modified,
            stored: FlushData {
                flush_volumes_matrix: matrix.clone(),
                flush_volumes_vector: print
                    .flush_volumes_vector
                    .0
                    .iter()
                    .map(|value| value.0)
                    .collect(),
                flush_multiplier: stored,
            },
        }
    }

    /// `open_flushing_dialog` (`WipeTowerDialog.cpp:273-290`) after `storeData` (`:568-593`):
    /// clamps each nozzle's volumes to [0, max / multiplier] and writes the matrices, each expanded
    /// over the stored segment with the mixed slots' cells kept (`ExpandToFullMatrix`, `:693-705`),
    /// and the multipliers. A segment is read as `n x n` cells per nozzle, which is what upstream
    /// reads from a matrix that matches its multipliers.
    pub(crate) fn apply_flush_edit(&mut self, edit: &FlushEdit) -> Result<(), SliceError> {
        let physical = self.physical_slots();
        let p = physical.len();
        if edit.matrices.iter().any(|matrix| matrix.len() != p * p) {
            return Err(SliceError::InvalidInput(
                "The flushing volumes do not match the filament slots".into(),
            ));
        }
        let print = &self.settings.project.print;
        let slots = self.settings.filament.gcode.filament_colour.0.len();
        let stored = &print.flush_volumes_matrix.0;
        let mut matrix = Vec::with_capacity(edit.matrices.len() * slots * slots);
        for (nozzle, (table, &multiplier)) in
            edit.matrices.iter().zip(&edit.multipliers).enumerate()
        {
            let limit = f64::from(MAX_FLUSH_VOLUME) / multiplier;
            let table = table.iter().map(|value| value.clamp(0.0, limit));
            if p == slots {
                matrix.extend(table);
                continue;
            }
            // A nozzle past the stored segments expands over zeros.
            let mut full = segment(stored, nozzle, slots)
                .map_or_else(|| vec![0.0; slots * slots], <[f64]>::to_vec);
            for (cell, value) in table.enumerate() {
                full[physical[cell / p] * slots + physical[cell % p]] = value;
            }
            matrix.extend(full);
        }
        let mut raw = self.documents.project_settings_raw.clone();
        set_values(
            &mut raw,
            "flush_volumes_matrix",
            matrix.into_iter().map(text).collect(),
        );
        set_values(
            &mut raw,
            "flush_multiplier",
            edit.multipliers.iter().copied().map(text).collect(),
        );
        self.refresh_slot_settings(&raw)?;
        self.documents.project_settings_raw = raw;
        Ok(())
    }
}
