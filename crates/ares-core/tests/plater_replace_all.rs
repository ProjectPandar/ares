//! Object menu More ▸ Replace all with 3D files (`Plater::priv::replace_all_with_stl`,
//! `Plater.cpp:11988-12103`): selected volumes are matched to the chosen files by their
//! source file name; missing files are skipped with a status line.

use ares_core::{PlaterSession, ReplaceAllOutcome, read_model_file_geometry};

const PAINTED: &[u8] =
    include_bytes!("../../../tests/parity/painted-beam/painted-split-beam-on.3mf");
const TETRA: &[u8] = include_bytes!("../../../tests/parity/irregular-tetrahedron.stl");

#[test]
fn replace_all_matches_by_source_filename_and_reports_missing_files() {
    let mut session = PlaterSession::load(PAINTED.to_vec()).unwrap();
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(volumes[0].source_file(), "base-box.stl");
    assert_eq!(volumes[1].source_file(), "overlay-box.stl");
    let base = read_model_file_geometry("base-box.stl", TETRA).unwrap();
    let overlay = read_model_file_geometry("overlay-box.stl", TETRA).unwrap();
    let files = [
        ("base-box.stl".to_owned(), base),
        ("overlay-box.stl".to_owned(), overlay),
    ];
    let statuses = session
        .replace_all_with_model_files(&[(0, 0), (0, 1)], &files, false)
        .unwrap();
    assert_eq!(statuses.len(), 2);
    assert_eq!(statuses[0].outcome, ReplaceAllOutcome::Replaced);
    assert_eq!(statuses[1].outcome, ReplaceAllOutcome::Replaced);
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(volumes[0].mesh().triangles().len(), 4);
    assert_eq!(volumes[1].mesh().triangles().len(), 4);
    assert_eq!(volumes[0].name(), "base-box.stl");
    assert_eq!(volumes[1].name(), "overlay-box.stl");

    let mut missing = PlaterSession::load(PAINTED.to_vec()).unwrap();
    let only_base = [(
        "base-box.stl".to_owned(),
        read_model_file_geometry("base-box.stl", TETRA).unwrap(),
    )];
    let statuses = missing
        .replace_all_with_model_files(&[(0, 0), (0, 1)], &only_base, false)
        .unwrap();
    assert_eq!(statuses[0].outcome, ReplaceAllOutcome::Replaced);
    assert_eq!(statuses[1].outcome, ReplaceAllOutcome::SkippedMissing);
    assert_eq!(statuses[1].name, "overlay-box.stl");
    assert_ne!(
        missing.project().objects()[0].volumes()[1]
            .mesh()
            .triangles()
            .len(),
        4
    );
}
