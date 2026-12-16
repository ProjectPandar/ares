# Unsliced `--export-3mf` for BBL-family plain 3MF repeated items and components

## Boundary and upstream behavior

This slice extends the plain `--export-3mf` loader to BBL-family 3MF
archives whose build repeats an object or references a components
object. It follows OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

Upstream, the first model load resets `is_bbl_3mf`
(`src/OrcaSlicer.cpp:1740`), imports model, project settings, and default
instances (`:1749`), and receives the root-metadata verdict from
`Model::read_from_file` (`:1758`). The bbl block at `:1759-1768` enforces
first-file ordering and clears `need_arrange`; it does not reject
repeated build items or component resources. In the importer,
`_create_object_instance` creates one instance per build item
(`src/libslic3r/Format/bbs_3mf.cpp:4361-4392`), while the multi-instance
split is conditional on `!m_is_bbl_3mf`
(`bbs_3mf.cpp:2140-2188`). A BBL-family model therefore keeps several
instances on one resource object instead of splitting copies. Component
resources expand through the normal component walk, and the loader folds
a sole volume's component transform into the instance
(`bbs_3mf.cpp:2337-2358`). Objects with no build item are deleted at
extract end (`bbs_3mf.cpp:3750-3755`). The split-model writer emits a root
components object per final model object and reuses shared mesh members
(`bbs_3mf.cpp:7354-7430`, `:7371-7396`).

Rust destination:
`crates/ares-core/src/project/export/geometry/load.rs`. Geometry,
component expansion, volume transforms, and the sole-volume offset fold
continue to come from `crate::load_project`; the plain branch owns
admission and the conversion to `geometry::Object` instances.

## Current Ares gap

`geometry::plain` computes `ground = !bbl_family` and uses `!ground` for
additional admission guards, not only for suppressing ground/arrange
behavior. For BBL-family archives it rejects a second build item naming
the same object, requires the build item count to equal the resources
object count, rejects component-only resources objects, and after loading
requires exactly one instance per loaded object. The observed inputs
`bambu-future-format.3mf` and `bambu-versioned-components.3mf` therefore
fail with `unsupported 3MF export: expected one object`, although their
repeated build items and component object are admitted upstream.

## Contract

For plain 3MF input whose root metadata marks it BBL-family:

1. Repeated build-item object ids, resources objects containing
   components rather than a root mesh, and unreferenced resources objects
   are admitted. A build item naming a missing resource object is still
   refused, as is an item carrying a `path`. The empty-build guard stays
   unchanged.
2. The loader keeps the existing no-split/no-arrange behavior for
   BBL-family input: no `split_multi_instance_objects`, no arranging or
   grounding, and no arrange-order remapping. Each loaded object retains
   every loaded instance in loader order with its parsed build transform
   and component translation already folded by the project loader. Its
   parts and source offsets come from the same loaded volumes and sharing
   plan as other plain inputs.
3. Non-BBL plain input keeps its existing ground, split, arrange, label,
   fresh-volume, and transform path unchanged. The split copies continue
   to yield one instance per final loaded object, and the same
   one-instance check remains in force for that path.
4. Output writer sharing and model-settings record ordering are unchanged.
   Object-model member ordering remains compared through the existing
   parallel-object normalization; no `Metadata/model_settings.config`
   ordering rule is introduced for the measured sibling inputs.

## Deferred behavior

- Multi-volume component expansion beyond the existing plain conversion
  remains a separate slice.
- Advanced admission checks for other 3MF extensions and metadata names
  remain unchanged.
- Sibling object-order differences in `Metadata/model_settings.config`
  measured during the premise are order-only and are not changed here.

## Verification

Run the plain `--export-3mf` route in both lanes (official and seeded), for
plain and `--repair` invocations, on `bambu-future-format.3mf` and
`bambu-versioned-components.3mf`. Compare exported archives with the
existing member comparator, including the parallel object-model span and
model-settings object-record normalization. Re-run the existing plain
component and plain load focused tests as non-BBL controls.
