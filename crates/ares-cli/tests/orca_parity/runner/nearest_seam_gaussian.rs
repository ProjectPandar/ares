//! `SeamPlacer.cpp:44–48,784–785,930–941`: nearest seam distance Gaussian.

use super::{ExportedCase, OrcaRunner};
use sha2::{Digest, Sha256};

#[test]
fn dumbbell_nearest_seam_preserves_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = include_bytes!(
        "../../../../../.generated-fixtures/tests/parity/validation/tiq2-dumbbell-long-loop.3mf"
    );
    assert_eq!(
        Sha256::digest(project)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        "cff0d4b04c4861acf1aa1f6ee701d4acfc9fbe3a7c9f306ac12d03131d45fc95"
    );
    let project_path = runner.work.join("input.3mf");
    std::fs::write(&project_path, project).unwrap();
    let output_dir = runner.work.join("native");
    std::fs::create_dir(&output_dir).unwrap();
    let case = runner
        .rerun_reference(&ExportedCase {
            label: "nearest-seam/dumbbell-gaussian".into(),
            project: project.to_vec(),
            project_path,
            output_dir,
        })
        .unwrap();
    let outcome = crate::compare_case(&case);
    assert_eq!(
        outcome.status, "PASS",
        "{}; artifacts: {:?}",
        outcome.detail, outcome.artifacts
    );
}
