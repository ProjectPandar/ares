mod stage1;
mod stage2;

use std::fmt;

use super::ProjectSettings;
use crate::project::raw_settings::ProjectSettingsRaw;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProjectFdmNormalizationKey {
    EnablePrimeTower,
    IndependentSupportLayerHeight,
}

impl AsRef<str> for ProjectFdmNormalizationKey {
    fn as_ref(&self) -> &str {
        match self {
            Self::EnablePrimeTower => "enable_prime_tower",
            Self::IndependentSupportLayerHeight => "independent_support_layer_height",
        }
    }
}

impl fmt::Display for ProjectFdmNormalizationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_ref())
    }
}

pub(crate) fn normalize_fdm_1(settings: &mut ProjectSettings, raw: &ProjectSettingsRaw) {
    stage1::normalize(settings, global_extruder(raw));
}

/// The legacy global `extruder` key has no typed field; it is read from the
/// raw project map, like the mixed-filament flags at the call site.
fn global_extruder(raw: &ProjectSettingsRaw) -> Option<i32> {
    raw.get("extruder")
        .and_then(|value| value.token())
        .and_then(|token| token.parse::<i32>().ok())
        .filter(|extruder| *extruder != 0)
}

pub(crate) fn normalize_fdm_2(
    settings: &mut ProjectSettings,
    num_objects: usize,
    used_filaments: usize,
    has_mixed_filament: bool,
) -> Vec<ProjectFdmNormalizationKey> {
    stage2::normalize(settings, num_objects, used_filaments, has_mixed_filament)
}
