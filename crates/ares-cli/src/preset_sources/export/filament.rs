//! Filament preset type and technology checks for the Native-argv reader.

use ares_core::{LoadSettingsFile, LoadedPresetSources};

use super::PresetReadContext;
use crate::{
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{typed_user_inherited, user_preset_not_found},
};

fn file_config_type(json: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let object = value.as_object()?;
    object
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("type"))
        .and_then(|(_, value)| value.as_str())
        .map(str::to_owned)
}

pub(super) fn file_technology(json: &str) -> Option<u8> {
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    #[derive(serde::Deserialize)]
    struct Technology {
        printer_technology: Option<serde_json::Value>,
    }
    let value = serde_json::from_str::<Technology>(json)
        .ok()?
        .printer_technology?;
    ares_core::printer_technology_byte(value.as_str()?)
}

/// Reads `--load-filaments` files and rejects any explicit or resolved non-filament type.
pub(super) fn check_filament_type(
    label: &str,
    json: &str,
    resolved_kind: Option<&str>,
    ctx: &mut PresetReadContext<'_>,
) -> Result<(), CliFailure> {
    let explicit = file_config_type(json);
    if let Some(kind) = explicit.as_deref()
        && !matches!(kind, "machine" | "process" | "filament")
    {
        let file = LoadSettingsFile {
            label,
            json,
            source_identity: None,
        };
        if let Err(error) = file.config_type(&LoadedPresetSources::new()) {
            return Err(slice_error_to_failure(
                error,
                ctx.report,
                #[cfg(target_os = "linux")]
                0,
            ));
        }
    }
    let Some(kind) = resolved_kind.or(explicit.as_deref()) else {
        return Ok(());
    };
    if kind == "filament" {
        return Ok(());
    }
    if typed_user_inherited(json) {
        return Err(user_preset_not_found(
            #[cfg(target_os = "linux")]
            ctx.report,
            label,
        ));
    }
    if let Some(log) = ctx.log.as_deref_mut() {
        log.unknown_config_type_in_filaments(kind, label);
    }
    Err(CliFailure::invalid_preset_file(ctx.report))
}
