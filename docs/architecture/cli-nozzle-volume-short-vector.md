# ARD: Short CLI nozzle-volume lists read past the upstream vector

The direct project CLI rejects an explicit `--nozzle-volume-type` list with
fewer entries than the effective extruder count.

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp:3418–3425` sizes `new_nozzle_volume_type` to the supplied
list length. `3434–3436` then indexes it once per effective extruder using
unchecked `operator[]`. A short list can read past the vector before flush
preparation. `3971–3978` likewise indexes the explicit vector per extruder
when looking up flush datasets. The Ares boundary checks the supplied list
length after resolving the head count. Regression coverage uses the defined
input error from Ares for a short list.
