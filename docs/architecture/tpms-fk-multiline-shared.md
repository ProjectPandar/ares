# TPMS-FK multiline infill with separation disabled

Match OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) for
non-adaptive Fischer–Koch S sparse infill with `separated_infills=0`. This
slice leaves body selection and phasing unchanged. Per-body TPMS-D, TPMS-FK,
Gyroid, and Cross Hatch are separate changes.

## Regression witness

Use the two disconnected 10 mm cubes in one mesh from the separable-pattern
sweep on `92ad22352`. Both variants use `sparse_infill_pattern=tpmsfk`, 20%
density, a 45° direction, 0.45 mm sparse line width, and disabled adaptive
infill. The archives differ only in `fill_multiline`. At 1, the official
CLI stream matches. At 2, both CLIs slice successfully but first differ at
line 1252. Native emits `G1 X145.318 Y117.166 E-.01514` and Ares emits the
same XY with `E-.01515`. Later differences include printed sparse XY and E.
The first differing wipe move does not establish a bug in the wipe writer.

Commit behavior-named tests for both variants before changing production
code. Run them through the public slice API and CLI with official and seeded
Native oracles. Assert that Native emits TPMS-FK sparse extrusion and compare
complete ordered output, normalizing only the generator identity and
stamp. Verify the multiline-1 control passes and multiline 2 reproduces the
reported difference. Retain the original input hash and first-difference
receipts, and rerun both controls and the neighboring infill parity suite
on the fix.

## Generator boundary

`Fill/FillTpmsFK.cpp:141–193` defines the native order: correct the angle,
build and simplify the field contours over the padded rotated component,
expand multiline paths, clip, join close ends, remove short fragments,
connect, and rotate back. For multiline 2, `Fill/FillBase.cpp:2982–3035`
expands the centerline by half the spacing, with no retained centerline.
It narrows spacing to binary32 at the call boundary and uses a scaled
binary32 offset, miter joins, and round caps before the TPMS-FK clip.

Trace the first differing unrounded path coordinates through these stages
before attributing the mismatch to a particular operation. Correct the
confirmed TPMS-FK generator difference. Do not change global coordinate or
extrusion rounding, alter shared multiline behavior for other patterns,
or mask the wipe delta in the comparator. No body-box lookup change is
needed for this shared control.
