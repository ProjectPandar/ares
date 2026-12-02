# Nullable references and string patterns in custom G-code

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) parses both constructs in `src/libslic3r/PlaceholderParser.cpp::unary_expression` (`:2495–2496`):

- `is_nil(variable_reference)` bypasses `variable_value`, whose ordinary scalar/vector conversion rejects a nil option. `MyContext::is_nil_test` (`:1492–1521`) inspects a nullable scalar or selected vector element. A vector must have an index and cannot be empty; an out-of-range index selects element zero. `variable_reference` (`:2538–2545`), `store_variable_index` (`:1148–1165`) and `evaluate_index` (`:1851–1858`) use an integer index, map negative indices to zero and ignore a scalar's index after parsing it. Skipped branches do not perform this evaluation.
- `one_of(subject, patterns…)` accepts an exact string expression, `~` followed by a string expression, or a slash-delimited regular expression (`:2508–2519`). `expr::one_of_test` and `one_of_test_regex` (`:804–842`) require string operands, use a full-string match for regular expressions, and do not test further patterns once one matches. Later expressions still parse and can themselves fail to evaluate. An omitted or empty pattern list yields false; the grammar permits optional separators between patterns and a trailing comma.

Both Prusa CORE One INDX HF machine presets inherit `fdm_machine_common_coreone_indx.json:48–50`. The tool-change template checks the retract override with `is_nil`; the layer template reads the export-owned `used_tools` and tests against the global material regex with `one_of`. Native invokes these templates via its ordinary tool transition, tower tool transition, and layer change (`GCode.cpp:11344–11358,1470,6140–6142`). The one-tool control need not exercise either expression. In a multi-tool export Ares recognizes both function names but dispatches them as ordinary evaluated arguments; the layer expression also fails at the standalone `~` token.

## Rust destination and scope

1. Give `is_nil` its own variable-reference path in `crates/ares-core/src/project_slice/gcode_emit/expression/parser/{call,variable}.rs`, before the ordinary lookup-to-defined-value conversion. Preserve configuration and scoped variable lookup, diagnostics and index rules at that reference boundary. Native resolves the full configuration as an external context (`PrintBase.hpp:393`, `PlaceholderParser.cpp:993–1002`), even though the G-code config dump omits nil options (`GCode.cpp:8371`). Include those nullable values in the Ares template context without changing the serialized dump. Ordinary variable reads still reject undefined values.
2. Parse `one_of` patterns in the placeholder lexer/expression parser, using the existing regex matching boundary where applicable. The `~` marker only belongs to an inline pattern in `one_of`; it is not a general unary operator. Keep the established binary match operators and normal division behaviors. Neither profile identities nor particular template variable names belong in the grammar. Do not change the regex engine, general expression grammar, template call sites, global lifetime or tower implementation.

This excludes Native CLI manual-map compatibility validation and its raw short-vector indexing. The INDX fixtures use complete per-dock extruder/flow vectors and an explicit allowed mask where five tools are needed; neither the vendor presets nor their templates are rewritten. Template compatibility does not change the allowable printer mapping.

## Verification

- Whole-output paired slicing with a synthetic project: indexed nil and non-nil values, integer fallback and a skipped probe, with separate CLI rejection cases for invalid references. Compare `one_of` exact, dynamic and literal regex patterns, full matches vs substrings, empty lists and first-match behavior through the same public slicing seam.
- Paired whole-output stock INDX controls: one cube each on 4T and 8T; two 4T cubes with tower off and on; five 8T cubes on distinct logical tools with an explicit admissible map. Use Native-generated synthetic inputs and verify actual depositing tools, presence or absence of the tower, and full G-code equality with unchanged normalization. Stock machine start, layer, tool-change and finish templates must come from the pinned preset tree unchanged.
- Run the focused cases and neighboring placeholder/custom-template cases against both official and seeded Native. Preserve input and output artifacts outside the repository; no Native output is committed.
