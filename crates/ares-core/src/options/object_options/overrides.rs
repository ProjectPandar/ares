use serde::{
    Deserialize,
    de::value::{BorrowedStrDeserializer, Error as ValueError},
};

use crate::SliceError;

use super::{
    FloatOrPercent, ObjectOptionOverrides, OrcaBool, OrcaFloat, OrcaFloatOrPercentsNullable,
    OrcaFloatsNullable, OrcaInt, OrcaString, Percent, ProcessBrimType, ProcessExtraBridgeLayer,
    ProcessGapFillTarget, ProcessInfillPattern, ProcessInternalBridgeFilter,
    ProcessPerimeterGenerator, ProcessSeamPosition, ProcessSlicingMode, ProcessSupportBasePattern,
    ProcessSupportInterfacePattern, ProcessSupportStyle, ProcessSupportType, object_option_fields,
};

fn deserialize_value<'de, T>(key: &str, value: &'de str) -> Result<T, SliceError>
where
    T: Deserialize<'de>,
{
    match T::deserialize(BorrowedStrDeserializer::<ValueError>::new(value)) {
        Ok(parsed) => Ok(parsed),
        Err(error) => Err(SliceError::InvalidInput(format!(
            "invalid Orca object option {key}: {error}"
        ))),
    }
}

macro_rules! implement_object_option_overrides {
    ($($field:ident => $key:literal: $ty:ty = $default:expr),* $(,)?) => {
        impl ObjectOptionOverrides {
            pub(crate) fn accepts_key(key: &str) -> bool {
                matches!(key, $($key)|*)
            }

            pub(crate) fn deserialize_known_field(
                &mut self,
                key: &str,
                value: &str,
            ) -> Result<bool, SliceError> {
                match key {
                    $($key => {
                        let parsed: $ty = deserialize_value(key, value)?;
                        self.$field = Some(parsed);
                        Ok(true)
                    }),*
                    _ => Ok(false),
                }
            }

            /// Erases `key` (`DynamicConfig::erase`); false when no field holds it.
            pub(crate) fn erase_known_field(&mut self, key: &str) -> bool {
                match key {
                    $($key => self.$field = None,)*
                    _ => return false,
                }
                true
            }

            pub(crate) fn apply_to_process(&self, target: &mut crate::options::ProcessObjectSourceOptions) {
                $(if let Some(value) = &self.$field {
                    target.$field = value.clone();
                })*
            }
        }
    };
}

object_option_fields!(implement_object_option_overrides);
