use crate::{ConfigOverrides, Project, SavedProjectDiagnostic};

pub(super) type LoadCallbacks<'a> = (
    Option<&'a dyn Fn([i32; 3], [i32; 3])>,
    Option<&'a dyn Fn(SavedProjectDiagnostic)>,
    Option<i32>,
);

pub(super) fn is_saved_project_input(source: &super::ProjectSource<'_>, saved: bool) -> bool {
    saved
        || matches!(
            source.input,
            super::ProjectInput::SavedCliBytes { .. }
                | super::ProjectInput::ReplacementCliBytes { .. }
        )
}

pub(super) fn record_removed_custom_gcodes(
    project: &mut Project,
    removed: Vec<(i32, String)>,
    saved_project_input: bool,
) {
    if !saved_project_input {
        return;
    }
    project.set_saved_load_skip(
        removed
            .into_iter()
            .map(|(plate, extra)| SavedProjectDiagnostic::SkipModifiedGCode { plate, extra })
            .collect(),
    );
}

pub(super) fn push_load_events(
    project: &mut Project,
    preparation: &crate::options::flush_matrix::PreparationContext,
    overrides: &ConfigOverrides,
) {
    project.ensure_saved_load_prefix(preparation, overrides);
    for event in project.saved_project_load_events() {
        project.push_saved_project_diagnostic(event);
    }
}

pub(super) fn flush_pending(
    project: &mut Project,
    callback: Option<&dyn Fn(SavedProjectDiagnostic)>,
) {
    let events = project.take_saved_project_diagnostics();
    if let Some(callback) = callback {
        for event in events {
            callback(event);
        }
    }
}

pub(super) fn flush(project: &mut Project, callback: Option<&dyn Fn(SavedProjectDiagnostic)>) {
    flush_pending(project, callback);
    if let Some(callback) = callback {
        callback(SavedProjectDiagnostic::LoadGroupDone);
    }
}
