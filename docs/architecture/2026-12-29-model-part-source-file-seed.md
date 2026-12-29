# Model-part source file seeding on load

`bbs_3mf.cpp:2361-2375` (v2.5.0) walks every loaded object/volume after a
3MF read and, for a `MODEL_PART` whose `source.input_file` is empty, fills
`source.input_file` with the opened archive filename, plus the object and
volume indices when unset. Ares' 3MF archive loader seeded part provenance
through the assembly/normalization paths, but mixed plain inputs loaded
through `load_project_from_archive` left the first family 3MF part empty;
export then fell back to the model-member path (`3D/3dmodel.model`) instead
of the input archive name (`input.3mf`).

Apply the existing `normalize_saved_3mf_for_assemble` (same ModelPart-only
rule) in `load_project_from_archive` whenever a nonempty filename is known,
so every route of this loader follows the upstream rule. The mixed
BBL-plain-plus-STL regression now compares the complete exported archive.
