# CLI Option, Bed Adaptation, and Transform Parity for `--export-stl`, `--export-stls`, `--info`, and `--inspect-mesh`

## Upstream Source Boundary

In `OrcaSlicer/src/OrcaSlicer.cpp`, `CLI::setup` (`:8203-8252`) and `CLI::run` (`:1366-6425`) run one linear pipeline shared by `--slice`, `--export-3mf`, `--export-settings`, `--export-stl`, `--export-stls`, `--info`, and `--inspect-mesh`:

1. **CLI parsing and early admission** (`OrcaSlicer.cpp:1383-1467, 1677-1749, 8206-8250`; `PrintConfig.cpp:6284-6305`; `Config.hpp:2262-2289`; `Config.cpp:1810-1916`): all print, machine, filament, transform, and action options are parsed regardless of the active action; `--inspect-mesh` rejects incompatible actions (`:1407-1427`), `--clone-objects` checks counts, `--load-filaments`, and 3MF exclusion (`:1677-1690, 1742-1749`), `--nozzle-volume-type` deserializes comma-separated `NozzleVolumeType` enum keys in argv order (rejecting unknown keys and `nil` with `Invalid value for option --nozzle-volume-type`, exit `254`, and no `result.json`), and invalid option values fail with `CLI_INVALID_PARAMS` (`:8244-8249`).
2. **Preset loading, `--uptodate`, CLI overrides, and bed adaptation** (`OrcaSlicer.cpp:1581-1595, 2540-3680, 4158-4284, 4303-4714`): `--load-settings`, `--load-filaments`, `--uptodate*`, `--load-defaultfila`, and CLI print overrides apply to `m_print_config`, followed by `printer_technology` (`:4254-4263`), `m_print_config.validate(true)` (`:4277-4284`), `is_smooth_timelapse` (`:4303-4321`), and `shrink_to_new_bed` / `translate_models` (`:4350-4714`), which re-centers plate instances whenever bed size, printable height, or exclusion area changes.
3. **Transform loop, orient, arrange, and `ensure_on_bed`** (`OrcaSlicer.cpp:4909-5288, 6275-6281`): `repetitions` (`:4938-4959`), `convert_unit` (`:4961-4972`), `orient` (`:4973-5003, 5271-5288`), `arrange` (`:5051-5066, 5619-6273`), `rotate`/`rotate_x`/`rotate_y` (`:5069-5083`), `ground_largest_face`/`ground_face_normal`/`ground_face_point` (`:5084-5141`), `scale` (`:5142-5152`), `repair` (`:5246-5260`), and `ensure_on_bed` (`:6275-6281`) run before the action loop.
4. **Action execution** (`OrcaSlicer.cpp:6297-6412, 8332-8374`; `Model.cpp:2564-2603`): `--info` (`:6335-6340`), `--inspect-mesh` (`:6341-6365`), `--export-stl` (`:6398-6404`), and `--export-stls` (`:6405-6412`) observe the adapted, transformed models across STL, OBJ, AMF, plain 3MF, and saved 3MF inputs.

## Ares Destination Boundary

- **CLI admission and option parsing (`crates/ares-cli/src/args/`, `crates/ares-cli/src/preset_sources.rs`)**:
  - `args/print_options.rs`, `args.rs`, `preset_sources.rs`: admit print/machine/filament CLI overrides for `--export-stl`, `--export-stls`, `--info`, and `--inspect-mesh` across saved 3MF, plain 3MF, STL, OBJ, AMF, and multi-input invocations (including missing positional arguments so upstream file-missing handling runs instead of argument conflict). Validate `--nozzle-volume-type` via `parse_enum_operand` (`NozzleVolumeType::TYPE_KEYS`) with `ArgAction::Append` so invalid keys and `nil` exit `254` with `Invalid value for option --nozzle-volume-type` before model loading on every route, and repeated flags append in argv order.
  - `args/saved_transform.rs`, `args.rs`: admit `--rotate`, `--rotate-x`, `--rotate-y`, `--scale`, `--ground-*`, `--ensure-on-bed`, `--orient`, `--repetitions`, `--skip-objects`, and `--clone-objects` on these four actions, mapping invalid `--scale <= 0`, `--repetitions > 1` without a single plate, and invalid `--clone-objects` combinations to `CLI_INVALID_PARAMS` (`254` + `result.json` `-2`).
  - `export_stl/routes.rs`: remove blanket unsupported-option refusals for `--uptodate*`, `--load-defaultfila`, `--enable-timelapse`, `--export-statistics`, `--mtcpp`, `--filament-*`, and `--nozzle-volume-type`.
