use std::collections::BTreeSet;

use super::super::keys;
use super::{normalize_authored_thumbnails, preset_normalization};
use crate::{
    ProfileKind, SliceError,
    profiles::catalog::{
        Catalog, ProfileDocument, VendorChainHooks, resolve_vendor_chain, resolved_fields,
    },
    project::raw_settings::ProjectSettingsRaw,
};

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
    if catalog.is_user_scope(position) && catalog.leaf_inherits(position).is_some() {
        let resolved = resolved_fields(catalog, position, kind)?;
        let mut raw = ProjectSettingsRaw::default();
        raw.extend(
            resolved
                .into_entries()
                .into_iter()
                .filter(|(key, _)| membership.contains(key.as_str())),
        );
        raw.normalize_wire_vector_shapes()
            .map_err(SliceError::InvalidInput)?;
        return Ok(raw);
    }
    let mut raw = ProjectSettingsRaw::default();
    raw.extend(super::super::default_preset_fields(kind)?);
    let layers = catalog.resolved_layers_with_scope(position)?;
    let vendor = !catalog.is_default(position);
    if vendor {
        let mut hooks = VendorChainHooks {
            before: |_: &ProfileDocument, _: &mut ProjectSettingsRaw| Ok(()),
            after: |_: &ProfileDocument,
                    authored: &mut ProjectSettingsRaw,
                    _: &ProjectSettingsRaw| {
                if kind == ProfileKind::Machine {
                    normalize_authored_thumbnails(authored)?;
                }
                let drop_keys: Vec<String> = authored
                    .entries()
                    .map(|(key, _)| key.clone())
                    .filter(|key| !membership.contains(key.as_str()))
                    .collect();
                for key in drop_keys {
                    authored.remove(&key);
                }
                Ok(())
            },
            complete_levels: true,
        };
        resolve_vendor_chain(&layers, kind, &mut raw, &mut hooks)?;
    } else {
        for (_, layer) in &layers {
            let mut fragment = ProjectSettingsRaw::default();
            fragment.extend(layer.fields.clone());
            fragment.handle_legacy();
            if kind == ProfileKind::Machine {
                normalize_authored_thumbnails(&mut fragment)?;
            }
            raw.extend(
                fragment
                    .into_entries()
                    .into_iter()
                    .filter(|(key, _)| membership.contains(key.as_str())),
            );
        }
    }
    raw.normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    if kind == ProfileKind::Machine {
        preset_normalization::normalize_machine(&mut raw)?;
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::project::raw_settings::RawConfigValue;

    #[test]
    fn user_filament_one_value_over_six_variant_parent_merges_over_parent_layout() {
        let parent = json!({
            "type": "filament", "name": "Parent Six", "from": "system", "instantiation": "true",
            "version": "2.5.0.0", "filament_id": "P6",
            "filament_extruder_variant": [
                "Direct Drive Standard", "Direct Drive High Flow", "Direct Drive Extra High Flow",
                "Bowden Standard", "Bowden High Flow", "Bowden Extra High Flow"
            ],
            "filament_max_volumetric_speed": ["10", "11", "12", "13", "14", "15"]
        });
        let child = json!({
            "type": "filament", "name": "Child One", "from": "user", "instantiation": "true",
            "version": "2.5.0.0", "filament_id": "P1", "inherits": "Parent Six",
            "filament_extruder_variant": ["Direct Drive Standard"],
            "filament_max_volumetric_speed": ["30"]
        });
        let catalog = Catalog::from_json(
            &json!({
                "vendors": [{
                    "id": "V", "index": {
                        "name": "V", "version": "02.05.00.00", "machine_model_list": [],
                        "machine_list": [], "process_list": [],
                        "filament_list": [{"name": "Parent Six", "sub_path": "filament/parent.json"}]
                    }, "files": {"filament/parent.json": parent}
                }],
                "imports": [{"profiles": [child]}]
            })
            .to_string(),
        )
        .unwrap();
        let parent_position = catalog
            .selectable_position(ProfileKind::Filament, "Parent Six")
            .unwrap();
        let parent_raw =
            resolved_preset_config(&catalog, ProfileKind::Filament, parent_position).unwrap();
        assert_eq!(
            parent_raw.get("filament_max_volumetric_speed"),
            Some(&RawConfigValue::List(
                ["10", "11", "12", "13", "14", "15"]
                    .into_iter()
                    .map(|value| RawConfigValue::Text(value.to_owned()))
                    .collect()
            ))
        );
        let child_position = catalog
            .selectable_position(ProfileKind::Filament, "Child One")
            .unwrap();
        let child_raw =
            resolved_preset_config(&catalog, ProfileKind::Filament, child_position).unwrap();
        assert_eq!(
            child_raw.get("filament_max_volumetric_speed"),
            Some(&RawConfigValue::List(
                ["30"; 6]
                    .into_iter()
                    .map(|value| RawConfigValue::Text(value.to_owned()))
                    .collect()
            ))
        );
    }
}
