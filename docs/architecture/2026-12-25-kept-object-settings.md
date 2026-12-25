# Settings of an object that an edit replaces

A source-cited correction of the settings that a plater edit leaves on new objects (OrcaSlicer v2.5.0).

## Upstream boundary

In Native an object holds its settings itself (`ModelObject::config`), and every copy of it gets them:

| Edit | Upstream | Settings of the results |
| --- | --- | --- |
| Paste, clone, fill the bed with copies | `Model::add_object`, `ModelObject::assign_copy` (`Model.cpp:1267-1280`) | the object's and each part's |
| Cut, with the dowels | `ModelObject::clone_for_cut` (`Model.cpp:2117-2126`), `add_cut_volume` (`CutUtils.cpp:59-74`) | the object's on every result; a cut part's on both halves |
| Split to objects | `ModelObject::split` (`Model.cpp:2299-2300`, `:2323`) | the object's, with the part's over them, on the object |
| Split to parts | `ModelVolume::split` (`Model.cpp:2965-3027`) | the object stays; the part's on every new part |
| Assemble | `ObjectList::merge` (`GUI_ObjectList.cpp:3234-3311`) | the first value of each setting; the parts keep theirs |

## Rust boundary

A session keeps the settings from the file by object id, and the changes to them in
`ProjectObject::config_edits`. The saved file and the object settings combine both. An edit that gives
its results new ids therefore has to put the loaded settings into `config_edits`. Paste, cut and fill
take them from `Project::object_edits`; split to objects and assemble already merge them their own way.

Slicing the open project was not affected, because the typed overrides are cloned with the object.

## Tests

`plater_kept_settings` checks the saved file after each of these edits. The `orca_parity` case
`plater_cut_keeps_the_settings_like_native` slices the cut and its saved file against Native's slice of
the same cut with the settings written by hand.
