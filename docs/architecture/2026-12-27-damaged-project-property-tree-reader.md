# Damaged Project PropertyTree XML Reader

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3053-3106,2718-2773,3414-3475`: `layer_config_ranges.xml`, `cut_information.xml` and `custom_gcode_per_layer.xml` are parsed with `boost::property_tree::read_xml` (`boost/property_tree/detail/rapidxml.hpp`, `xml_parser_read_rapidxml.hpp`, Boost 1.84) and read through `get<T>` / `get_child`.
- RapidXML rules: only a UTF-8 BOM is skipped; the declaration is ignored and no decoding is performed; a NUL byte ends the document; text after the root, `--` in comments, DOCTYPE, duplicate attributes, `<`/control characters in values, lone `&`, unknown `&foo;`, `&#0;`, `&#1;`, `&#xFFFF;`, unlimited depth/attributes are accepted; parse refusals carry `<unspecified file>(LINE): TEXT` where LINE is newlines before the error plus one; missing children throw `No such node (...)`.
- `bbs_3mf.cpp:8044`: an exported range with no options is written as `<range min_z="..." max_z="..."/>`.

## Rust Destination

- `crates/ares-core/src/project/property_tree.rs` + `property_tree/{parser,entities}.rs`: byte-oriented port of RapidXML `xml_document::parse<parse_comment_nodes>` and the Boost property_tree node construction, with exact parser error positions and tree accessors.
- `project/layer_config_ranges.rs`, `project/cut_information.rs`, `project/plate_custom_gcodes.rs`: consume the ported tree directly (no `decode_xml_bytes` and no Expat validation); layer-range output writes self-closing empty ranges.
- `crates/ares-cli/src/failure/report.rs`: carry custom-G-code, layer-range and cut-information details through `invalid_model_input_detail` (exit 250).

## Included Behavior

- Encoding declarations are ignored; UTF-8 BOM accepted; UTF-16 BOM/no-BOM refusals match `(1): expected <` / `expected element name`; quirks and error details match Native for all three parts.

## Deferred Behavior

- No behavior beyond the three property_tree readers changes.
