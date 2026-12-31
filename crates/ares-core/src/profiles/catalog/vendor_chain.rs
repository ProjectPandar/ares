//! `PresetBundle::resolve_vendor_preset` (`PresetBundle.cpp:8108-8290`):
//! each installed vendor level is extended and normalized before its children
//! inherit it.

use std::borrow::Cow;

use super::{ProfileDocument, Scope};
use crate::{ProfileKind, SliceError, project::raw_settings::ProjectSettingsRaw};

pub(in crate::profiles) struct VendorChainHooks<B, A> {
    pub(in crate::profiles) before: B,
    pub(in crate::profiles) after: A,
    pub(in crate::profiles) complete_levels: bool,
}

pub(in crate::profiles) fn resolve_vendor_chain<B, A>(
    layers: &[(Scope, Cow<'_, ProfileDocument>)],
    kind: ProfileKind,
    raw: &mut ProjectSettingsRaw,
    hooks: &mut VendorChainHooks<B, A>,
) -> Result<(), SliceError>
where
    B: FnMut(&ProfileDocument, &mut ProjectSettingsRaw) -> Result<(), SliceError>,
    A: FnMut(
        &ProfileDocument,
        &mut ProjectSettingsRaw,
        &ProjectSettingsRaw,
    ) -> Result<(), SliceError>,
{
    for (scope, layer) in layers {
        let inherited_user = hooks.complete_levels
            && *scope == Scope::User
            && layer
                .inherits
                .as_deref()
                .is_some_and(|parent| !parent.is_empty());
        let mut authored = ProjectSettingsRaw::default();
        authored.extend(layer.fields.clone());
        (hooks.before)(layer, &mut authored)?;
        if !layer.legacy_normalized {
            authored.handle_legacy();
        }
        authored
            .normalize_authored_preset_vectors()
            .map_err(SliceError::InvalidInput)?;
        if inherited_user {
            super::super::preset_merge::merge_inherited_preset(raw, &authored, kind)?;
            if kind == ProfileKind::Machine {
                // Preset.cpp:355-371 pads inherited printer variant vectors and never truncates.
                super::super::preset_normalization::complete_machine_variants(raw, true)?;
            }
            super::super::preset_normalization::normalize(raw, kind)?;
            continue;
        }
        (hooks.after)(layer, &mut authored, raw)?;
        if hooks.complete_levels {
            super::super::preset_normalization::replace_nil_from_defaults(&mut authored, raw)?;
        }
        raw.extend_raw(&authored);
        if hooks.complete_levels {
            super::super::preset_normalization::extend_default_config_length(raw)?;
            if kind == ProfileKind::Machine && layer.instantiation.as_deref() != Some("false") {
                super::super::preset_normalization::normalize_machine(raw)?;
            }
        }
    }
    if hooks.complete_levels {
        super::super::preset_normalization::normalize(raw, kind)?;
    }
    Ok(())
}
