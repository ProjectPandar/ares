# Outer-only brim ears

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`Brim.cpp:502–507,581–611`, uses the object's `brim_ears_outer_only` to
decide both whether to generate inner ears and whether to exclude a strip
along each hole. It applies this decision to painted and automatic ears;
it does not disable outer ears.

Pass the object's setting from `project_slice/gcode_emit/brim.rs` to the
existing painted and automatic constructors in `brims/ears.rs`. When inner
ears are disabled, subtract the hole inset by one brim spacing from the
hole and add the resulting strip to the no-brim area. The unconditional
inner-ear generation in those constructors is replaced; the object and
support exclusions, EFC projection, outer ear construction, and other brim
types retain their existing behavior. Belt brim behavior is outside this
slice.

Compare the Native, validated project API, and `ares slice` whole streams
for a painted point at an inner hole with the option off and on. Native
emits brim extrusion only when the option is off. The automatic-ear
contrast on the same geometry is an outer-ear control; it does not exercise
automatic inner ears.
