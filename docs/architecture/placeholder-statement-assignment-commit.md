# Placeholder Statement Greedy Assignment Commit Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:2335-2338`: the `statement` rule attempts `assignment_statement` before `new_variable_statement` and `conditional_expression`.
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:2425-2440`: `assignment_statement = (variable_reference >> '=') > (...)` matches a `variable_reference` followed by `=` and immediately crosses a Boost.Spirit expectation operator (`>`). Because `>> '='` does not look ahead past `==` or `=~`, any statement beginning with a bare variable reference (plain or indexed) followed by `==` or `=~` commits to `assignment_statement` and aborts with `Parsing error at line N. Expecting tag alternative` (`exit 156`) pointing at the second character (`=` or `~`).
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:1123-1145,2371,2538-2544,2551-2585`: `identifier` excludes `keywords` (`true`, `false`, `and`, `or`, `not`, `if`, `elsif`, `else`, `endif`, `then`, `local`, `global`, `repeat`, `min`, `max`, `int`, `round`, `ceil`, `floor`, `digits`, `zdigits`, `is_nil`, `one_of`, `empty`, `size`, `interpolate_table`, `regex_replace`), `variable_reference` allows an `additive_expression` inside `[...]` and resolves the variable name before `>> '='` (emitting `Not a variable name` when unresolved). Statements starting with keywords (`{true == true}`), parenthesized expressions (`{(layer_height == 0.14) ? 1 : 2}`), literal LHS (`{0.14 == layer_height}`), or non-`=` operators (`!=`, `<`, `>`) do not match `assignment_statement` and evaluate as `conditional_expression`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/template.rs` (`assignment_parts`): stop skipping `next == b'='` when scanning for `variable_reference >> '='`, reject reserved keywords and digit-prefixed names as `variable_reference` identifiers, and allow balanced bracket expressions as vector indices.
- `crates/ares-core/src/project_slice/gcode_emit/template/macro_block/evaluate.rs` (`Block::assign`): after resolving the variable name (`Not a variable name`), reject a right-hand side starting with `=` or `~` with a grammar `ParseFailure` (`"Expecting tag alternative"`) at the exact byte offset of that token.

## Included vs Deferred Behavior

- **Included**:
  - Statement-start `variable_reference == ...`, `variable_reference == ... ? ... : ...`, indexed `variable_reference[expr] == ...`, `{local x = 1; x == 1}`, and `variable_reference =~ ...` committing to assignment and failing with `exit 156` + `Parsing error at line N. Expecting tag alternative` (or `Not a variable name` for unknown identifiers).
  - Preserving `exit 0` parity for keyword LHS (`{true == true}`, `{false == false}`), parenthesized comparisons (`{(var == ...)}`), literal LHS (`{0 == var}`), `!=`/`<`/`>`, and additive-expression vector assignment indices (`a[0 + 1] = 9`).
- **Deferred**:
  - Unrelated malformed custom G-code parse-error diagnostic text differences that already match Native's `exit 156` status (unclosed `{if 1}` condition-before-body ordering, unmatched `{endif}`, `{if 1 + }`, unsupported `/i` regex flags, unreachable `<>` operator, and unterminated string literals in `template/parser.rs` and `expression/*`).

## Temporary Compatibility Shell Replacement

Replaces the `next == b'='` lookahead shortcut and alphanumeric-only index check in `crates/ares-core/src/project_slice/gcode_emit/template.rs::assignment_parts` with upstream's `variable_reference >> '='` grammar boundary and expectation failure in `Block::assign`.
