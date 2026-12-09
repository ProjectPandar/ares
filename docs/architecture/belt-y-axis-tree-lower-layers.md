# Lower support layers for Y-axis Tree belts

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) plans independent Tree support layer heights in `src/libslic3r/Support/TreeSupport.cpp:3523–3588`. It keeps the first object layer in `z_heights`, collects each contact's top and bottom bounds, and walks adjacent entries beginning at `bounds.begin()`. A contact below the first object layer therefore contributes the interval that must be split into support layers. The `dist < min_layer_height - EPSILON` branch continues without advancing the lower iterator, matching Native.

On a Y-axis +45° belt with build-plate-only Tree Auto support, the unpainted Tree Strong and Tree Slim witnesses create surviving contact nodes below the first object layer. Ares currently starts its independent-height traversal at `first.print_z` and skips the first sorted bound, so those lower support layers are omitted. The emitted output starts at `-63.4386` with 107 layers instead of Native's `-87.1657` with 152 layers. The X-axis Tree Strong and Y-axis Grid controls remain whole-G-code matches.

This slice ports only the Native sorted adjacent-bounds traversal in `crates/ares-core/src/project_slice/support_material/tree/non_organic/heights.rs::independent_heights`. It must include lower contact and `bottom_z` entries, preserve Native's non-advancing `min_layer_height` continue, and leave contact generation, belt Y shifting, and support drawing unchanged. The parity witnesses use one cantilever, one filament, build-plate-only support, no brim, no raft, and no painted support volumes.

## Verification contract

Compare complete ordered saved-project CLI G-code against Native in both `parity-official` and `parity-seeded` lanes. The focused belt-tree family includes Y Tree Strong, Y Tree Slim, X Tree Strong, and Y Grid controls. The Y Tree witnesses must change from Native-success/Ares-mismatch to whole-G-code matches without regressing the controls.
