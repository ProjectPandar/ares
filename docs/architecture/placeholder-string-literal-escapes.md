# PlaceholderParser String Literal Escape Unescaping and Validation

## Upstream Source Boundary
- **File:** `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp`
- **Function:** `FactorActions::string_` (`PlaceholderParser.cpp:2185-2218`)
- **Upstream behavior:**
  - When `ctx->skipping()` is active (e.g., an untaken ternary arm `false ? "\t" : "ok"`), string literal escape validation is skipped and an empty/skipped expression value is returned.
  - When active (`!ctx->skipping()`), including non-short-circuiting boolean expressions such as `false and ("\t" == "x")`, only four escape sequences are valid inside double-quoted string literals:
    - `\r` → carriage return (`'\r'`)
    - `\n` → line feed (`'\n'`)
    - `\"` → double quote (`'"'`)
    - `\\` → backslash (`'\\'`)
  - Any other `\x` escape (such as `\t`, `\1`, `\0`, `\a`, `\/`, `\&`) throws `"Invalid escape sequence"` (`rc=156`) with the error caret pointing at the backslash.

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/lexer.rs`: `read_string` preserves the raw slice inside `"..."` (keeping `\` escape pairs intact) instead of eagerly dropping backslashes and turning `\n`/`\r` into literal `'n'`/`'r'`.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/string_escape.rs`: Unescapes `\r`, `\n`, `\"`, `\\` and returns `(backslash_offset, "Invalid escape sequence")` for any unrecognized escape.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser.rs`: `parse_primary` skips escape validation when `self.suppressed > 0` and invokes `string_escape::unescape_string_literal` when `self.suppressed == 0`, reporting failures via `self.fail(...)` so the caret points at the invalid backslash.

## Included vs Deferred Behavior
- **Included:**
  - Exact upstream unescaping of `\r`, `\n`, `\"`, `\\` in active string literals (fixing newline output in string expressions, `regex_replace` subjects/replacements, and `one_of` subjects).
  - Rejection of invalid escape sequences with `"Invalid escape sequence"` and exact backslash caret offset in active expressions (including non-short-circuiting `false and ...`).
  - Preserving skipped-branch tolerance inside inactive ternary arms (`false ? "\t" : "ok"`).
- **Deferred:**
  - No changes to `ConfigOptionString::deserialize` (`unescape_string_cstyle`) or legacy `[var]` expansion.
