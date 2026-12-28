use crate::runner::OrcaRunner;

use super::support::{assert_cli_equal, cube_amf, invoke, new_root};

const CONSTELLATION: &str = r#" <constellation id="0">
  <instance objectid="0"><deltax>15</deltax><deltay>5</deltay><deltaz>0</deltaz><rz>30</rz><scalex>1.2</scalex><scaley>0.8</scaley><scalez>1</scalez><mirrorx>-1</mirrorx></instance>
  <instance objectid="0"><deltax>-15</deltax><deltay>0</deltay><deltaz>0</deltaz><rx>10</rx><ry>20</ry><rz>45</rz><scale>0.5</scale></instance>
 </constellation>
"#;

#[test]
fn amf_constellation_instances_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = new_root("constellation");
    let xml = cube_amf("millimeter", CONSTELLATION);
    let invocation = invoke(
        &runner,
        &root,
        &[("constellation.amf", xml.as_bytes())],
        &["--export-3mf", "out/p.3mf"],
        &["constellation.amf"],
    );
    assert!(invocation.native.status.success(), "constellation native");
    assert_cli_equal("constellation", &invocation);
}

#[test]
fn merged_amf_constellation_keeps_source_offsets() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = new_root("constellation-merged");
    let invocation = invoke(
        &runner,
        &root,
        &[
            ("con.amf", include_bytes!("../fixtures/con.amf")),
            ("sdegen.stl", include_bytes!("../fixtures/sdegen.stl")),
        ],
        &["--outputdir", "out", "--export-3mf", "o.3mf"],
        &["con.amf", "sdegen.stl"],
    );
    assert!(
        invocation.native.status.success(),
        "merged constellation native"
    );
    assert_cli_equal("constellation-merged", &invocation);
}
