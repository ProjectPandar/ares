//! `GCode.cpp:9011-9086`: normal support shared fills keep their order for
//! the second copy of a print object.

use crate::runner::native_stream_case;

#[test]
fn normal_auto_support_second_instance_keeps_shared_fill_order() {
    native_stream_case::check(
        (
            "normal-support-shared-order",
            &[
                "GCode.cpp:7695,8094,9011-9086",
                "Support/SupportCommon.cpp:1693-1762",
                "Support/SupportMaterial.cpp:480-620,1050-1260",
            ],
        ),
        "tree-dome-two-copies",
        include_bytes!(
            "../../../../tests/parity/normal-support-shared-order/tree-dome-two-copies.3mf"
        ),
        "cd13f47cb948b0698db5778ef0ea630327c2ff99b03cc715b779ae3594d98bbb",
        (false, |_, _| {}),
    );
}
