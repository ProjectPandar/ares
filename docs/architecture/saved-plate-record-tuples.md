# Saved plate object membership and instance labels

## Native boundary

OrcaSlicer 2.5.0 stores a map for each plate keyed by object ID
(`bbs_3mf.hpp:100`). The first XML entry supplies that object's instance
index and label, even if the label is zero (`bbs_3mf.cpp:4986–5004`).
The selected-plate importer tests just the object ID (`:2202–2222`).
An unknown object or instance skips the loaded label assignment
(`:2466–2499`). The object remains listed on its plate.

## Rust boundary

Keep the original plate instance records for public inspection and plate
selection. Build the loaded label index from the first record for each
object on each plate. Assembly looks up that assignment only for actual
build instances. An invalid first index cannot promote a later record.

Unsliced saved export rebuilds membership from geometry
(`OrcaSlicer.cpp:4701`, `PartPlate.cpp:7490–7544,8537–8690`).
Repeated and unknown records are accepted. After a cross-plate deletion,
a remaining object can still have a saved instance index of one even
though its only build item now has index zero. The selected plate must
still load and slice that object.

## Included and deferred behaviour

This covers saved projects with stale or repeated instance records
on selected-plate import and unsliced export.

Out of scope: the two corrupt validation fixtures
`print-volume-circle-sparse-*-read-failure.3mf`. They are truncated
archives that fail earlier (`3D/3dmodel.model` missing in Ares;
segfault upstream, exit 139) before plate records are ever
interpreted — a different input class from well-formed archives with
stale tuples, and their behaviour is unchanged here. Repeated plate
IDs and other loader validations are also unchanged.

## Verification

After deleting the first instance of an object with a second instance
on another plate, export the session and compare both plates' ordered
G-code with live Native. Check that both original records of a repeated
object remain available and only its first entry supplies a loaded label.

For unsliced export in both parity lanes, run
`--arrange 0 --export-3mf export.3mf INPUT` on the single-nozzle
tracked project `selected-plate-absent.3mf` with one targeted
in-test edit per case — an unknown instance tuple (object 99), a
repeated tuple with its loaded label, and a repeated tuple with
`identify_id` 0. Member payloads are compared by name,
byte-for-byte per member under the existing export harness
normalization (`compare_archive_members`, with only
`object_record_permutation` for object records), since upstream
split-member order varies between runs.
