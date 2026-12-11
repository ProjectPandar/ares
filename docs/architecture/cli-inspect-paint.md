# CLI `--inspect-paint` action

## Owning upstream boundary

This slice follows OrcaSlicer v2.5.0 at commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

The option boundary is `src/libslic3r/PrintConfig.cpp:12873`: `inspect_paint` is a `coBool` action definition next to `inspect_mesh` (`:12862`). Its tooltip promises a structured JSON summary of every painted layer (supports, seam, MMU colour, fuzzy skin) already stored on the loaded model, then exit.

The CLI admission boundary is `src/OrcaSlicer.cpp:1431-1447`:

- `--inspect-paint` is a terminal action. The compatible action set is the inspection action itself plus `uptodate`, `load_defaultfila`, `min_save`, `mtcpp`, `mstpp`, `no_check`, `normative_check`, and `pipe`.
- Every other action is rejected before model work with `--inspect-paint cannot be combined with --<action>` (underscores in the action name become dashes), `CLI_INVALID_PARAMS` is recorded, and the process terminates.
- An invocation with no input file and no `load_assemble_list` is rejected with `--inspect-paint needs an input file or --load-assemble-list`.

The action boundary is `src/OrcaSlicer.cpp:6364-6385`. After input loading, Orca adds default instances for every model, calls `Slic3r::PaintCLI::inspect_to_json(model, m_input_files, stdout)` per model, flushes stdout, records `CLI_SUCCESS`, and returns without the generic completion line (that line on stdout would corrupt the JSON).

The CLI codes are defined by `src/libslic3r/Utils.hpp:42-47`: `CLI_SUCCESS` is `0` and `CLI_INVALID_PARAMS` is `-2` (status `254` on Unix).

## JSON contract

`src/slic3r/Utils/PaintCLI.cpp:137-208` is the producer. `src/slic3r/Utils/PaintCLI.cpp:204-207` dumps with two-space indentation and replaces invalid UTF-8 in names and paths with U+FFFD instead of failing. The replacement granularity is the nlohmann `error_handler_t::replace` decoder (the `binary_writer` UTF-8 DFA): each rejected byte sequence yields one replacement character, a trailing incomplete sequence yields one more, and valid text passes through unchanged; the CLI feeds the producer the raw source-path bytes so this granularity is preserved, and a witness with invalid filename bytes pins it.

nlohmann `json` objects are key-sorted, so every object emits its keys in alphabetical order regardless of insertion order. The complete field contract is:

- Root (`PaintCLI.cpp:139-205`): `frame` (`"mesh_local"`), `note` (the mesh-local coordinates sentence), `objects`, `sources` (the input file strings as given on the command line), `summary` (`objects`, `painted_facets_total`, `volumes`, `volumes_with_paint` totals).
- Object (`PaintCLI.cpp:152-156`): `index`, `name`, `volumes`.
- Volume (`PaintCLI.cpp:161-188`): `bbox_mesh_local`, `index`, `is_model_part`, `name`, `n_facets`, `painted_facets_total`, `paints`.
- Paint layer (`PaintCLI.cpp:83-99`): an empty annotation emits only `{"empty": true}`; a non-empty annotation emits `{"empty": false, "states": [...]}` with one entry per state that has facets. An annotation whose states are all empty emits `"states": []`.
- State entry (`PaintCLI.cpp:70-77`): `area_mm2`, `bbox`, `facets`, `state`.
- Bounding box (`PaintCLI.cpp:49-57`): `max`, `min`, `size`, each a three-number array.

State vocabularies (`PaintCLI.cpp:101-134`, `src/libslic3r/TriangleSelector.hpp:24-66`): supports and seam use `ENFORCER` (state 1) and `BLOCKER` (state 2); fuzzy skin uses `FUZZY_SKIN` (the same state 1 value); MMU segmentation uses `extruder_1` through `extruder_32` (states 1-32).

Per-state values (`PaintCLI.cpp:26-76`):

