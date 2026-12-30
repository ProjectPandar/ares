use super::saved_multi_object::check;
use crate::OrcaRunner;
use crate::runner::repo_root;

const SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-texture-displacement/tex-ref.3mf");

/// A saved project with one painted texture-displacement layer on one of two
/// objects (paint_texture_0, Metadata/model_settings.config metadata,
/// Metadata/texture_displacement/<id>.json and <id>_0.png). Native resaves it
/// with fresh volume ObjectBase ids, rewriting the JSON path_in_3mf and the
/// archive member names; the JSON payload, PNG bytes and triangle paint codes
/// are otherwise identical.
#[test]
fn unsliced_saved_texture_displacement_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("texture-displacement");
    assert!(
        repo_root()
            .join("tests/parity/saved-texture-displacement/tex-ref.3mf")
            .is_file()
    );
    check(&runner, &root, SEED);
}
