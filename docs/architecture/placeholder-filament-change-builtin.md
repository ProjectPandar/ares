# PlaceholderParser `filament_change(expr)` Builtin

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:2484` (`unary_expression` grammar rule):
  ```cpp
  | (kw["filament_change"] > '(' > conditional_expression(_r1) > ')')
      [ px::bind(&MyContext::filament_change, _r1, _1) ]
  ```
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:1871-1879` (`MyContext::filament_change`):
  ```cpp
  static void filament_change(const MyContext* ctx, expr& param)
  {
      if (param.type() == expr::TYPE_EMPTY)
          // Inside an if / else block to be skipped
          return;
      MyContext *context = const_cast<MyContext *>(ctx);
      param.throw_if_deferred();
      context->current_extruder_id = param.as_i();
  }
  ```
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:327, 597-602, 935, 2688-2696`:
  - `expr::as_i()` returns `i()` for `TYPE_INT` and `int(d())` (truncation toward zero) for `TYPE_DOUBLE`.
  - The grammar action does not assign `_val`, leaving it `TYPE_EMPTY`; `expr::to_string2` (`:597-602`) emits an empty string when rendered.
  - `MyContext::current_extruder_id` is scoped to one `PlaceholderParser::process(...)` invocation and governs subsequent bare-vector and legacy bracket lookups in the same template.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/template.rs`: thread `&mut self.filament` from `Renderer` into expression and macro-block evaluation so updates persist across subsequent segments of the same template invocation.
- `crates/ares-core/src/project_slice/gcode_emit/template/macro_block.rs`, `evaluate.rs`, `evaluate/vector.rs`: borrow `&mut usize` in `Block` so `filament_change(expr)` inside `{...}` statement lists updates the active filament for following statements and following template segments.
- `crates/ares-core/src/project_slice/gcode_emit/expression.rs`, `expression/parser.rs`, `expression/parser/call.rs`, `expression/parser/variable.rs`: thread `&mut usize` through `Parser` and handle `"filament_change"` in `Parser::call` (keyword already reserved in `expression/functions.rs`, `template/legacy.rs`, and `template/macro_block/rhs.rs`).

## Included Upstream Behavior

- Parse `filament_change(conditional_expression)` as a single-argument builtin call.
- Inside an inactive branch (`suppressed > 0`), skip side effects and deferred/type checks while still validating syntax.
- When active, reject deferred operands (`throw_if_deferred`) at the argument start offset, convert numeric values with `as_i()` truncation semantics, update the current template invocation's `filament` index, and evaluate to an empty string (`""`).

## Deferred Upstream Behavior

- `MyContext::get_extruder_id()` `filament_map` remapping (`PlaceholderParser.cpp:950-961`) for non-per-filament options remains deferred until `filament_map` is wired into template config evaluation.
- Using `filament_change(...)` directly as a sub-operand inside arithmetic or boolean operators (where C++ leaves `_val` as `TYPE_EMPTY`) is outside this slice.