- **Saved-project refresh, overrides, and bed adaptation (`crates/ares-cli/src/`, `crates/ares-core/src/`)**:
  - `crates/ares-core/src/profiles/entry/cli_presets/export.rs`, `crates/ares-core/src/profiles/load_settings/project.rs`: forward `ConfigOverrides`, `--uptodate` refresh, and `enable_timelapse` through `into_refreshed_project` / `project_for_3mf_export` so `Project::from_3mf_with_profiles` runs upstream bed adaptation (`shrink_to_new_bed` / `translate_models`) and config validation.
  - `crates/ares-cli/src/export_stl.rs`, `crates/ares-cli/src/inspect_load.rs`, `crates/ares-cli/src/cli_info.rs`, `crates/ares-core/src/project/export_stl/geometry/saved.rs`, `crates/ares-core/src/project_slice/inspect_project.rs`: route saved 3MF inputs through the refreshed, bed-adapted project path rather than bypassing overrides, `--uptodate`, or bed translation.
- **CLI transform execution and `--info` on mesh inputs (`crates/ares-cli/src/export_stl.rs`, `crates/ares-cli/src/cli_info.rs`, `crates/ares-core/src/project/export_stl.rs`)**:
  - Apply `saved_transform.ordered()` (`--rotate*`, `--scale`, `--ground-*`, `--convert-unit`) in argv order, plus `--orient`, `--repair`, and `--ensure-on-bed`, across `--export-stl`, `--export-stls`, and `--info` on saved 3MF, plain 3MF, STL, OBJ, and AMF inputs, printing `[filename]` per object via `ProjectObject::print_info_for_source`.

## Included vs Deferred Behavior

- **Included**:
  - Chain 1: CLI option admission and refusal/exit-code parity for print overrides, `--printer-technology`, invalid CLI config values, `--uptodate*`, `--load-defaultfila`, `--enable-timelapse`, `--export-statistics`, `--mtcpp`, `--filament-*`, `--nozzle-volume-type`, `--repetitions`, `--skip-objects`, `--clone-objects`, and `--scale <= 0` on `--export-stl`, `--export-stls`, `--info`, and `--inspect-mesh`.
  - Chain 2: Applying CLI print/bed overrides, `--uptodate*`, `--enable-timelapse`, and `--load-settings` bed adaptation (`shrink_to_new_bed` / `translate_models`) to saved 3MF `--export-stl`, `--export-stls`, `--inspect-mesh`, and `--info`.
  - Chain 3: Applying argv-ordered `--rotate`, `--rotate-x`, `--rotate-y`, `--scale`, `--ground-*`, `--convert-unit`, `--orient`, and `--ensure-on-bed` to `--export-stl`, `--export-stls`, and `--info` across saved 3MF, plain 3MF, and STL inputs.
  - Chain 4: `--info` on `.obj` and `.amf` inputs (single, multi-object AMF, transforms, `--convert-unit`, `--ground-*`, `--orient`, `--ensure-on-bed`, `--load-settings`, and `--export-stl --info`), plus CLI-time `--nozzle-volume-type` enum-vector parsing and argv-order append parity.
- **Deferred (existing separate gaps, out of scope here)**:
  - Machine switching on BBL projects when the official runtime lacks `BBL/process_full/` JSONs (same behavior on `--slice`).
  - Native `orientation::orient` stdout progress text during `--orient 1`.
  - Equal-area side-plane tie-breaking and floating-point sign noise in `--inspect-mesh` planes after rotation.
  - `--nozzle-volume-type ""` (empty string) crashes Native 2.5.0 with SIGSEGV; Ares does not port that crash.
