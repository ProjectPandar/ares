pub(crate) fn refresh_base(
    embedded_raw: &crate::project::raw_settings::ProjectSettingsRaw,
    profile: &super::SelectedProfile<'_>,
) -> crate::project::raw_settings::ProjectSettingsRaw {
    let mut base = embedded_raw.clone();
    let filament_keys: std::collections::BTreeSet<&String> = profile
        .filament_raws
        .iter()
        .flat_map(|raw| raw.entries().map(|(key, _)| key))
        .collect();
    for (key, value) in profile.profile_raw.entries() {
        let dynamic = matches!(
            key.as_str(),
            "different_settings_to_system"
                | "inherits_group"
                | "compatible_machine_expression_group"
                | "compatible_process_expression_group"
        );
        if filament_keys.contains(key) || dynamic {
            continue;
        }
        base.insert(key.clone(), value.clone());
    }
    base
}
