# PlaceholderParser Brace Scanning Across String and Regex Literals

## Upstream Source Boundary
- **File:** `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp`
- **Grammar rules:**
  - `macros` (`PlaceholderParser.cpp:2174-2177`) and `if_else_output` (`PlaceholderParser.cpp:2179-2182`) parse expressions inside `{...}` directly via Boost.Spirit rules, so `}` characters inside string literals or regular expression literals are consumed by those literal rules rather than terminating the enclosing `{...}` block or `{if ...}` / `{elsif ...}` directive.
  - String literal rule (`PlaceholderParser.cpp:2501-2502`): `'"' > *((utf8char - '\\' - '"') | ('\\' > char_)) > '"'`.
  - Regular expression literal rule (`PlaceholderParser.cpp:2553`): `'/' > *((utf8char - '\\' - '/') | ('\\' > char_)) > '/'`, accepted after `=~` / `!~` (`:2408-2413`), as the second argument of `regex_replace(...)` (`:2489-2490`), and as pattern arguments of `one_of(...)` (`:2508-2519`).

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/template/brace.rs`: Shared closing-brace scanner that mirrors upstream's string literal and regex-position scanning rules while keeping `/` as division in ordinary arithmetic positions.
- `crates/ares-core/src/project_slice/gcode_emit/template.rs`: `compile_text` uses `brace::find_closing_brace` instead of naive `.find('}')` when slicing `{...}` placeholder and inline macro bodies.
- `crates/ares-core/src/project_slice/gcode_emit/template/parser.rs`: `directive_end` delegates to `brace::find_closing_brace` so `{if ...}` and `{elsif ...}` conditions containing `}` inside string or regex literals are not truncated prematurely.

## Included vs Deferred Behavior
- **Included:**
  - Skipping double-quoted string literals (honoring `\\` and `\"` escapes) when locating the closing `}` of `{...}` expressions, inline macro blocks (`{local s = "{x}"; s}`), and `{if ...}` / `{elsif ...}` directives.
  - Skipping `/.../` regex literals (honoring `\/` and `\\` escapes) in all upstream regex-accepting positions (`=~`, `!~`, `one_of` pattern arguments, `regex_replace` second argument) so quantifiers such as `{2}` or `{2,3}` do not terminate the enclosing `{...}` block.
  - Preserving `/` as a division operator outside regex-accepting positions.
- **Deferred:**
  - No changes to legacy `[var]` bracket expansion or `=~`/`!~` evaluation semantics.

## Template Directive Scanner
- **Upstream Source Boundary:** `PlaceholderParser.cpp:2174-2182,2501-2502,2516-2526`. `macros` / `if_else_output` scan template text for top-level `{if ...}` / `{elsif ...}` / `{else}` / `{endif}` directives, while every ordinary `{...}` expression is consumed as a whole expression block. Therefore directive keywords or braces inside a string literal of an ordinary placeholder (e.g. `{"{if true}A{endif}"}`, `{"{else}"}`, `{"{endif}"}`) are plain string content, not template directives.
- **Ares Destination Boundary:** `crates/ares-core/src/project_slice/gcode_emit/template/parser.rs` (`next_directive`). When a `{` does not open a recognized directive (or an inline macro `{if ... then ...}`), the scanner steps over the entire placeholder expression with `brace::find_closing_brace` before continuing the directive search.
- **Included:** Ordinary `{...}` expressions containing directive-looking text in strings/regex literals pass through as literal expression content; nested braces inside string/regex literals do not split or terminate the surrounding template block.
- **Deferred:** No changes to `=~`/`!~` evaluation semantics, legacy `[var]` expansion, or unclosed-string diagnostics.
