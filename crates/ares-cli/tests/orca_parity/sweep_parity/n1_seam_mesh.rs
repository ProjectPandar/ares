use super::{K1, N3MAX10, compare_stock_model};

use crate::runner::OrcaRunner;

#[test]
fn n1_stock_orca_cube_k1_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_stock_model(&runner, "n1-k1-orca-cube", K1, "OrcaCube_v2.drc");
}

#[test]
fn n1_stock_orca_cube_n3max10_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_stock_model(&runner, "n1-n3max10-orca-cube", N3MAX10, "OrcaCube_v2.drc");
}
