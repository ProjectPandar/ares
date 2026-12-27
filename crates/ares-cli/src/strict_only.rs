#[cfg(target_os = "linux")]
use crate::result_json;
use crate::{args, failure::CliFailure};

pub(super) fn run(
    args: &mut args::DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    args.diagnostics.startup_version();
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    #[cfg(not(target_os = "linux"))]
    let _ = &report;
    #[cfg(target_os = "linux")]
    let upward = crate::compatible_machine::admitted_upward(admission)?;
    if !args.inputs.is_empty() {
        let _ = crate::inspect_load::load(
            args,
            &output,
            admission,
            crate::orientation::diagnostic(args.orient == Some(1)),
        )?;
    }
    crate::direct_stl::repetitions::admit(args, &report)?;
    if args.help {
        crate::args::print_help();
    }
    #[cfg(target_os = "linux")]
    result_json::write_action_result(
        &report,
        (0, "Success."),
        (0, args.strict_enabled()),
        &upward,
        &[],
    );
    Ok(())
}
