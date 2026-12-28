use crate::{
    OptionValueKind, ProfileKind, option_definition,
    options::{find_explicit_rule, is_obsolete_input},
};

// Typed config export owns canonical tokens; this raw view only retains input
// presence, nullable slots, and dynamic options not owned by a static group.

// OrcaSlicer.cpp:2800-2804 update_full_config exclusions. This is the CLI
// copy rule, not PresetBundle::full_fff_config's GUI metadata erasure.
pub(in crate::profiles) fn applies(kind: ProfileKind, key: &str) -> bool {
    if matches!(
        key,
        "compatible_prints"
            | "compatible_printers"
            | "model_id"
            | "inherits"
            | "dev_model_name"
            | "name"
            | "from"
            | "type"
            | "version"
            | "setting_id"
            | "instantiation"
    ) {
        return false;
    }
    if is_obsolete_input(key) {
        return false;
    }
    // Legacy rule sources have no option definition, but the typed
    // resolution consumes them from the raw view (`handle_legacy` runs per
    // loaded key upstream, PrintConfig.cpp:8033); admitting them keeps
    // alias/new coexistence resolvable downstream. Defined keys still follow
    // the filament kind filter below, even when they carry a legacy rewrite.
    let definition = match option_definition(key) {
        Some(definition) => definition,
        None => {
            if find_explicit_rule(key).is_none() {
                return false;
            }
            let mut target = key.to_owned();
            let mut value = String::new();
            crate::options::legacy::handle_legacy_scalar(&mut target, &mut value);
            if target.is_empty() {
                return true;
            }
            let Some(definition) = option_definition(&target) else {
                return true;
            };
            definition
        }
    };
    if kind != ProfileKind::Filament {
        return true;
    }
    // OrcaSlicer.cpp:3257-3290 routes filament scalar conditions separately.
    match definition.kind {
        OptionValueKind::Float
        | OptionValueKind::FloatOrPercent
        | OptionValueKind::Percent
        | OptionValueKind::Int
        | OptionValueKind::Bool
        | OptionValueKind::Enum
        | OptionValueKind::String
        | OptionValueKind::Point => false,
        OptionValueKind::Percents
        | OptionValueKind::PercentsNullable
        | OptionValueKind::Bools
        | OptionValueKind::BoolsNullable
        | OptionValueKind::Enums
        | OptionValueKind::EnumsNullable
        | OptionValueKind::Floats
        | OptionValueKind::FloatsNullable
        | OptionValueKind::FloatsOrPercents
        | OptionValueKind::IntsNullable
        | OptionValueKind::Ints
        | OptionValueKind::Strings
        | OptionValueKind::Points
        | OptionValueKind::PointsGroups => key != "filament_settings_id",
    }
}

/// Native bookkeeping writes after preset JSON load (`OrcaSlicer.cpp:3203-3204,
/// 3228-3231, 3377-3380, 3603`): machine/process groups keep the vector length
/// of the loaded source, with the process system column and the first loaded
/// filament column cleared.
pub(in crate::profiles) fn normalize_inherits_group(
    kind: ProfileKind,
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
) {
    use crate::project::raw_settings::RawConfigValue;
    let Some(RawConfigValue::List(values)) = raw.get("inherits_group").cloned() else {
        return;
    };
    let adjusted: Vec<RawConfigValue> = match kind {
        ProfileKind::Machine => vec![RawConfigValue::Text(String::new()); values.len()],
        ProfileKind::Process => values
            .into_iter()
            .enumerate()
            .map(|(index, value)| {
                if index == 1 {
                    RawConfigValue::Text(String::new())
                } else {
                    value
                }
            })
            .collect(),
        ProfileKind::Filament => return,
    };
    raw.insert("inherits_group".to_owned(), RawConfigValue::List(adjusted));
}
