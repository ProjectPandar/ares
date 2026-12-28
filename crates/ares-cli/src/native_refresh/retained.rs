use std::path::Path;

use ares_core::{NativeRefreshFile, ProfileKind};

use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

use super::{RefreshInputs, explicit, list, resource, type_name};

type Retained = (Vec<Option<NativeRefreshFile>>, Vec<Option<String>>);

pub(super) fn load_retained_filaments(
    inputs: &RefreshInputs<'_>,
    bbl: &Path,
    names: &[String],
    replaced: &[bool],
    (resolver, mut log): (&mut explicit::RefreshSources, Option<&mut DiagnosticLog>),
) -> Result<Retained, CliFailure> {
    let files = list(inputs.filaments);
    if files.is_empty() {
        let filaments = names
            .iter()
            .zip(replaced)
            .map(|(name, replaced)| {
                if *replaced {
                    Ok(None)
                } else {
                    resource(inputs, bbl, "filament_full", name)
                }
            })
            .collect::<Result<Vec<_>, CliFailure>>()?;
        return Ok((filaments, vec![None; names.len()]));
    }
    if files.len() != names.len() {
        if let Some(log) = log.as_deref_mut() {
            log.refresh_filament_count(files.len(), names.len());
        }
        return Err(explicit::invalid_parameters_empty(inputs));
    }
    let mut filaments = Vec::with_capacity(files.len());
    let mut ids = vec![None; files.len()];
    for (index, ((path, name), replaced)) in files.into_iter().zip(names).zip(replaced).enumerate()
    {
        if *replaced {
            filaments.push(None);
            continue;
        }
        let direct = match resolver.load_explicit_refresh(inputs, &path) {
            Ok(file) => file,
            Err(error) => {
                if let Some(log) = log.as_deref_mut() {
                    log.refresh_filament_failure(&path, index);
                }
                return Err(error);
            }
        };
        if direct.kind() != ProfileKind::Filament {
            if let Some(log) = log.as_deref_mut() {
                log.refresh_unknown_filament_type(type_name(direct.kind()), &path);
            }
            return Err(explicit::config_error_empty(inputs));
        }
        if direct.name() != name {
            if let Some(log) = log.as_deref_mut() {
                log.refresh_wrong_filament_name(direct.name(), name, index);
            }
            return Err(explicit::config_error_empty(inputs));
        }
        ids[index] = Some(direct.filament_id().to_owned());
        filaments.push(Some(direct));
    }
    Ok((filaments, ids))
}
