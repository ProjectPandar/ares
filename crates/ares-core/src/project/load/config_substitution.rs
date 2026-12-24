/// One value the 3MF load replaced (`ConfigSubstitution`, `Config.hpp:263-267`): the option key,
/// the wire text it carried and the value it now holds, serialized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigSubstitution {
    pub key: String,
    pub old_value: String,
    pub new_value: String,
}

impl ConfigSubstitution {
    pub(crate) fn new(key: &str, old_value: &str, new_value: &str) -> Self {
        Self {
            key: key.to_owned(),
            old_value: old_value.to_owned(),
            new_value: new_value.to_owned(),
        }
    }
}

