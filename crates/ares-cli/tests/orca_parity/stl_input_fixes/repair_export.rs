use super::support::{assert_cli_equal, invoke, new_root};

const TWO_SHELLS: &[u8] = include_bytes!("../fixtures/two_shells.stl");

#[test]
fn repaired_stl_export_uses_volume_mesh_placement() {
    for (case, extra) in [
        (
            "repair",
            &["--repair", "--export-stl", "--outputdir", "out"][..],
        ),
        ("plain", &["--export-stl", "--outputdir", "out"][..]),
    ] {
        let (runner, root) = new_root(case);
        let invocation = invoke(
            &runner,
            &root,
            &[("two_shells.stl", TWO_SHELLS)],
            extra,
            &["two_shells.stl"],
        );
        assert!(
            invocation.native.status.success(),
            "{case}: {}",
            String::from_utf8_lossy(&invocation.native.stderr)
        );
        assert_cli_equal(case, &invocation);
    }
}
