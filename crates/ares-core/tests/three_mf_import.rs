//! Platform-neutral request and held-model lifecycle contracts.
//! Runtime Native comparisons belong to ares-cli parity coverage.

#[path = "three_mf_import/support.rs"]
mod support;

#[tokio::test]
async fn raw_strategy_mask_reports_deferred_behavior() {
    support::deferred_flags_reported().await;
}

#[tokio::test]
async fn blank_session_opens_project_and_adopts_embedded_presets() {
    support::blank_project_becomes_current().await;
}

#[tokio::test]
async fn imported_profile_settings_use_the_held_model_without_archive_reload() {
    support::profile_view::check().await;
}

#[tokio::test]
async fn imported_project_supplies_current_presets_for_later_geometry() {
    support::blank::project_profiles_feed_geometry().await;
}

#[tokio::test]
async fn blank_geometry_import_requires_current_profile_selection() {
    support::blank_geometry_requires_current().await;
}

#[tokio::test]
async fn geometry_keeps_current_profiles_and_last_write_user_overrides() {
    support::overrides_preserved().await;
}

#[tokio::test]
async fn an_opened_project_keeps_its_settings_over_the_edits_of_the_previous_one() {
    support::opened_project_keeps_its_settings().await;
}

#[tokio::test]
async fn imported_model_slices_without_project_reload() {
    support::imported_model_slices_without_project_reload().await;
}
