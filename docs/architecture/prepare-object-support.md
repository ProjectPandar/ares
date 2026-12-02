# Prepare object support override

## OrcaSlicer 2.5.0 behavior

- The Objects view exposes Enable support for the selected model object. Orca snapshots before setting the object option and erases it on reset so the global value is inherited again. An explicit value can equal the global value and still be an override. [GUI_Factories.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/GUI_Factories.cpp#L232-L243) · [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L3977-L4053)
- Orca serializes object configuration as metadata belonging to each object in `Metadata/model_settings.config`. A GUI save with global support disabled and support enabled for only one of two objects writes `<metadata key="enable_support" value="1"/>` on the edited object. The other object has no `enable_support` metadata. [bbs_3mf.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Format/bbs_3mf.cpp#L8317-L8326)
- The object support configuration governs generation and invalidation of support data. [Print.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Print.cpp#L2489-L2506) · [PrintObject.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/PrintObject.cpp#L1576-L1590)

## Ares boundary

Add a typed `enable_support` edit to `ares_core::PlaterSession` and expose that edit through the existing WASM Plater worker. Set or remove the entry in the model object's `ObjectOptionOverrides`. Use the existing effective config and project export paths for slicing and saving. One change creates one undo entry and invalidates the affected plate slices. Resetting an inherited option and assigning the existing explicit value are no-ops.

In Web Prepare, the Process section offers an object scope when a whole object is selected. It shows the effective Enable support checkbox, an inherited or overridden indication, and reset to the global value. All instances of that object share the setting. Object scope is limited to Enable support and a single selected object. Part and height-range settings, multi-object editing, and process copy and paste are deferred.

## Proof

Start with two copies of the synthetic support overhang fixture and global support disabled. Enable support on the first object in the browser, inspect its saved 3MF object metadata against Orca's GUI save, then reopen it. Verify the second object still inherits the disabled value. Slice the edited plate and compare G-code with the canonical Native reference, including support toolpaths. Reset to inheritance, check the saved metadata, and undo the reset to recover the explicit override.
