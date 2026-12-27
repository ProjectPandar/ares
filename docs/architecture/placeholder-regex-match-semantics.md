# PlaceholderParser Regex Match Semantics and Errors

## Upstream Source Boundary
- **File:** `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp`
- **Functions/rules:** `expr::regex_op` (`PlaceholderParser.cpp:749-778`), `expr::regex_matches` / `regex_doesnt_match` (`:780-781`), `expr::one_of_test` / `one_of_test_regex` (`:804-842`), and the `one_of_list` grammar (`:2508-2519`).
- **Upstream behavior:**
  - `=~`, `!~`, `one_of` literal regexes and dynamic `~` patterns all compile with Boost.Regex default Perl flags (`regex_constants::normal`): byte/ASCII semantics, `.` matching newlines, and `^`/`$` matching line boundaries (with inline flag overrides).
  - `regex_op` requires the left operand to be a string; a non-string left operand fails with `"Left hand side of a regex match must be a string."` at the left operand position (skipped in inactive branches).
  - Regex comparison uses whole-subject `regex_match` (equivalent to anchoring the whole subject, independent of the pattern's multiline `^`/`$` behavior), not substring search.
  - A regex compilation failure throws an expectation failure at the pattern range with message `"Regular expression compilation failed: ..."`; Ares preserves the `"Regular expression compilation failed"` prefix and caret position while leaving Boost's appended diagnostic detail out of scope.

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/expression/regex.rs`: Shared byte-oriented `regex::bytes::RegexBuilder` compilation with `.unicode(false)`, `.dot_matches_new_line(true)`, `.multi_line(true)`, plus whole-subject anchoring (`\A(?:pattern)\z`) for `regex_match`-style operations.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser.rs`: `parse_compare` validates the left operand type, reports compilation failures at the pattern offset, and `regex_is_match` uses the shared full-match compiler/cache.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call.rs`: `one_of` regex patterns share the same full-match compiler.

## Included vs Deferred Behavior
- **Included:** Boost.Regex default Perl flags for `=~`, `!~`, and `one_of` regex patterns; whole-subject `regex_match` semantics; left-operand string requirement and error message; compilation-failure caret at the pattern.
- **Deferred:** Boost error detail text after `"Regular expression compilation failed"`; Boost-vs-`regex` engine syntax/semantics differences (see `docs/architecture/placeholder-regex-engine-differences.md`).
