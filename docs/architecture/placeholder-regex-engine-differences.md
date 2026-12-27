# PlaceholderParser Regex Engine Differences from Boost.Regex

## Upstream Source Boundary
- **File:** `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp`
- **Call sites:** `regex_op` (`PlaceholderParser.cpp:749-778`), `one_of_test` / `one_of_test_regex` (`:804-842`), and `regex_replace` (`:785-802`), all using Boost.Regex (`SLIC3R_REGEX_NAMESPACE::regex` with default Perl syntax).
- **Ares boundary:** `crates/ares-core/src/project_slice/gcode_emit/expression/regex.rs` uses the linear-time `regex` crate with byte semantics, dotall, and multiline flags; it does not add a backtracking engine.

## Included Compatibility Translation
Before compiling, the shared regex boundary escapes the syntax that the `regex` crate reads differently from Boost.Regex but is unambiguous to translate:
- A `{` that does not begin a valid quantifier (`{n}`, `{n,}`, `{n,m}`) is escaped as a literal `\{`, and an unmatched `}` is escaped as `\}` (so `/a{/`, `/{b}/`, and `/a{,2}/` match Boost's literal braces).
- Inside a character class, `[` is escaped as `\[`, `&&` and `~~` are escaped to literal `\&\&` / `\~\~`, and `--` is rejected as a compilation failure (matching Boost's invalid class-range error).
- `{n}` quantifiers, normal character classes, `\x{...}` escapes, and all other patterns remain untouched.

## Remaining Deferred Differences
- **Ares refuses, Native works:**
  - `\Q...\E` quoting.
  - `\Z` (end-of-string-or-before-final-newline anchor; the `regex` crate has `\z` but not Boost's `\Z`).
  - Pattern backreferences (`\1`, etc.) and look-around assertions (`(?=...)`, `(?!...)`, `(?<=...)`, `(?<!...)`), deferred to keep the linear-time engine.
- **Ares silently gives a different result:**
  - Possessive quantifiers such as `a?+` (Boost matches differently from the `regex` crate's greedy interpretation).
  - Repeated quantifiers such as `a**` (Boost rejects; `regex` accepts).
  - Python-style named groups `(?P<n>...)` (Boost rejects; `regex` accepts).
  - Empty alternatives and empty lazy matches (`(|a)`, `a|`, `a*?`) where Boost's empty-match iteration/replacement differs from `regex::replace_all`.
  - `^`/`$` line anchors next to `\r` (`a$` on `a\r\nb`, `^b` on `a\rb`), where Boost treats `\r` as a line terminator and `regex` only recognizes `\n`.
- **Diagnostics:** Boost's detailed message after `"Regular expression compilation failed"` is intentionally not reproduced; Ares emits the shared prefix and caret.
