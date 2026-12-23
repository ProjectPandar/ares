use std::fmt;

use super::SliceError;

// Print.cpp:1955–1970 prefixes each error with its model object's name.
pub(super) fn write_empty_first_layers(
    f: &mut fmt::Formatter<'_>,
    object_names: &[String],
) -> fmt::Result {
    for (index, name) in object_names.iter().enumerate() {
        if index != 0 {
            writeln!(f)?;
        }
        if !name.is_empty() {
            write!(f, "{name}: ")?;
        }
        f.write_str("One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.")?;
    }
    Ok(())
}

impl SliceError {
    /// Default CLI_NO_SUITABLE_OBJECTS reason (OrcaSlicer.cpp:220).
    pub const EMPTY_PLATE_REASON: &'static str = "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume.";

    pub(crate) fn model_read(error: Self) -> Self {
        Self::ModelRead(Box::new(error))
    }
}
