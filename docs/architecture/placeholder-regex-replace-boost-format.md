# PlaceholderParser `regex_replace` Boost.Regex Formatting

## Upstream Source Boundary
- **Files:**
  - `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp`: `expr::regex_replace` (`:785-802`), `MyContext::regex_replace` (`:1882-1886`), and the `regex_replace` grammar rule (`:2489-2490`).
  - Boost.Regex `basic_regex_formatter` (`boost/regex/v5/regex_format.hpp`): `format_all` (`:202-279`), `format_perl` (`:281-367`), `handle_perl_verb` (`:370-488`), `format_escape` (`:489-598`), `put` (`:742-779`), and `cpp_regex_traits::toi` (`boost/regex/v5/cpp_regex_traits.hpp:891-914`).
- **Upstream behavior:**
  - `boost::regex_replace` is called with the default match flags (`format_default == format_perl == 0`): only `$` (Perl formatting) and `\` (escape formatting) are interpreted; `format_sed`/`format_all` extensions are inactive.
  - Patterns compile with Boost.Regex default Perl flags: byte/ASCII semantics (inline `(?i)` / `(?-i)` / `(?i:...)` supported), dot matching newlines, and `^`/`$` matching line boundaries, while respecting inline overrides such as `(?-s)` and `(?-m)`.
  - `format_perl` implements:
    - `$$` (literal `$`), `$&` / `$0` (whole match), `` $` `` (prefix), `$'` (suffix), `$+` (last numbered group), `$+{name}` (named group), `$MATCH`, `$PREMATCH`, `$POSTMATCH`, `$LAST_PAREN_MATCH`, `$LAST_SUBMATCH_RESULT`, `$^N`, and braced/plain numbered groups `${n}` / `$n`.
    - Number parsing uses `toi` (locale stream parsing): leading blanks and a sign are skipped, parsing stops at `,` (thousands separator in the C locale), hexadecimal/octal radices honor C++ stream syntax, overflow/unparsable input fails, and a negative result triggers literal `$` fallback plus Perl-verb lookup.
    - Braced group numbers must close with `}` (blank padding accepted, e.g. `${ 1}`); a plain `$n` consumes the full decimal token greedily (out-of-range groups expand to empty).
    - `$^N` and `${^N}` differ: `$^N` is a Perl verb, while `${^N}` is not a verb because the braced form strips only spaces/number and then sees `^` as a failed braced number.
  - `handle_perl_verb` recognizes the uppercase verbs without braces and, when braced, consumes the closing `}`; the `^N` verb is recognized only in the unbraced form (`$^N`).
  - `format_escape` implements:
    - `\a`, `\f`, `\n`, `\r`, `\t`, `\v`, `\e` and `\cX` (`X % 32`).
    - `\xHH` (up to two hex digits) and `\x{HH...}` (hex value in braces; invalid/malformed forms emit literal text).
    - Case conversion state machine (`\u`, `\l` next character; `\U`, `\L` persistent; `\E` restore copy) applied per output byte through `put`, including literal text, control characters, and capture expansions.
    - Single-digit `\1`..`\9` capture references; `\0` enters the octal escape path (`toi` reads one decimal digit first, then re-reads up to four octal digits starting at that digit), producing a raw byte (e.g. `\0101` -> `A`; `\0` alone -> NUL).
    - Unrecognized `\c` emits literal `c`; a trailing `\` emits `\`.

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call/regex_replace.rs`: Compiles patterns with `regex::bytes::RegexBuilder` (`unicode(false)`, `dot_matches_new_line(true)`, `multi_line(true)`) and delegates replacement expansion to the formatter module.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call/regex_replace/format.rs`: Byte-oriented port of Boost `basic_regex_formatter` (`format_all`/`format_perl`/`format_escape`/`handle_perl_verb`, case-conversion output state, and `toi`).
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call.rs`: Delegates `regex_replace` compilation and formatting to `regex_replace`.

## Included vs Deferred Behavior
- **Included:**
  - Boost.Regex default Perl compilation flags (`unicode(false)`, `dot_matches_new_line(true)`, `multi_line(true)`) so inline `(?i)` / `(?i:...)` / `(?-i)` / `(?-s)` / `(?-m)`, multiline `^`/`$`, and dot-across-newline match upstream behavior.
  - Complete default (`format_perl`) replacement formatting: `$` forms/verbs/named groups, blank/sign/comma-aware number parsing, octal/hex/control/case escapes, and NUL output.
- **Deferred:**
  - Backtracking regex constructs (pattern backreferences such as `\1` and lookaround assertions `(?=...)`, `(?!...)`, `(?<=...)`, `(?<!...)`) are intentionally deferred to retain the linear-time `regex` crate (preserving WASM binary footprint and ReDoS immunity without introducing `fancy-regex` or `pcre2`).
  - Regex-engine syntax/semantics differences between Boost and the `regex` crate are documented separately in `docs/architecture/placeholder-regex-engine-differences.md`.
