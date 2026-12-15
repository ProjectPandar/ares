use std::collections::BTreeSet;

use super::super::{ProfileKind, keys};
use super::{normalize_authored_thumbnails, preset_normalization};
use crate::{SliceError, profiles::catalog::Catalog, project::raw_settings::ProjectSettingsRaw};

pub(in crate::profiles) fn system_config(
    catalog: &Catalog,
    kind: ProfileKind,
    name: &str,
) -> Result<Option<ProjectSettingsRaw>, SliceError> {
    if let Some(raw) = catalog.system_overrides.get(&(kind, name.to_owned())) {
        return Ok(raw.clone());
    }
    let Some(position) = catalog
        .selectable_position(kind, name)
        .filter(|position| !catalog.is_user_scope(*position))
    else {
        return Ok(None);
    };
    resolved_preset_config(catalog, kind, position).map(Some)
}

pub(in crate::profiles) fn resolved_preset_config(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
) -> Result<ProjectSettingsRaw, SliceError> {
    let membership = keys::names(kind).collect::<BTreeSet<_>>();
    let mut raw = ProjectSettingsRaw::default();
    raw.extend(super::super::default_preset_fields(kind)?);
    let vendor = !catalog.is_default(position);
    for layer in catalog.resolved_layers(position)? {
        let mut fragment = ProjectSettingsRaw::default();
        fragment.extend(
            layer
                .fields
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
        fragment.handle_legacy();
        if kind == ProfileKind::Machine {
            normalize_authored_thumbnails(&mut fragment)?;
        }
        if vendor {
            fragment
                .normalize_authored_preset_vectors()
                .map_err(SliceError::InvalidInput)?;
            preset_normalization::replace_nil_from_defaults(&mut fragment, &raw)?;
        }
        raw.extend(
            fragment
                .into_entries()
                .into_iter()
                .filter(|(key, _)| membership.contains(key.as_str())),
        );
        // PresetBundle.cpp:7839–7848 completes each vendor config before it can
        // become the parent of another preset or be adopted by the CLI merge.
        if vendor {
            preset_normalization::extend_default_config_length(&mut raw)?;
        }
    }
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    if kind == ProfileKind::Machine {
        preset_normalization::normalize_machine(&mut raw)?;
    }
    Ok(raw)
}
