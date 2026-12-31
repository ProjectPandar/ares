use super::{Admission, admit_first};
use crate::failure::CliFailure;

pub(crate) fn admit_slice(args: &crate::SliceArgs) -> Result<Admission, CliFailure> {
    if args.options.is_some() {
        return Ok(Admission::none());
    }
    let report = args.outputdir.as_ref().map(|dir| dir.join("result.json"));
    let report = report.as_deref().unwrap_or_else(|| args.output());
    let exports = crate::export_stl::requested(args);
    let legacy_model_read = args.selection.is_none() && !exports && args.inputs.len() == 1;
    let mut admission = admit_first(
        &args.inputs,
        (
            args.allow_newer_file,
            args.project_actions.normative_check,
            legacy_model_read,
        ),
        Some(report),
        None,
    )?;
    if exports || args.inputs.len() > 1 {
        let selection = args.selection.and_then(|plate| u32::try_from(plate).ok());
        admission.load_inputs(
            &args.inputs,
            (selection, report, None),
            |path| {
                if !exports {
                    crate::project_checks::ensure_supported_input(path)?;
                }
                Ok(())
            },
            |_, _, _| Ok(()),
        )?;
    }
    Ok(admission)
}
