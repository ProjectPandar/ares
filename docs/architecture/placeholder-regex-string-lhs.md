# Strict String-Only LHS for Placeholder Regex Operators (`=~` / `!~`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:754-782` (`expr::regex_op`, `expr::regex_matches`, `expr::regex_doesnt_match`)

Upstream `expr::regex_op` requires `lhs.type() == TYPE_STRING`; any non-string left-hand operand (integer, float, or boolean) throws `"Left hand side of a regex match must be a string."` at the LHS token position (`rc=156`), except while skipping an inactive conditional branch (`lhs.type() == TYPE_EMPTY`).

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/expression/parser.rs`
  - In `Parser::parse_compare`, enforce `Value::String` on the left-hand operand of `Token::RegexMatch` (`=~`) and `Token::RegexNotMatch` (`!~`) before calling `regex_is_match`, honoring `self.suppressed > 0` for inactive branches and failing via `self.fail((left.start, "Left hand side of a regex match must be a string."))` otherwise.
- `crates/ares-cli/tests/orca_parity/runner/placeholder_type_errors.rs`
  - Verify `int`, `float`, and `bool` left-hand operands on `=~` and `!~` fail with `rc=156` and the exact upstream error text matching Native 2.5.0.

## Included and Deferred Behavior

- **Included:** Strict string-only LHS type check for `=~` and `!~` across active and inactive conditional branches.
- **Deferred:** Boost.Regex vs Rust `regex` diagnostic wording differences on malformed regex pattern syntax (`PlaceholderParser.cpp:773-777`) remain deferred (both already return `rc=156`).

## Existing Scaffolding

`expression/parser.rs:101-118` previously called `left.value.as_string()` unconditionally on `RegexMatch` and `RegexNotMatch`, coercing integers, floats, and booleans to strings instead of rejecting them. This change matches `PlaceholderParser.cpp:761-766`.