- `facets` is the strict facet count for the state (`FacetsAnnotation::get_facets_strict`), i.e. facets after triangle-splitting propagation, not a raw leaf count.
- `area_mm2` is the sum over those facets of `0.5 * |(b - a) x (c - a)|`, accumulated in double precision from the float mesh vertices (`its_surface_area`, `:26-38`).
- `bbox` spans only the vertices referenced by the state's triangles (`its_referenced_bbox`, `:41-55`), never the whole mesh.
- `bbox_mesh_local` is the bounding box of the volume mesh (`bounding_box(its)`), and `n_facets` is its triangle count.

Number forms are the nlohmann ones, not the Rust default float rendering: shortest round-trip digits, fixed notation while the decimal point position `n` (digits before the point, spanning from the first significant digit) satisfies `-4 < n <= 15`, exponent notation outside that range (`d.ddde±XX` with a signed exponent of at least two digits, e.g. `4.999999873689376e-05`), and a `.0` suffix on integral fixed forms (`to_chars`/`format_buffer`, dtoa with `kMinExp = -4` and `kMaxExp = digits10 = 15`). Successful stdout is compared byte-for-byte, including the exponent-form witness produced from the Native-generated tiny fixture under `tests/parity/inspect-paint-tiny/` (near-zero mesh-local coordinates). Counts print as integers.

## Rust destination boundary

The paint summary producer belongs in `ares-core` as a platform-neutral API over the loaded `Project`: it reads each volume's facet annotations (`supported_facets`, `seam_facets`, `mmu_segmentation_facets`, `fuzzy_skin_facets` in `crates/ares-core/src/project/domain/mesh.rs:15-18`) through the existing strict facet selector (`crates/ares-core/src/project/facets_annotation/selector.rs`, `strict_annotated_facets`), and returns the summary value. No filesystem, terminal, or process behaviour lives in the producer.

`ares-cli` owns only the adapter concerns, mirroring the `--inspect-mesh` action (`crates/ares-cli/src/mesh_inspect.rs`): the `--inspect-paint` flag on `DirectSliceArgs`, the compatible-action and missing-input rejections, input loading through the existing project/STL loaders, stdout printing, result reporting, and the process exit code.

Existing scaffold being completed, not replaced: `--inspect-mesh` already established the terminal-action wiring (flag, `required_unless_present` exemption, dispatch before slicing, rejection shape, result record). `--inspect-paint` joins the same wiring with its own flag, rejection set, and producer. The existing facet selector and annotation model are the temporary compatibility shell only where their state vocabulary is narrower than the contract above (state values above 16); the producer reads the same stored codes.

## Included behavior

1. Add `--inspect-paint` to the top-level CLI surface. Presence registers the action; an explicit `=false` value still registers it, matching upstream action registration by key presence.
2. Produce the complete JSON contract for a single saved 3MF input and a single STL input, over GUI-painted or Native-generated archives: sources, frame, note, per-object/volume rows, the four paint layers with strict facets, area sums, referenced-vertex bounding boxes, empty-layer forms, and summary totals.
3. Preserve the two admission rejections: an incompatible action (for example `--slice`) and an invocation with neither input files nor `--load-assemble-list`, each with the upstream diagnostic, `CLI_INVALID_PARAMS` reporting, and no slice products.
4. Keep stdout JSON-only on success (one JSON document plus a trailing newline), exit `0`, and record the success result the same way the sibling inspection action does.
5. Compare Native and Ares stdout byte-for-byte in both parity lanes for every witness, including one non-integral area/coordinate case that pins the number format.

## Deferred behavior

- Multiple input files and `--load-assemble-list` inputs. Upstream loops over every loaded model and prints one document per model; the single-input boundary of the sibling inspection action is kept here and widened only with its own witnesses.
- The Linux `--pipe` status callback (`src/OrcaSlicer.cpp:6374-6378`), which reports slicing status 100 before the JSON-less completion path.
- Paint layers on volumes outside the model-part volumes covered by the tracked painted fixtures (negative volumes, modifiers), beyond emitting their rows with the same rules.
