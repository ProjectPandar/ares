//! `GCode.cpp:9011-9086`: shared support fills are chained locally per
//! instance and remain unchanged for later copies.

use crate::runner::native_stream_case;

#[test]
fn painted_tree_support_second_instance_keeps_shared_fill_order() {
    native_stream_case::check(
        (
            "tree-support-painted-shared-order",
            &[
                "GCode.cpp:7695,8094,9011-9086",
                "Support/TreeSupport.cpp:1174-1178,1250-1268",
            ],
        ),
        "fixed-scarf-painted-two-copies",
        include_bytes!(
            "../../../../tests/parity/tree-support-painted-shared-order/fixed-scarf-painted-two-copies.3mf"
        ),
        "b65e7cbad5fdbf0282b0080ce236b9027d12913a4564873e55741e63dbaba579",
        (false, |_, _| {}),
    );
}
