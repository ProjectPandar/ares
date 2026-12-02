# Planar layer planning with filament Z compensation

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) obtains the model's raw maximum Z and the resolved shrinkage factor in `src/libslic3r/PrintObject.cpp:4463–4490`. `SlicingParameters::create_from_config` sets the compensated ceiling to `object_height * object_shrinkage_compensation.z()`, retains the raw ceiling, and stores the factor (`Slicing.cpp:121–124`). Both ceilings include any raft offset (`Slicing.cpp:234–235`). The layer generator scales profile Z knots by the factor and admits slices whose midpoint falls below the compensated ceiling (`Slicing.cpp:839–868`).

A 20 mm tall box under the stock TiQ8 0.4 preset has a compensated ceiling of about 20.165 mm at 99.18%. With 0.2 mm layers this admits the slice at 20.1 mm and prints through 20.2 mm. The same box with Z compensation set to 100% prints through 20 mm.

The planar validation path compares the generated last-layer upper bound, including the raft offset, to the printer height. The uncompensated ceiling distinguishes a failed height check caused by compensation from one where the raw object is already too tall (`Print.cpp:2384–2422`). At a printable height of 20.21 mm, the stock tall box fits with its last layer at 20.2 mm.
