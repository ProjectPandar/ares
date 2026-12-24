# Instance labels of `--assemble` and assemble lists

## Upstream boundary

`ModelInstance::get_labeled_id` (`Model.hpp:1437-1442`) returns the instance's `ObjectID`, taken
from the process-wide counter (`ObjectID.hpp:76-87`). The label therefore depends on everything
constructed before the instance. [STL](2026-11-11-stl-instance-label-allocation.md) and
[3MF](2026-11-11-3mf-instance-label-allocation.md) inputs are described separately; this slice
adds the two assembly routes of `CLI::run` (OrcaSlicer 2.5.0).

`--assemble` (`OrcaSlicer.cpp:4911-4936`) adds the instance before it copies the volumes, and a
copied volume keeps its IDs. Before that instance come:

| Construction | Source | IDs |
|---|---|---:|
| Each input: outer and read model, objects, volumes, instances | `OrcaSlicer.cpp:1730,1757` | as for the format |
| Each input: read return and vector insertion, one wipe tower each | `OrcaSlicer.cpp:2008` | 2 |
| Several inputs: vector growth, one wipe tower per copied model | `OrcaSlicer.cpp:2008` | copies |
| Several inputs: merged model, cloned objects, vector insertion | `OrcaSlicer.cpp:4038-4056` | 2, clones, 1 |
| Several inputs: backup manager started by the first discarded model | `Model.cpp:231-237` | 2 |
| Plate list, unprintable plate, first plate, print with model and wipe tower | `OrcaSlicer.cpp:4348`, `PartPlate.cpp:5966-5994` | 6 |
| Each plate of a 3MF: plate and print | `OrcaSlicer.cpp:4701`, `PartPlate.cpp:8546-8550` | 4 |
| Assembled model with wipe tower, object, instance | `OrcaSlicer.cpp:4922-4926` | 2, 3, 1 |

An assemble list (`OrcaSlicer.cpp:732-760,823-1097,2013-2039`) constructs the outer model and
`temp_model`, then each entry's mesh object (an OBJ through a model of its own), its clones, and
the object it is merged into or copied to. `add_default_instances` labels all objects at the end.

## Rust boundary

- Destination: `project/domain/object_id.rs` (`ObjectIdCounter::assembled_meshes`,
  `assembled_archive`, `assembled_instance`), used by `project/domain/assembly.rs`,
  `assembly/project.rs` and `assembly/list/append.rs`. The counter is the one the other CLI
  routes use.
- Included: `--assemble` with STL, OBJ and one 3MF, and `--load-assemble-list`.
- Deferred: `--assemble` with a 3MF and other files, which is refused.
