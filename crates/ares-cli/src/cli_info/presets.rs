use std::path::Path;

use crate::{CliFailure, args::DirectSliceArgs};

pub(super) fn log_standalone_vendors(
    args: &mut DirectSliceArgs,
    source: Option<&ares_core::UpwardMachineSource>,
    #[cfg(target_os = "linux")] report: &Path,
) -> Result<(), CliFailure> {
    if args.inputs.len() == 1
        && let Some(source) = source
    {
        if args.uptodate {
            let refresh = crate::native_refresh::load_for_project(
                crate::native_refresh::RefreshInputs {
                    datadir: args.datadir.as_deref(),
                    resources_dir: None,
                    settings: args.uptodate_settings.as_deref(),
                    filaments: args.uptodate_filaments.as_deref(),
                    #[cfg(target_os = "linux")]
                    output: report,
                },
                source,
                Some(&mut args.diagnostics),
            )?;
            args.diagnostics.project_vendors(
                Some(source),
                (&[], &[], None),
                (Some(&refresh), None),
                None,
            );
            args.diagnostics.variant_misses(Some(&refresh));
        } else {
            args.diagnostics
                .project_vendors(Some(source), (&[], &[], None), (None, None), None);
        }
    } else if args.uptodate {
        args.diagnostics.uptodate_missing_variants(true, true);
    }
    Ok(())
}
