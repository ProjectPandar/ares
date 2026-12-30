//! Color Painting's "Remap filaments" on the model (`GLGizmoMmuSegmentation.cpp` at v2.5.0 `40ecc66f7`):
//! `update_used_filaments` (`:978-1004`) and `remap_filament_assignments` (`:1097-1184`).

use super::{PaintChannel, Project, ProjectObject, ProjectVolumeType};
use crate::{
    FilamentTarget, OrcaInt,
    plater::{FilamentEdits, PaintEdits},
};

/// `EnforcerBlockerType::ExtruderMax`: the painted states a remap table reaches.
const EXTRUDER_MAX: usize = crate::project::facets_annotation::SELECTOR_MAX_STATE as usize;

impl ProjectObject {
    /// `update_used_filaments`: each model part's base filament (`extruder_id`, 0 read as 1) and its painted
    /// filaments, those below `count`, in order.
    pub fn used_filaments(&self, count: usize) -> Vec<i32> {
        let mut used = vec![false; count];
        let filaments = self
            .volumes
            .iter()
            .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
            .flat_map(|volume| {
                let base =
                    usize::try_from(volume.effective_filament(self)).map_or(1, |base| base.max(1));
                let painted = volume.mesh.mmu_segmentation_facets.used_states();
                std::iter::once(base).chain((1..painted.len()).filter(move |&state| painted[state]))
            });
        for filament in filaments {
            if let Some(used) = used.get_mut(filament - 1) {
                *used = true;
            }
        }
        (1..=count as i32)
            .filter(|&filament| used[filament as usize - 1])
            .collect()
    }
}

impl Project {
    /// `remap_filament_assignments` on object `id`, where `targets[i]` is filament `i + 1`'s target. An identity
    /// table changes nothing. Each model part's painting and changed base filament are recorded in the edits a
    /// reload replays.
    pub(crate) fn remap_filaments(
        &mut self,
        id: u32,
        targets: &[i32],
        (filament_edits, paint_edits): (&mut FilamentEdits, &mut PaintEdits),
    ) {
        let identity = |index: usize| index as i32 + 1;
        if targets
            .iter()
            .enumerate()
            .all(|(index, &target)| target == identity(index))
        {
            return;
        }
        let Some(object) = self.objects.iter_mut().find(|object| object.id == id) else {
            return;
        };
        let states = &targets[..targets.len().min(EXTRUDER_MAX)];
        let remap = |state: u8| {
            states
                .get(usize::from(state).wrapping_sub(1))
                .map_or(state, |&target| target as u8)
        };
        for volume in object
            .volumes
            .iter_mut()
            .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        {
            let paint = &mut volume.mesh.mmu_segmentation_facets;
            paint.remap_states(remap);
            paint_edits.insert((id, volume.id, PaintChannel::Color), paint.clone());
            // `extruder_id` reads the object's value as this loop leaves it (`:1141-1156`).
            let own = volume.filament().filter(|&slot| slot != 0);
            let current = own
                .or(object.region_overrides.extruder.map(|slot| slot.0))
                .unwrap_or(1);
            let index = usize::try_from(current - 1).unwrap_or(0);
            let Some(&target) = targets
                .get(index)
                .filter(|&&target| target != identity(index))
            else {
                continue;
            };
            let (config, edit) = match own {
                Some(_) => (&mut volume.region_overrides, Some(volume.id)),
                None => (&mut object.region_overrides, None),
            };
            config.extruder = Some(OrcaInt(target));
            filament_edits.insert(
                FilamentTarget {
                    object: id,
                    volume: edit,
                },
                Some(target),
            );
        }
    }

    pub(super) fn replay_paint_edits(&mut self, edits: &PaintEdits) {
        for (&(object, volume, channel), paint) in edits {
            if let Some(volume) = self
                .objects
                .iter_mut()
                .find(|candidate| candidate.id == object)
                .and_then(|object| {
                    object
                        .volumes
                        .iter_mut()
                        .find(|candidate| candidate.id == volume)
                })
            {
                volume.mesh.paint_annotation_mut(channel).clone_from(paint);
            }
        }
    }
}

impl Project {
    /// `remap_model_filament_slots` (`Model.cpp:4362-4397`): one-based
    /// object/volume `extruder` overrides and painted states follow the
    /// published mixed-slot relocations.
    pub(crate) fn remap_published_filament_slots(
        &mut self,
        relocations: &std::collections::BTreeMap<usize, usize>,
    ) {
        if relocations.is_empty() {
            return;
        }
        let one_based = relocations
            .iter()
            .filter_map(|(&from, &to)| {
                Some((i32::try_from(from + 1).ok()?, i32::try_from(to + 1).ok()?))
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        let remap_extruder = |config: &mut crate::options::RegionOptionOverrides| {
            if let Some(extruder) = config.extruder
                && let Some(&target) = one_based.get(&extruder.0)
            {
                config.extruder = Some(OrcaInt(target));
            }
        };
        for object in &mut self.objects {
            remap_extruder(&mut object.region_overrides);
            for volume in &mut object.volumes {
                remap_extruder(&mut volume.region_overrides);
                volume
                    .mesh
                    .mmu_segmentation_facets
                    .remap_states(|state| remap_published_state(&one_based, state));
            }
        }
    }
}

fn remap_published_state(one_based: &std::collections::BTreeMap<i32, i32>, state: u8) -> u8 {
    one_based
        .get(&i32::from(state))
        .and_then(|target| u8::try_from(*target).ok())
        .unwrap_or(state)
}
