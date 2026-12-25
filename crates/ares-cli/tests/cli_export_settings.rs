use std::path::{Path, PathBuf};

use crate::orca_job_appdir;

#[test]
fn prefers_nonempty_job_appdir_then_versioned_job_appdir_then_fallback() {
    for (primary, versioned, expected) in [
        (Some("primary"), Some("versioned"), "primary"),
        (Some("primary"), None, "primary"),
        (None, Some("versioned"), "versioned"),
        (Some(""), Some("versioned"), "versioned"),
        (Some(""), Some(""), "fallback"),
        (None, None, "fallback"),
    ] {
        let selected = orca_job_appdir::select_job_appdir(
            primary.map(Into::into),
            versioned.map(Into::into),
            "fallback".into(),
        );
        assert_eq!(selected, Path::new(expected), "{primary:?}, {versioned:?}");
    }
    let fallback = PathBuf::from("fallback");
    assert_eq!(
        orca_job_appdir::job_appdir(fallback.clone()),
        orca_job_appdir::select_job_appdir(
            std::env::var_os("ORCA_JOB_APPDIR"),
            std::env::var_os("ORCA_250_JOB_APPDIR"),
            fallback,
        )
    );
}
