use crate::options::registry::{OptionDefinition, OptionValueKind, option_metadata};
use crate::project::raw_settings::RawConfigValue;

/// `Config.hpp:945-949,1126-1129,1466-1470,2277-2280`: non-nullable numeric,
/// bool and enum vectors throw on a `nil` element during `load_from_json`,
/// which aborts the preset load before preset resolution.
pub(crate) fn non_nullable_vector_nil_error(
    definition: &OptionDefinition,
    value: &RawConfigValue,
) -> Option<String> {
    if option_metadata(definition.key).is_some_and(|metadata| metadata.nullable) {
        return None;
    }
    if !matches!(
        definition.kind,
        OptionValueKind::Bools
            | OptionValueKind::Enums
            | OptionValueKind::Floats
            | OptionValueKind::FloatsOrPercents
            | OptionValueKind::Ints
            | OptionValueKind::Percents
    ) {
        return None;
    }
    fn contains_nil(value: &RawConfigValue) -> bool {
        match value {
            RawConfigValue::Text(text) => text.split(',').any(|item| item.trim() == "nil"),
            RawConfigValue::List(items) => items.iter().any(contains_nil),
            _ => false,
        }
    }
    contains_nil(value).then(|| "Deserializing nil into a non-nullable object".to_owned())
}
