use super::{Action, DirectSliceArgs};
use crate::failure::CliFailure;

pub(super) fn only(actions: &[Action]) -> bool {
    !actions.is_empty()
        && actions.iter().all(|action| {
            matches!(
                action,
                Action::Uptodate
                    | Action::LoadDefaultFila
                    | Action::MinSave
                    | Action::Mtcpp
                    | Action::Mstpp
                    | Action::NoCheck
                    | Action::Strict
                    | Action::NormativeCheck
                    | Action::ExportSlicedata
                    | Action::LoadSlicedata
                    | Action::Pipe
            )
        })
}

pub(super) fn load(
    args: &mut DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<Vec<String>, CliFailure> {
    let directory = args.outputdir.clone().unwrap_or_default();
    let orient = crate::orientation::diagnostic(args.effective_orient());
    let loaded = crate::inspect_load::load_with_upward(args, &directory, admission, orient)?;
    crate::orientation::seal();
    #[cfg(target_os = "linux")]
    {
        Ok(loaded.upward.unwrap_or_default())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = loaded;
        Ok(Vec::new())
    }
}
