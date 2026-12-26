# PlaceholderParser `regex_replace` Boost.Regex Perl Flags and Format Expansion

## Upstream Source Boundary
- **File:** `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp`
- **Functions:** `expr::regex_replace` (`PlaceholderParser.cpp:785-802`), `MyContext::regex_replace` (`:1882-1886`), and the `regex_replace` grammar rule (`:2489-2490`).
- **Upstream behavior:**
  - Compiles `/pattern/` with `boost::regex(re)` default Perl flags (`regex_constants::normal`): byte/ASCII semantics (supporting inline `(?i)` / `(?-i)` / `(?i:...)` case folding), `.` matching newlines (`dot_matches_new_line`), and `^`/`$` matching line boundaries (`multi_line`), while respecting inline overrides such as `(?-s)` and `(?-m)`.
  - Expands the replacement string using Boost `regex_replace` `format_default` (Perl format):
    - `$$` (literal `$`), `$&` / `$0` (whole match), `` $` `` (prefix), `$'` (suffix), `$+` (last numbered capture group when present and matched), `${n}` (braced capture index), and greedy multi-digit `$n` (`$10`, `$11`, `$100` resolve as capture index `n` and expand to empty string when out of range rather than falling back to a 1-digit capture plus trailing digits).
    - Backslash escapes in replacement text (passed via `\\` in a template string literal): `\0`..`\9` (single-digit capture group), `\a`, `\e`, `\f`, `\n`, `\r`, `\t`, `\v`, `\\`, and any other `\c` yielding literal `c`.

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call/regex_replace.rs`: Compiles patterns with `regex::RegexBuilder` (`unicode(false)`, `dot_matches_new_line(true)`, `multi_line(true)`) and implements Boost `format_default` replacement expansion (`$` and `\` sequences).
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call.rs`: Delegates `regex_replace` compilation and replacement expansion to `call::regex_replace`.

## Included vs Deferred Behavior
- **Included:**
  - Boost.Regex default Perl compilation flags (`unicode(false)`, `dot_matches_new_line(true)`, `multi_line(true)`) so inline `(?i)` / `(?i:...)` / `(?-i)` / `(?-s)` / `(?-m)`, multiline `^`/`$`, and dot-across-newline match upstream behavior.
  - Boost `format_default` `$` expansion (greedy multi-digit `$n`, `$+`, `${n}`, `$$`, `$&`, `$0`, `` $` ``, `$'`) and `\` replacement escapes (`\0`..`\9`, control escapes, `\\`, literal `\c`).
- **Deferred:**
  - Backtracking regex constructs (pattern backreferences such as `\1` and lookaround assertions `(?=...)`, `(?!...)`, `(?<=...)`, `(?<!...)`) are intentionally deferred to retain the linear-time `regex` crate (preserving WASM binary footprint and ReDoS immunity without introducing `fancy-regex` or `pcre2`).
