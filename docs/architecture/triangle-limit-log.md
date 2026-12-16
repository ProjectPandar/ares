# Triangle-limit diagnostic log

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) checks the cumulative model-part triangle count while iterating plate objects in `src/OrcaSlicer.cpp:6631-6642`. When `max_triangle_count_per_plate` is nonzero and the running count exceeds it, `OrcaSlicer.cpp:6639` emits at error severity:

```text
plate <index+1>: triangle count <count> exceeds the limit:<limit>
```

It then records `CLI_TRIANGLE_COUNT_EXCEEDS_LIMIT` (`-59`) and exits before validation, slicing, or G-code/archive publication. `BOOST_LOG_TRIVIAL(error)` writes to the file sink (`00000.log` by default), not stderr; `--debug 0` suppresses the record. Direct STL slicing already emits this record in `crates/ares-cli/src/direct_stl/plates.rs`.

## Rust boundary

- `crates/ares-cli/src/diagnostics.rs::project_slice_error` handles `SliceError::TriangleCountExceedsLimit { count, limit }` with `DiagnosticLog::error`, formatting the exact upstream line for the one-based plate index. `DiagnosticLog::record` appends the record's single line feed.
- The arm belongs only in `project_slice_error`, used by the saved-route selected and all-plates failure conversion. The direct STL `slice_failure` path keeps its existing record and must not emit a duplicate.
- Return code, stderr, report JSON, and publication behavior are unchanged.

## Included and deferred

Included: saved-route `-59` log bytes for the first plate and a later plate; at-limit, after-slice, omitted-limit, and `--debug 0` controls; and the `--bridge-line-width` witness showing `-59` precedes validation and emits only the triangle record.

Selected saved `--mtcpp` argument and exit behavior is specified in
[Saved selected-plate triangle limit](cli-saved-selected-mtcpp.md).
Deferred: triangle-count geometry and predicates; report, stdout, stderr,
and exit-code changes; other diagnostics.

## Verification

Compare Native and Ares on Native-resaved projects with triangle limits rejecting plate 1 and plate 2, an at-limit success, `--debug 0`, and a `--bridge-line-width 50%` witness. Check exit code, stderr, cwd `00000.log` bytes, report JSON, and `out` inventory in both modes.
