# PlaceholderParser `regex_replace(subject, /pattern/, replacement)` Builtin

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:2489-2490` (`unary_expression` grammar rule) and `:2550` (`regular_expression`):
  ```cpp
  | (kw["regex_replace"] > '(' > conditional_expression(_r1) [_val = _1] > ',' > regular_expression > ',' > conditional_expression(_r1) > ')')
      [ px::bind(&MyContext::regex_replace, _r1, _val, _2, _3) ]
  ```
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:785-802` (`expr::regex_replace`):
  ```cpp
  static void regex_replace(expr &subject, IteratorRange &pattern, expr &replacement)
  {
      if (subject.type() == TYPE_EMPTY)
          // Inside an if / else block to be skipped
          return;
      subject.throw_if_deferred();
      if (subject.type() != TYPE_STRING)
          subject.throw_exception(L("regex_replace() first parameter must be a string."));
      try {
          std::string re(++ pattern.begin(), -- pattern.end());
          std::string result = SLIC3R_REGEX_NAMESPACE::regex_replace(
              subject.s(), SLIC3R_REGEX_NAMESPACE::regex(re), replacement.to_string());
          subject.set_s(std::move(result));
      } catch (SLIC3R_REGEX_NAMESPACE::regex_error &ex) {
          boost::throw_exception(qi::expectation_failure<Iterator>(
              pattern.begin(), pattern.end(),
              spirit::info("*" + Slic3r::format(_u8L("Regular expression compilation failed: %1%"), ex.what()))));
      }
  }
  ```
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:1882-1886` (`MyContext::regex_replace`):
  ```cpp
  static void regex_replace(const MyContext *ctx, expr &subject, IteratorRange &pattern, expr &replacement)
  {
      expr::regex_replace(subject, pattern, replacement);
      ctx->mark_deferred(subject);
  }
  ```

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/lexer.rs`: extend lexer parenthesized-group tracking with `RegexReplaceSubject` and `RegexReplacePattern` so the second argument `/pattern/` lexes as `Token::PatternRegex` while `/` in the first and third arguments still lexes as `Token::Slash` (including nested `regex_replace(...)` calls).
- `crates/ares-core/src/project_slice/gcode_emit/expression/functions.rs`: add `"regex_replace"` to `FUNCTION_KEYWORDS` (already reserved in `template/legacy.rs` and `template/macro_block/rhs.rs`).
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call.rs`: parse `regex_replace(subject, /pattern/, replacement)`, skip evaluation when suppressed (`suppressed > 0`), reject deferred or non-string `subject` at `subject.start`, run unanchored regex replacement with Boost/ECMAScript `$&`, `$$`, `` $` ``, `$'`, `$n`/`${n}` substitution, and mark the resulting `Operand` via `Deferred::of(&value)`.

## Included Upstream Behavior

- Three-argument `regex_replace(conditional_expression, /regular_expression/, conditional_expression)` syntax and nested calls.
- Division operator `/` inside the first and third arguments.
- Suppressed inactive ternary branch skips side effects and runtime checks.
- Deferred subject rejection (`throw_if_deferred`) and non-string subject rejection (`"regex_replace() first parameter must be a string."`) with caret at `subject.start`.
- Unanchored global replacement with capture group references (`$1`, `$2`, `${n}`), whole-match (`$&`, `$0`), prefix/suffix (`` $` ``, `$'`), and escaped dollar (`$$`).
- `replacement` formatted via `to_string` (accepting numbers, booleans, strings, and deferred placeholders).
- Deferred propagation on the result (`ctx->mark_deferred(subject)` / `Deferred::of`): deferred output can be printed and is rejected if subsequently used in arithmetic or comparisons.

## Deferred Upstream Behavior

- Exact C++ `boost::regex_error::what()` diagnostic wording for malformed regex patterns (Ares reports regex compilation failure at the pattern offset using Rust `regex`).
- Boost Perl-specific extensions unavailable in Rust `regex` (lookaround assertions and backreferences inside patterns).
