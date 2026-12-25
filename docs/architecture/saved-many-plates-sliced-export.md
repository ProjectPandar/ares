# Sliced 3MF export of a saved project with several plates

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `OrcaSlicer.cpp:7180-7193`: each plate is exported to its own
  `<outputdir>/plate_<index + 1>.gcode`, for `--slice 0` and for `--slice N`. When that path is a
  directory, `Print::export_gcode` renders `filename_format` for this plate and writes into it.
- `OrcaSlicer.cpp:1953-3495` merges `--load-settings`, `--load-filaments` and `--uptodate` once,
  before the plates are placed. All plates, the exported project settings and the plate records use
  the merged config.
- `OrcaSlicer.cpp:7345,8081` stores the plates and the model after loading, moving, orienting and
  arranging. `PartPlateList::store_to_3mf_structure` (`PartPlate.cpp:8422-8454`) writes the instance
  set of every plate, also of plates that this run does not slice. An instance outside all plates
  has no record.
- After each plate is processed, a path conflict (`:7134-7139`, exit 155) and the slicing warnings
  (`:7141-7178`, exit 156 with `--strict`) stop the run. G-code files of the plates before stay.
- `PartPlate.cpp:8422-8454` also stores the name and the lock of every plate.
- `:7061-7077` reports the plate number and the plate count to `--pipe`.
- `--slice N` imports every instance of the objects that plate N lists (`bbs_3mf.cpp:2215-2221`).
  An object with copies on two plates therefore keeps its records on both plates.
- `:1911-1916,5329-5341`: when a clearance (`extruder_clearance_radius`, `_height_to_rod`,
  `_height_to_lid`) that the file stores differs from the one in use, `--slice N` arranges a plate
  that prints by object, also with `--arrange 0`. A moved or shrunk plate for a new bed size keeps
  that path instead. When the objects do not fit, the run ends with exit 235.
- `:3202-3205` creates `different_settings_to_system` and `inherits_group` when the file lacks them,
  with one entry per filament, one for the process and one for the machine.
- `:3905-3990` writes `flush_volumes_matrix` and `flush_volumes_vector` in the size of the filaments
  in use.
- Without OpenGL, Native makes no new plate images. It keeps the stored ones by these rules:
  - `:5346-5373`: arranging, or a new filament colour, drops the images of the sliced plates.
  - `:7430`: after orienting or arranging, no plate keeps its primary image.
  - `:7695-7745`: only when every sliced plate still has its images, the images of the other plates
    are dropped, and the primary images are encoded again with a small copy. Otherwise the stored
    files stay as they are.
- `bbs_3mf.cpp:6530-6634` writes the encoded images of all plates before the copied files.
- `bbs_3mf.cpp:7072-7118` names the package covers. A run over all plates prefers the auxiliary
  covers. The relationships of the loaded file choose the middle and the small cover
  (`:6337-6341,9179-9185`), and only a stored auxiliary file counts. `--slice N` always names the
  images of plate N.

## Port

| Upstream | Ares |
| --- | --- |
| plate loop with loaded presets | `project_slice::cli_plates::slice_saved_archive_plates` |
| `store_to_3mf_structure` membership | `project::export::sliced::placed::place_model` |
| `_add_model_config_file_to_archive` plate records | `project::export::xml::plates` |
| `plate_<n>.gcode` | `ares-cli` `export_3mf::saved` |
| clearances of the file | `Project::saved_clearance`, `SavedCliBed::clearance_changed` |
| images that stay | `project::export::saved_assets::PlateImages` |
| package covers | `project::export::xml::root_relationships` |
| flush volumes of the export | `project::settings_export::write_flush` |

The exporter takes poses and membership from the placed project by object and instance id. It does
not patch the archive model with the positions of a plate view: a view renumbers the instances of an
object that has copies on several plates.

## Rules

- A saved project with several plates uses this route for every selector, with or without loaded
  presets. A project with one plate keeps the single-plate route when presets are loaded.
- The pause and template commands in `Metadata/custom_gcode_per_layer.xml`
  (`bbs_3mf.cpp:9079-9127`) come from the merged settings that the export writes, not from the
  project as loaded.
- The object record order in `Metadata/model_settings.config` stays exempt as described in
  [the record order rule](ard-3mf-model-settings-object-record-order.md).

## Refusals

- `--slice N` with N > 1 for a project with several plates that neither BambuStudio nor OrcaSlicer
  wrote. Native ignores the plates of such a file, imports only the objects that plate N lists, and
  writes a 3MF without G-code (exit 0). Ares exits 1 and writes no 3MF. When the file has fewer than N
  plates, Ares exits 254.

## Open differences

- `--skip-modified-gcodes`, `--load-custom-gcodes`, `--normative-check=0`, `--downward-check`,
  `--export-slicedata` and `--load-slicedata` do not reach the sliced 3MF export yet, for projects
  with one plate or with several plates. `--slice` without `--export-3mf` applies them.

