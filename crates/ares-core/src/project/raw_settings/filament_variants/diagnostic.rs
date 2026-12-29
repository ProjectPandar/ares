use super::self_index_bounds;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

pub(crate) struct RefreshedSelfIndex {
    pub(crate) min: i64,
    pub(crate) max: i64,
    pub(crate) count: usize,
    pub(crate) size: usize,
    pub(crate) present: bool,
    pub(crate) regenerate: bool,
}

impl ProjectSettingsRaw {
    pub(crate) fn refreshed_self_index_count(&self, diameter_count: usize) -> usize {
        let authored = self.decoded_vector_len("filament_settings_id");
        if authored > 0 {
            authored
        } else {
            diameter_count
        }
    }

    /// One condition for conflict reporting and regeneration
    /// (`OrcaSlicer.cpp:3516-3548,3836-3846`).
    pub(crate) fn refreshed_self_index_plan(&self, count: usize) -> RefreshedSelfIndex {
        let (max_self_index, min_self_index, present) = self
            .get("filament_self_index")
            .map_or((0, 1, false), self_index_bounds);
        let length = self
            .get("filament_self_index")
            .map_or(0, RawConfigValue::len);
        let count_i64 = count as i64;
        let regenerate = !present
            || max_self_index > count_i64
            || min_self_index < 1
            || max_self_index < count_i64
            || length < count;
        RefreshedSelfIndex {
            min: min_self_index,
            max: max_self_index,
            count,
            size: length,
            present,
            regenerate,
        }
    }

    pub(crate) fn refreshed_self_index_warning(&self) -> Option<crate::SavedProjectDiagnostic> {
        let count = self.refreshed_self_index_count(self.decoded_vector_len("filament_diameter"));
        let plan = self.refreshed_self_index_plan(count);
        (plan.present && plan.regenerate && count > 0).then_some(
            crate::SavedProjectDiagnostic::FilamentSelfIndexRegenerated {
                min: plan.min,
                max: plan.max,
                count: plan.count,
                size: plan.size,
            },
        )
    }
}
