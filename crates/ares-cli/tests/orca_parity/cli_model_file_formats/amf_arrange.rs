use crate::runner::OrcaRunner;

use super::support::{assert_cli_equal, invoke, new_root, presets};

#[test]
fn arranged_amf_constellation_matches_native_order_and_layout() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = include_bytes!("../fixtures/con.amf");
    for (name, route) in [
        (
            "arrange-export",
            &["--arrange", "1", "--slice", "0", "--export-3mf", "o.3mf"][..],
        ),
        ("auto-slice", &["--slice", "1"][..]),
    ] {
        let root = new_root(name);
        let presets = presets(&root, "presets", "Creality", "Creality Ender-3 0.4 nozzle");
        let mut arguments = vec![
            "--load-settings",
            presets.settings.as_str(),
            "--load-filaments",
            presets.filaments.as_str(),
            "--outputdir",
            "out",
        ];
        arguments.extend_from_slice(route);
        let invocation = invoke(
            &runner,
            &root,
            &[("con.amf", input)],
            &arguments,
            &["con.amf"],
        );
        assert!(
            invocation.native.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&invocation.native.stderr)
        );
        assert_cli_equal(name, &invocation);
    }
}
