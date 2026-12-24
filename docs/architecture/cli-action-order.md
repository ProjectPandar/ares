# Ordered command-line actions

Upstream OrcaSlicer v2.5.0 parses every CLI option with
`DynamicConfig::read_cli` (`Config.cpp:1784-1922`). The key is appended to
`opt_order` only at its first occurrence (`Config.cpp:1867-1869`); a later
occurrence still updates the value: vectors append (`Config.cpp:1873-1892`),
scalars, strings, and booleans take the last value (`Config.cpp:1900-1918`).
`CLI::setup` then walks `opt_order` once and classifies each key into
`m_actions` when it belongs to `CLIActionsConfigDef` (`PrintConfig.cpp:12711-12895`)
or into `m_transforms` when it belongs to `CLITransformConfigDef`
(`PrintConfig.cpp:12896-13044`), preserving that first-occurrence order
(`OrcaSlicer.cpp:8202-8226`). Everything else stays in `m_config` and is read
directly before the loops.

The action loop is `OrcaSlicer.cpp:6297-6460`; `slice` is an action inside it
(`:6441`). The loop is therefore the owner of all action positions and all
state that only becomes true when its action is reached:

| action key | state set when reached | read later |
|---|---|---|
| `help` | prints help and continues (`:6298-6303`) | stdout |
| `load_slicedata` | `load_slicedata = true`, `load_slice_data_dir`; refuses `export_slicedata` or `duplicate_count > 0` (`:6306-6325`) | plate load before slicing (`:7093-7113`) |
| `export_settings` | writes the current print config to file or stdout (`:6326-6334`) | immediate |
| `info` | prints model info and continues (`:6335-6340`) | stdout |
| `inspect_mesh`, `inspect_paint` | prints JSON and returns success (`:6341-6393`) | immediate return |
| `mtcpp`, `mstpp` | sets the plate triangle/time limits (`:6394-6397`) | slice precheck (`:6610-6647`), plate loop (`:7253-7273`) |
| `export_stl`, `export_stls` | exports models as STL (`:6398-6412`) | immediate |
| `export_3mf` | sets `export_to_3mf` and `export_3mf_file` (`:6423-6425`) | after the action loop (`:7340-7370`, `:8061-8087`) |
| `no_check` | sets the slice-local flag (`:6426-6427`) | validation and warning handling inside slice (`:6986-7174`) |
| `strict` | no loop work; read globally before the loop (`:1389`) | report and warning policy |
| `normative_check` | no loop work; read globally before the loop (`:1577-1580`) | project load |
| `export_slicedata` | `export_slicedata = true`, `export_slice_data_dir`; refuses `load_slicedata` (`:6433-6440`) | cache write inside each plate after G-code (`:7245-7261`) |
| `slice` | sets `plate_to_slice` from the last `--slice` value (`:6443`) | plate selection and slicing |
| `pipe`, `uptodate`, `load_defaultfila`, `min_save` | no loop work; read globally before the loop (`:1582-1639`) | pipe writer, load refresh, filament default, 3MF save |

`flush_and_exit` (`OrcaSlicer.cpp:487-499`) stops all later actions. Thus an
action after `--slice` cannot affect that slice, an action before a failing
slice already produced its output, and the conflict checks between
`load_slicedata` and `export_slicedata` fire when the second action is reached.
If `slice` stands between them, the slice runs first and the conflict is
reported afterwards with the completed plate report. The same rule applies to
`load_slicedata` with `repetitions` (`duplicate_count > 0` at `:6315`).

Options read before the loop keep their global meaning regardless of position:
`strict` and the strict/`no_check` pair (`:1389-1397`), the inspect admission
checks (`:1407-1450`), the `--export-settings -` stdout conflict (`:1453-1467`),
the `slice` value (`:1573-1575`), `normative_check` (`:1577-1580`), `uptodate`
(`:1582-1585`), `load_defaultfila` (`:1587-1590`), `min_save` (`:1591-1594`),
`enable_timelapse` (`:1595-1598`), `allow_rotations` (`:1599-1603`),
`skip_modified_gcodes` (`:1605-1609`), `skip_useless_pick` (`:1610-1614`),
`allow_newer_file` (`:1615-1618`), `allow_mix_temp` (`:1619-1622`),
`export_statistics` (`:1624-1626`), and `pipe` (`:1628-1639`). Transforms are
collected in `m_transforms` and applied before the action loop at
`OrcaSlicer.cpp:4901`; their own order is a separate list.

## Ares boundary

`crates/ares-cli/src/args/action_order.rs` owns one ordered action list built
from the first occurrence of each action key in argv. Every before-first-slice
decision and every conflict timing is a method on that list. The existing
`DirectSliceArgs` fields keep only the parsed last value. Clap accepts repeated
options with last-value semantics (`args_override_self`), and the ordered list
uses the first occurrence position, matching `Config.cpp:1867-1918`.

The direct STL, saved-project and plain-project slice routes read the list:
`export_slicedata` and `load_slicedata` affect a slice only when they stand
before the first `slice`; `mtcpp`, `mstpp` and `no_check` apply only when they
stand before it; `export_settings`, `info`, `export_stl`, `export_3mf` and
`help` use their ordered positions; `load_slicedata`/`export_slicedata` and
`load_slicedata`/`repetitions` conflicts report before or after slicing from
the conflict position. `help` prints at its action position, so a later failed
slice suppresses it and its order relative to `info` is kept. The `slice`
subcommand uses the same ordered list.

## Included and deferred

Included: the ordered action list and first/last semantics for repeated
options; before-first-slice gating for cache load/export, triangle/time limits
and `no_check`; conflict timing for load/export and load/repetitions; `help`
position relative to slice and `info`; scalar last-value parsing for repeated
`--outputdir` and `--arrange`; control coverage that pre-loop options
(`pipe`, `uptodate`, `min_save`, `load_defaultfila`, `normative_check`,
`strict`) and the pre-loop conflict checks keep working behind `--slice`;
`export_3mf` before/after `--slice` archive and embedded G-code equality.

Deferred: combined export action dispatch (two export actions or `export_stls`
with `slice`); the help text wording difference; the saved-project `--info`
text on 3MF slice routes; export-3MF option refusals and archive parity owned
by the 3MF export work; configuration/preset content differences; transform
route admission with `--export-stl` (measured, not changed); repeated
`--load-filaments` per-filament vector expansion (the parser already appends,
the remaining difference is config composition); diagnostic log content;
inspect-mesh JSON formatting; progress-pipe record timing; statistics sidecar
bytes; plain 3MF export-settings bytes; and output-directory error wording.
