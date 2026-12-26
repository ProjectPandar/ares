# Placeholder Non-ASCII7 Skipper Gate

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:2127-2147` (`ascii_char_skipper_parser::parse`):
  Skips ASCII whitespace (`' '`, `'\t'`, `'\r'`, `'\n'`) and throws `SyntaxErrorException("Non-ASCII7 characters are only allowed inside text blocks and string literals, not inside code blocks.")` whenever the next byte has its high bit set (`(*first & 0x80) != 0`).
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:2291-2311` (`phrase_parse` + `text_block` / `double_quoted_string` / `regex`):
  `phrase_parse` invokes the skipper before the grammar (at template start) and between tokens inside `{...}` code blocks, while `qi::lexeme` inside `text_block`, `double_quoted_string`, and `regex` bypasses the skipper and permits arbitrary UTF-8 bytes.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/template/parser.rs` (`parse`):
  After skipping leading ASCII whitespace (`' '`, `'\t'`, `'\r'`, `'\n'`), reject any leading non-ASCII byte (`!byte.is_ascii()`) with the upstream `Non-ASCII7` error report at `parser.offset` (covering both G-code hooks and `filename_format` templates).
- `crates/ares-core/src/project_slice/gcode_emit/lexer.rs` (`tokenize`) and `crates/ares-core/src/project_slice/gcode_emit/expression.rs` (`operand`, `evaluate`):
  Use the upstream ASCII-only whitespace set (`' ' | '\t' | '\r' | '\n'`) in `tokenize` and return a dedicated `NonAscii7(offset)` lex error for any non-ASCII character outside `"..."` string literals and `/.../` regex literals, preserving UTF-8 inside string literals and regexes.

## Included vs Deferred Behavior

- **Included:**
  - Rejecting leading non-ASCII7 bytes at template start (immediately or after leading ASCII whitespace) with exit code `156` and the upstream diagnostic message.
  - Rejecting non-ASCII7 characters (including non-ASCII whitespace such as U+00A0) inside `{...}` expression blocks outside string and regex literals.
  - Allowing UTF-8 inside literal text blocks (after at least one ASCII character), `"..."` string literals, and `/.../` regex literals.
- **Deferred:**
  - Exact Boost.Spirit grammar expectation wording on unrelated malformed expressions (already matching exit code `156` with Ares's recursive-descent parser).
