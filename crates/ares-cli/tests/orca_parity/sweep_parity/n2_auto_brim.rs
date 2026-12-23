use super::{K1, N3MAX10, compare_stock_model};

use crate::runner::OrcaRunner;

#[test]
fn n2_stock_3dbenchy_k1_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_stock_model(&runner, "n2-k1-3dbenchy", K1, "3DBenchy.drc");
}

#[test]
fn n2_stock_3dbenchy_n3max10_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_stock_model(&runner, "n2-n3max10-3dbenchy", N3MAX10, "3DBenchy.drc");
}
