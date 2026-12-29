# Named model files in the browser (TODO 625 slice B)

The browser now opens `.obj`, `.amf`, `.drc`, `.oltp` and `.stl` through the
named model-file boundary added in slice A
(`docs/architecture/model-file-open-boundary.md`).  The four new endings join
every existing import entry: the Files dialog and the Prepare toolbar Add
button use one shared accept list (`MODEL_FILE_ACCEPT`, including `.3mf`,
`.stl`, `.step`, `.stp`, `.scad`, `.zip`, `.obj`, `.amf`, `.drc`, `.oltp`),
drag and drop passes paths through the same dispatcher, and several model
files at once use the existing multipart question and batch loader.

## One path, two steps

A single `.stl`, `.oltp`, `.obj`, `.amf` or `.drc` goes through
`importModelFile`: it reads the file bytes once, asks the worker for
`readModelFile(bytes, filename)`, shows the original's questions from the
typed `ModelFileInfo`, then finishes the already parsed value with
`finishModelFile` (no profile selected yet) or `finishModelFileWithProfiles`
(selected presets; returns the editable plater session).  The file is never
read a second time for the import; a later preset switch reuses the stored
bytes and the saved answers.  STL therefore asks the same unit/multipart
questions and uses the same placement route as the other formats, while the
existing STL results (object, placement, slice bytes) stay unchanged.

## Questions and notices

`Plater.cpp:9862-9960` order and strings are reproduced:

- zero-volume objects removed: `Objects with zero volume removed` /
  `The volume of the object is zero`;
- too small: `Object too small` /
  `The object from file <name> is too small, and may be in meters or inches.`
  `Do you want to scale to millimeters?` — Yes scales metres or inches,
  No keeps the model;
- multipart: `Multi-part object detected` /
  `This file contains several objects positioned at multiple heights.`
  `Instead of considering them as multiple objects, should the file be
  loaded as a single object with multiple parts?` — Yes merges, No keeps
  separate objects;
- AMF unit="inch" scales unconditionally without a question.

A damaged file, an empty model and an unknown suffix report the core model
reader's original texts in the status bar (`Loading of a model file failed.`,
`The supplied file couldn't be read because it's empty.` /
`This OBJ file couldn't be read because it's empty.`,
`Unknown file format: input file must have .stl, .obj, or .amf(.xml)
extension.`); the previous plate is untouched on failure.

Coloured OBJ geometry loads single-colour (the original's Skip Matching
outcome); the texture-to-colour importer stays deferred and a one-sentence
warning says that the colours were left out.  `.svg`, `.gltf`, `.glb` and
`.fbx` stay unsupported.

## Names and tests

The saved project and exported G-code stems strip `.obj`, `.amf`, `.drc` and
`.oltp` as well as `.3mf`, `.stl`, `.step`, `.stp`; engine recovery stores
the named model kind, bytes and answers.  Browser specs cover every new
ending with the dialog, drag-drop and two files at once, both answers to the
unit and multipart questions, the zero-volume notice, the AMF inch flag, a
coloured OBJ, the damaged/empty/unknown errors, and one OBJ slice compared
with the original's G-code of the same geometry through the existing parity
probe.
