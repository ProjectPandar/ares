# Boost property_tree CDATA, Numeric References and Option Errors

## Upstream Boundary

- `boost/property_tree/detail/xml_parser_read_rapidxml.hpp:59-68` (Boost 1.84): `node_data` and `node_cdata` both append their text to the current `ptree` node data; CDATA does not create a child node. A value split by CDATA and text is joined, including two CDATA sections or leading whitespace.
- `boost/property_tree/detail/rapidxml.hpp:1650-1668`: numeric references use the hexadecimal digit table for the decimal form as well (`code = code * 10 + digit`, letters 10–15), accumulate in a 64-bit `unsigned long` that wraps at 2^64, and `insert_coded_character` runs before checking for the terminating `;`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3053-3106` and `Config.cpp:618-622`: layer-range option values are applied through `DynamicPrintConfig::set_deserialize`; a refused value throws `Invalid value provided for parameter <key>: <text>`.

## Rust Destination

- `crates/ares-core/src/project/property_tree/parser.rs` (`push_node`): empty-name CDATA nodes append to the parent's value instead of becoming children.
- `crates/ares-core/src/project/property_tree/entities.rs` (`expand_reference`, `insert_coded_character`): hexadecimal digit table for both numeric forms, 64-bit wrapping accumulation, and invalid-character refusal before the `;` check.
- `crates/ares-core/src/project/layer_config_ranges.rs` (`LayerConfigRange::decode`): failed option deserialization reports Native's `Invalid value provided for parameter <key>: <value>` text with the decoded XML value.

## Included Behavior

- `Metadata/layer_config_ranges.xml` option values using `<![CDATA[0.2]]>`, `0.<![CDATA[2]]>`, `<![CDATA[0.]]>2`, two adjacent CDATA sections, or leading whitespace with CDATA slice like Native.
- `0.&#4C;` decodes as `0.4`; `&#4294967352;` in option value, `min_z` and `top_z` exits 250 with `<unspecified file>(LINE): invalid numeric character entity`; `&#99999999999` without a semicolon also reports `invalid numeric character entity`.
- An option value decoded to `&#50;` exits 250 with `Invalid value provided for parameter layer_height: &#50;`.

## Deferred Behavior

- Boost property_tree syntax and structure rules already covered by the property-tree reader remain unchanged.
