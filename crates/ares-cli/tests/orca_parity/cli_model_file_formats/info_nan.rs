use crate::runner::OrcaRunner;

use super::support::{assert_cli_equal, box_stl, invoke, new_root};

#[test]
fn info_nonfinite_stl_numbers_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, first_x) in [("inf", f32::INFINITY), ("huge", 1e30)] {
        let root = new_root(&format!("info-{name}"));
        let input = box_stl(first_x);
        let invocation = invoke(
            &runner,
            &root,
            &[("model.stl", &input)],
            &["--info"],
            &["model.stl"],
        );
        assert!(invocation.native.status.success(), "{name}");
        let stdout = String::from_utf8_lossy(&invocation.native.stdout);
        if name == "huge" {
            assert!(
                stdout.contains("volume = -nan"),
                "fixture did not produce Native negative NaN: {stdout}"
            );
        }
        assert_cli_equal(name, &invocation);
    }
}
