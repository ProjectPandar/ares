use super::support::Runner;
use super::t647_cases::archive_cases;
use super::t647_errors::error_cases;
use super::t647_followup::{followup_cases, run as run_followup};
use super::t647_zip::run_cases;

#[test]
fn miniz_archive_oddities_match_native() {
    let Some(runner) = Runner::from_env("t647-archive") else {
        return;
    };
    let mut cases = archive_cases();
    cases.extend(error_cases());
    run_cases(&runner, cases);
}

#[test]
fn miniz_optional_members_and_member_names_match_native() {
    let Some(runner) = Runner::from_env("t647-followup") else {
        return;
    };
    run_followup(&runner, followup_cases());
}
