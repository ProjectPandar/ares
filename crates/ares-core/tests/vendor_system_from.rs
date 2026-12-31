//! A vendor bundle preset is system-scoped whatever its file says in `from`;
//! the direct command-line path still refuses the uppercase spelling.
//! `OrcaSlicer.cpp:2262-2268`, `PresetBundle.cpp:614-688`.

use ares_core::{PresetInheritanceSource, preset_inheritance_source};
use serde_json::json;

#[test]
fn vendor_system_from_marker_is_a_system_source() {
    for from in ["system", "System"] {
        let file = json!({
            "type": "machine",
            "name": "Vendor Printer",
            "from": from,
            "inherits": "Vendor Parent",
            "instantiation": "true"
        })
        .to_string();
        assert_eq!(
            preset_inheritance_source(&file).unwrap(),
            Some(PresetInheritanceSource::System),
            "from={from}"
        );
    }
}
