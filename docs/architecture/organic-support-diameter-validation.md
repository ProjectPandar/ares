# Organic support diameter validation

## Upstream scope

Ares `print/validate/extrusion_width.rs` ports the per-object height and width
bounds inside `Print::validate` at OrcaSlicer 2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `src/libslic3r/Print.cpp:1524-1781`).
The support block immediately before the per-object height checks is missing:
`Print.cpp:2598-2665`.

The block runs for each `PrintObject` whose `has_support_material()` is true.
`Print.hpp:506-511` defines:

- `has_support` = `enable_support || enforce_support_layers > 0`
- `has_raft` = `raft_layers > 0`
- `has_support_material` = `has_support || has_raft`
- `is_tree` is true for `tree(auto)` and `tree(manual)` (`PrintConfig.hpp:382-385`)

The organic diameter checks run only when `is_tree` is true and
`support_style` is `organic` or `default` (`Print.cpp:2620-2624`).

## Organic error branches

The width used by the three checks is a binary32 `extrusion_width` equal to
`std::min(support_material_flow(object).width(),
support_material_interface_flow(object).width())` (`Print.cpp:2635-2637`,
`Flow.cpp:239-278`). Each flow uses `support_line_width` when its raw value is
positive and falls back to `line_width` otherwise, resolves its nozzle from
`support_filament` or `support_interface_filament`, and converts a
`FloatOrPercent` width using that nozzle; zero non-percent width resolves to
the nozzle diameter for support roles. The flow height is the object
`layer_height` and does not change `width()`.

`EPSILON` is double `1e-4` (`libslic3r.h:57`). The configured diameters are
doubles, so the binary32 `extrusion_width` is promoted to double before the
subtraction and comparison. In order, the checks are:

1. `tree_support_tip_diameter < extrusion_width - EPSILON`
   -> `Organic support tree tip diameter must not be smaller than support material extrusion width.`
2. `tree_support_branch_diameter_organic < 2. * extrusion_width - EPSILON`
   -> `Organic support branch diameter must not be smaller than 2x support material extrusion width.`
3. `tree_support_branch_diameter_organic < tree_support_tip_diameter`
   -> `Organic support branch diameter must not be smaller than support tree tip diameter.`

The first failing check determines the error text. Native maps these errors to
exit code 205 and writes the bare message plus newline to stderr.

### Reachability of the 2x-width branch

`tree_support_branch_diameter_organic` has option range `[1, 10]`. At the
default support and line width `0.42`, the threshold is
`2 * float(0.42) - 1e-4 = 0.8399999738 < 1`, so no value in the option range
can reach the 2x-width branch with default widths.

The branch is reachable by changing `support_line_width` within its permitted
bounds. For example:

```
--tree-support-branch-diameter-organic 1
--tree-support-tip-diameter 0.8
--support-line-width 0.6
```

`support_line_width = 0.6` is within `[0, 1000]` and passes the extrusion-width
bounds (`> layer_height 0.2`, `<= 5 * nozzle 0.4`). Both support flows have
binary32 width `0.6`. The tip check passes (`0.8 >= 0.6`), the branch/tip check
passes (`1 >= 0.8`), and the 2x-width check fails:
`1 < 2 * float(0.6) - 1e-4 = 1.1999000477`. Native returns exit 205 with the
2x-width message.

## Warning sites and CLI observability

The same upstream block contains five `warn(...)` sites:

1. Organic supports with `tree_support_wall_count > 1` and a base pattern other
   than hollow (`none`) or `default`.
2. Organic supports with the `lightning` base pattern.
3. Non-tree supports with the `lightning` base pattern.
4. Non-tree supports with the hollow (`none`) base pattern.
5. `!has_support()` objects containing a support-enforcer volume or painted
   support-enforcer facets.

On repository fixtures, each warning is emitted only through
`BOOST_LOG_TRIVIAL(warning) << "got warnings: " << ...` (`OrcaSlicer.cpp:7044`).
It appears only in a warning-level diagnostic log: `--debug 2` writes
`00000.log` by default or the file named by `--logfile`. None of the warnings
changes `stderr`, `result.json` (including its warning fields), or G-code, and
the default CLI run does not emit warning-level log lines. Therefore none of
these five sites is observable on the CLI output surfaces in scope, and none
is ported here. No Ares-only warning channel is added.

The two `#if 0` blocks at `Print.cpp:2600-2609` and `2612-2616` are dead
upstream code and are not ported.

## Ares boundary and coverage

The organic error checks belong in `print/validate/extrusion_width.rs` for
both applied project validation (`applied`) and flat settings validation
(`flat`), reusing the existing support flow resolution in
`project_slice/perimeters/flow/support.rs`. Non-organic support styles and
normal support types are not subjected to the organic checks.

Coverage lives in
`crates/ares-cli/tests/orca_parity/print_validation/organic_support.rs`:

- `tip01` and `tip5`: compare live Native exit code and stderr with the
  validated project and slice outcomes, including absence of G-code.
- the reachable 2x-width row above.
- a non-organic control using `--support-style grid` with the same tree
  diameters, where Native slices and normalized G-code equals the Ares
  output.
