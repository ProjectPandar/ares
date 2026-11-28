use crate::SliceError;

use super::super::model_xml::{MATERIAL_NAMESPACE, PRODUCTION_NAMESPACE};

pub(super) fn validate_required_extensions(
    required_extensions: Option<&str>,
    namespace_bindings: &[(Vec<u8>, String)],
) -> Result<(), SliceError> {
    let mut resolved_namespaces = Vec::new();
    for extension in required_extensions
        .unwrap_or_default()
        .split_ascii_whitespace()
    {
        let binding = namespace_bindings
            .iter()
            .find(|(prefix, _)| prefix.as_slice() == extension.as_bytes())
            .map(|(_, namespace)| namespace.as_str());
        let Some(namespace) = binding else {
            return Err(invalid("unsupported required extension"));
        };
        if !matches!(namespace, PRODUCTION_NAMESPACE | MATERIAL_NAMESPACE)
            || resolved_namespaces.contains(&namespace)
        {
            return Err(invalid("unsupported required extension"));
        }
        resolved_namespaces.push(namespace);
    }
    Ok(())
}

fn invalid(reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project model XML: {reason}"))
}
