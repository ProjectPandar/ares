# PlaceholderParser Regex Expectation Messages

## Upstream Source Boundary
- **File:** `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp`
- **Rules/functions:** `regex_replace` grammar (`PlaceholderParser.cpp:2489-2490`), `MyContext::tag_to_error_message` (`:2020-2050`), and `process_error_message` (`:1731-1770`).
- **Upstream behavior:**
  - Boost.Spirit expectation failures use `>` operators and report the failing token position with the grammar separator `.` (e.g. `Parsing error at line 1. ...`).
  - The `regular_expression` tag maps through `tag_to_error_message` to `"Expecting a regular expression."`; a non-regex second argument of `regex_replace` therefore fails at that argument with this message and the caret on the offending token (e.g. `{regex_replace("5", "5", "x")}`).
  - A missing comma expectation in the `regex_replace` rule reports the unmapped literal-char expectation tag (`"Expecting tag literal-char"`) at the offending token (e.g. `{regex_replace("5", /5/)}` caret on `)`).

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call.rs`: `regex_replace` peeks for `Token::PatternRegex` before consuming it and reports `"Expecting a regular expression."` at the current token; missing commas report `"Expecting tag literal-char"` at the current token.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser.rs`: `expected_token` records the failing token index so `template/error.rs` renders the upstream caret and grammar separator.

## Included vs Deferred Behavior
- **Included:** Exact message and caret for the `regular_expression` expectation and missing literal-char commas in `regex_replace`.
- **Deferred:** Boost's appended regex compilation diagnostic detail after `"Regular expression compilation failed"`, and unclosed string/regex diagnostics outside this expectation path.
