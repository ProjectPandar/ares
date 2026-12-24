use super::{Catalog, Scope};
use crate::{ProfileKind, SliceError};

/// `PresetBundle.cpp:7856–7899`: validate every newly installed printer against its vendor.
pub(super) fn validate_vendor_printers(
    catalog: &Catalog,
    first_position: usize,
) -> Result<(), SliceError> {
    for (position, record) in catalog.records.iter().enumerate().skip(first_position) {
        let Scope::Vendor(scope) = record.scope else {
            continue;
        };
        if record.kind != ProfileKind::Machine
            || (record.document.instantiation.as_deref() == Some("false")
                && catalog.vendor_ids[scope] != "Template")
        {
            continue;
        }
        // Leave unresolved config chains to the existing source resolver.
        let Ok((model, variant)) = catalog.printer_identity(position) else {
            continue;
        };
        let reason = match (model.as_str(), variant.as_str()) {
            ("", _) => "can not find printer_model",
            (_, "") => "can not find printer_variant",
            _ => match catalog.vendor_models[scope]
                .iter()
                .find(|entry| entry.id == model)
            {
                None => "can not find printer model in vendor profile",
                Some(entry) if !entry.variants.contains(&variant) => {
                    "can not find printer_variant in vendor profile"
                }
                Some(_) => continue,
            },
        };
        return Err(SliceError::InvalidPresetFile(
            crate::PresetFileFailure::Message(format!("{}: {reason}", record.document.name)),
        ));
    }
    Ok(())
}
