# Publish a saved plate with its sliced 3MF

A saved 3MF with one plate can use its embedded presets to produce a sliced
archive and a loose G-code file in one invocation.

```
--slice 1 --outputdir out --export-3mf exported.3mf resaved.3mf
```

The archive name is a basename. The output directory receives `exported.3mf`,
`plate_1.gcode` and, on Linux, `result.json`. The report identifies selector 1
and the completed plate. It retains the saved printer's upward-compatible
machines. Without `--outputdir` the archive and report stay in the working
directory and the loose G-code stays temporary.

## One print supplies both files

OrcaSlicer v2.5.0 `src/OrcaSlicer.cpp` lines 6423–6425, 6441–6445 and
6522–6531 record the archive name and select the one-based plate. Lines
7184–7193 export the print to the named directory when supplied. Lines
7238, 7340–7345 and 7369–7371 mark the slice valid, collect the plate data
and resolve the archive path. `src/slic3r/GUI/PartPlate.cpp` lines 8460–8469
copy the G-code filename into the saved plate data.

`src/OrcaSlicer.cpp` lines 8081–8082 and 8400–8405 save with `WithGcode`.
`src/libslic3r/Format/bbs_3mf.cpp` lines 6789–6826 and 9005–9041 use the
same file for the digest and the archive member. The loose bytes must equal
`Metadata/plate_1.gcode` exactly and match `Metadata/plate_1.gcode.md5`.
`src/OrcaSlicer.cpp` lines 8130–8136 record the successful selector.

## Coverage and limits

Compare both orientations of a triangular prism saved and resaved by Native.
Check the directory inventory, report, archive members and loose G-code.
Keep the working-directory export, plain 3MF and STL routes covered. Other
selectors, multiple plates or inputs, replacement or refreshed presets,
minimum saves and archive names containing directories retain their existing
behavior.
